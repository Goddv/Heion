//! Find in page: the bar over the page and the search it drives.
//!
//! Servo has no find API, so the search runs as a script in the page (see
//! `find.js`). It makes the current match the document's own selection,
//! which the engine paints and which stays selected after the bar closes, the
//! way Safari and Firefox leave it. Each search carries a ticket; a result for
//! anything but the latest one is dropped.

use egui::{
    Align2, Area, Color32, FontId, Frame, Id, Key, Margin, Modifiers, Order, Rect, Sense, TextEdit,
    Ui, pos2, vec2,
};
use servo::{JSValue, WebViewId};

use crate::app::load_settled;
use crate::glass::{self, Glass};
use crate::icons::{self, Icon};
use crate::l10n::text as tr;
use crate::state::{TabId, TabKind};
use crate::theme::{Palette, Surface, Tier};
use crate::{RunningApp, WakerEvent};

const SCRIPT: &str = include_str!("find.js");
const FIELD: &str = "heion_find_field";
const WIDTH: f32 = 400.0;
const HEIGHT: f32 = 40.0;
const MARGIN: f32 = 12.0;
const BUTTON: f32 = 28.0;

#[derive(Default)]
pub(crate) struct Find {
    open: bool,
    query: String,
    /// The page the bar was opened over. Switching tabs closes it.
    page: Option<WebViewId>,
    /// The address the last search ran against, so a search can run again
    /// once a new page in the same tab has loaded.
    url: Option<url::Url>,
    /// Whether that page had finished loading, so a reload of the same
    /// address is searched again once it has.
    loaded: bool,
    found: Option<Found>,
    options: Options,
    ticket: u64,
    focus: bool,
    /// Whether the field had the keyboard last frame. Egui lets go of focus
    /// as soon as Escape is pressed, before the bar can ask.
    focused: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Found {
    total: usize,
    index: usize,
    capped: bool,
}

/// How the query is matched. Both stay set from one search to the next.
#[derive(Clone, Copy, Default, PartialEq)]
pub(crate) struct Options {
    match_case: bool,
    whole_words: bool,
}

pub(crate) enum Command {
    Search,
    Step { forward: bool },
    Close,
}

impl Found {
    fn from_js(value: &JSValue) -> Option<Self> {
        let JSValue::Object(fields) = value else {
            return None;
        };
        let number = |name: &str| match fields.get(name) {
            Some(JSValue::Number(value)) if value.is_finite() && *value >= 0.0 => {
                Some(*value as usize)
            },
            _ => None,
        };
        Some(Self {
            total: number("total")?,
            index: number("index")?,
            capped: matches!(fields.get("capped"), Some(JSValue::Boolean(true))),
        })
    }
}

/// How strongly the space's accent tints the match in focus and the others.
const CURRENT_ALPHA: f32 = 0.55;
const OTHER_ALPHA: f32 = 0.22;

/// The script for one search, with the query passed as a JSON string literal
/// so nothing in it can end the string early. Matches are tinted with
/// `accent`; without one the bar is closing and the highlights go.
fn script(query: &str, wanted: i64, accent: Option<Color32>, options: Options) -> String {
    let query = serde_json::to_string(query).unwrap_or_else(|_| "\"\"".to_owned());
    let colors = accent.map_or_else(
        || "null".to_owned(),
        |accent| {
            let [r, g, b, _] = accent.to_srgba_unmultiplied().map(|c| f32::from(c) / 255.0);
            format!("{{current:[{r},{g},{b},{CURRENT_ALPHA}],other:[{r},{g},{b},{OTHER_ALPHA}]}}")
        },
    );
    let Options {
        match_case,
        whole_words,
    } = options;
    format!(
        "({SCRIPT})({query}, {wanted}, {colors}, {{matchCase:{match_case},wholeWords:{whole_words}}})"
    )
}

pub(crate) fn has_search(kind: TabKind, has_downloads: bool) -> bool {
    match kind {
        TabKind::History | TabKind::Settings | TabKind::Tabs | TabKind::Web => true,
        TabKind::Downloads => has_downloads,
        TabKind::Updates | TabKind::NewTab | TabKind::Trouble(_) => false,
    }
}

fn page_search() -> egui::Id {
    egui::Id::unique("page_search_asked")
}

/// Native menu commands arrive between frames. Discard a pending request
/// if its tab was switched, the list emptied, or a dialog took the keyboard.
pub(crate) fn route_page_search(ctx: &egui::Context, target: Option<TabId>) {
    let shortcut =
        target.filter(|_| ctx.input_mut(|input| input.consume_key(Modifiers::COMMAND, Key::F)));
    ctx.data_mut(|data| {
        let id = page_search();
        if let Some(tab) = shortcut {
            data.insert_temp(id, tab);
        } else if data.get_temp::<TabId>(id) != target {
            data.remove::<TabId>(id);
        }
    });
}

/// Whether ⌘F was just pressed on a page of Heion's own. Answered once, to
/// the search field that takes the keyboard for it.
pub(crate) fn page_search_asked(ctx: &egui::Context) -> bool {
    ctx.data_mut(|data| {
        let asked = data.get_temp::<TabId>(page_search()).is_some();
        data.remove::<TabId>(page_search());
        asked
    })
}

impl RunningApp {
    /// ⌘F: open the bar over the active page, or put the cursor back in it. On
    /// a page of Heion's own, go to its search field.
    pub(crate) fn open_find(&mut self) {
        let Some(webview) = self.state.active_webview() else {
            if let Some(tab) = self.state.browser.borrow().active_tab {
                self.egui_glow.egui_ctx.data_mut(|data| {
                    data.insert_temp(page_search(), tab);
                });
                self.state.window.request_redraw();
            }
            return;
        };
        let find = &mut self.find;
        find.focus = true;
        if !find.open || find.page != Some(webview.id()) {
            find.open = true;
            find.page = Some(webview.id());
            find.found = None;
            find.url = webview.url();
            find.loaded = load_settled(webview.load_status());
            if !find.query.is_empty() {
                self.search_find(-1);
            }
        }
        self.state.window.request_redraw();
    }

    /// ⌘G and ⌘⇧G, Return and Shift-Return, and the bar's arrows.
    pub(crate) fn step_find(&mut self, forward: bool) {
        if !self.find.open {
            self.open_find();
            return;
        }
        if self.find.query.is_empty() {
            return;
        }
        // Wrapped here, because a negative index asks the page for the first
        // match in view rather than the last one.
        let wanted = match self.find.found {
            Some(Found { total, index, .. }) if total > 0 => {
                let next = if forward {
                    (index + 1) % total
                } else {
                    (index + total - 1) % total
                };
                next as i64
            },
            _ => -1,
        };
        self.search_find(wanted);
    }

    pub(crate) fn close_find(&mut self) {
        if !self.find.open {
            return;
        }
        // Take the highlights down, leaving the match in focus selected.
        if let Some(webview) = self.find.page.and_then(|id| self.find_webview(id)) {
            let wanted = self.find.found.map_or(-1, |found| {
                if found.total > 0 {
                    found.index as i64
                } else {
                    -1
                }
            });
            let script = script(&self.find.query, wanted, None, self.find.options);
            webview.evaluate_javascript(script, |_| {});
        }
        let find = &mut self.find;
        find.open = false;
        find.found = None;
        find.focus = false;
        find.focused = false;
        // Drop whatever is still on its way back.
        find.ticket += 1;
        self.state.window.request_redraw();
    }

    pub(crate) fn apply_find(&mut self, command: Command) {
        match command {
            Command::Search => self.search_find(-1),
            Command::Step { forward } => self.step_find(forward),
            Command::Close => self.close_find(),
        }
    }

    fn search_find(&mut self, wanted: i64) {
        let Some(webview) = self.state.active_webview() else {
            return;
        };
        if Some(webview.id()) != self.find.page {
            return;
        }
        self.find.ticket += 1;
        let ticket = self.find.ticket;
        if self.find.query.is_empty() {
            self.find.found = None;
        }
        let proxy = self.animation_waker.0.clone();
        let accent = self.palette().accent;
        let script = script(&self.find.query, wanted, Some(accent), self.find.options);
        webview.evaluate_javascript(script, move |result| {
            let found = result.ok().as_ref().and_then(Found::from_js);
            let _ = proxy.send_event(WakerEvent::FindResult { ticket, found });
        });
    }

    pub(crate) fn resolve_find(&mut self, ticket: u64, found: Option<Found>) {
        if ticket != self.find.ticket || !self.find.open {
            return;
        }
        self.find.found = found;
        self.state.window.request_redraw();
    }

    /// Once a frame, before the chrome is drawn: close the bar when its tab
    /// is no longer showing, and search again when the tab has loaded a page
    /// under it, a reload included.
    pub(crate) fn sync_find(&mut self) {
        if !self.find.open {
            return;
        }
        let Some(webview) = self
            .state
            .active_webview()
            .filter(|webview| Some(webview.id()) == self.find.page)
        else {
            self.close_find();
            return;
        };
        let url = webview.url();
        let loaded = load_settled(webview.load_status());
        let arrived = loaded && (url != self.find.url || !self.find.loaded);
        self.find.loaded = loaded;
        if arrived {
            self.find.url = url;
            self.find.found = None;
            if !self.find.query.is_empty() {
                self.search_find(-1);
            }
        }
    }

    pub(crate) fn find_webview(&self, id: WebViewId) -> Option<servo::WebView> {
        self.state
            .browser
            .borrow()
            .workspaces
            .iter()
            .flat_map(|workspace| workspace.tabs.iter())
            .filter_map(|tab| tab.webview.clone())
            .find(|webview| webview.id() == id)
    }

    /// Whether the bar belongs over the page showing now.
    pub(crate) fn find_showing(&self, page: Option<WebViewId>) -> bool {
        self.find.open && page.is_some() && page == self.find.page
    }
}

/// Draw the bar at the top right of the page and report what the reader did.
pub(crate) fn show(root: &Ui, page: Rect, palette: &Palette, find: &mut Find) -> Option<Command> {
    let ctx = root.ctx().clone();
    let field = Id::unique(FIELD);
    let mut command = None;

    // Taken before the field sees them: a single-line field gives up focus on
    // Return and Escape, and the bar needs both. Shift first, because a
    // shortcut without Shift also matches one with it.
    if find.focused || ctx.memory(|memory| memory.has_focus(field)) {
        ctx.input_mut(|input| {
            if input.consume_key(Modifiers::SHIFT, Key::Enter)
                || input.consume_key(Modifiers::COMMAND | Modifiers::SHIFT, Key::G)
            {
                command = Some(Command::Step { forward: false });
            } else if input.consume_key(Modifiers::NONE, Key::Enter)
                || input.consume_key(Modifiers::COMMAND, Key::G)
            {
                command = Some(Command::Step { forward: true });
            } else if input.consume_key(Modifiers::NONE, Key::Escape) {
                command = Some(Command::Close);
            } else if input.consume_key(Modifiers::COMMAND, Key::F) {
                find.focus = true;
            }
        });
    }

    let width = WIDTH.min(page.width() - MARGIN * 2.0);
    if width < 160.0 {
        return command;
    }
    let rect = Rect::from_min_size(
        pos2(page.right() - MARGIN - width, page.top() + MARGIN),
        vec2(width, HEIGHT),
    );

    Area::new(Id::unique("heion_find"))
        .order(Order::Foreground)
        .fixed_pos(rect.min)
        .show(&ctx, |ui| {
            // Claim the space, so a click on the bar is the bar's and not the
            // page's under it.
            ui.advance_cursor_after_rect(rect);
            let surface = crate::overlay_glass::Surface::begin(ui);
            if !surface.is_native() {
                glass::paint(
                    ui.painter(),
                    rect,
                    palette,
                    Glass::of(Surface::Menu)
                        .radius(Tier::Floating)
                        .opaque(palette.bg)
                        .border(palette.border),
                );
            }

            icons::draw_icon(
                ui.painter(),
                Rect::from_center_size(pos2(rect.left() + 18.0, rect.center().y), vec2(15.0, 15.0)),
                Icon::Search,
                palette.text_muted,
            );

            // Right to left: close, next, previous, then the count.
            let mut right = rect.right() - 6.0;
            let mut button = |ui: &mut Ui, icon: Icon, label: &str, enabled: bool| {
                let at = Rect::from_center_size(
                    pos2(right - BUTTON / 2.0, rect.center().y),
                    vec2(BUTTON, BUTTON),
                );
                right -= BUTTON + 2.0;
                let response = ui.interact(
                    at,
                    Id::unique("heion_find_button").with(label),
                    if enabled {
                        Sense::click()
                    } else {
                        Sense::hover()
                    },
                );
                response
                    .widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, label));
                icons::paint_icon_button(ui, &response, icon, 13.0, palette);
                if !enabled {
                    // Painted over the ink rather than instead of it, so the
                    // three buttons keep their places when there is nothing
                    // to step through.
                    icons::draw_icon(
                        ui.painter(),
                        Rect::from_center_size(at.center(), vec2(13.0, 13.0)),
                        icon,
                        palette.text_muted.gamma_multiply(0.5),
                    );
                }
                if response.has_focus() {
                    icons::paint_focus(ui, palette, at, Tier::Control);
                }
                crate::overlay_glass::tooltip(response, palette, label).clicked() && enabled
            };
            let steppable = find.found.is_some_and(|found| found.total > 0);
            if button(ui, Icon::Close, tr("find-close"), true) {
                command = Some(Command::Close);
            }
            if button(ui, Icon::CaretDown, tr("find-next"), steppable) {
                command = Some(Command::Step { forward: true });
            }
            if button(ui, Icon::CaretUp, tr("find-previous"), steppable) {
                command = Some(Command::Step { forward: false });
            }

            let count = match find.found {
                _ if find.query.is_empty() => None,
                Some(found) if found.total == 0 => Some(tr("find-no-matches").to_owned()),
                Some(found) => Some(crate::l10n::message(
                    if found.capped {
                        "find-count-capped"
                    } else {
                        "find-count"
                    },
                    [
                        ("current", (found.index + 1).into()),
                        ("total", found.total.into()),
                    ],
                )),
                None => None,
            };
            if let Some(count) = count {
                let galley = ui.painter().layout_no_wrap(
                    count,
                    FontId::proportional(12.0),
                    palette.text_muted,
                );
                right -= 6.0;
                ui.painter().galley(
                    pos2(
                        right - galley.size().x,
                        rect.center().y - galley.size().y / 2.0,
                    ),
                    galley.clone(),
                    palette.text_muted,
                );
                right -= galley.size().x + 8.0;
            }

            // Match case and whole words, as toggles: lit while on.
            let before = find.options;
            for (label, text, on) in [
                (tr("find-whole-words"), "ab|", &mut find.options.whole_words),
                (tr("find-match-case"), "Aa", &mut find.options.match_case),
            ] {
                let at = Rect::from_center_size(
                    pos2(right - BUTTON / 2.0, rect.center().y),
                    vec2(BUTTON, BUTTON - 6.0),
                );
                right -= BUTTON + 2.0;
                let response = ui.interact(
                    at,
                    Id::unique("heion_find_option").with(label),
                    Sense::click(),
                );
                response.widget_info(|| {
                    egui::WidgetInfo::selected(egui::Role::CheckBox, true, *on, label)
                });
                if *on {
                    ui.painter().rect_filled(
                        at,
                        palette.corner(Tier::Control),
                        palette.accent.gamma_multiply(0.3),
                    );
                } else if response.hovered() {
                    ui.painter().rect_filled(
                        at,
                        palette.corner(Tier::Control),
                        palette.text.gamma_multiply(0.08),
                    );
                }
                ui.painter().text(
                    at.center(),
                    Align2::CENTER_CENTER,
                    text,
                    FontId::proportional(12.0),
                    if *on {
                        palette.text
                    } else {
                        palette.text_muted
                    },
                );
                if response.has_focus() {
                    icons::paint_focus(ui, palette, at, Tier::Control);
                }
                if crate::overlay_glass::tooltip(response, palette, label).clicked() {
                    *on = !*on;
                }
            }
            if find.options != before && command.is_none() {
                command = Some(Command::Search);
            }

            let area = Rect::from_min_max(
                pos2(rect.left() + 34.0, rect.top()),
                pos2(right.max(rect.left() + 80.0), rect.bottom()),
            );
            let placeholder = tr("find-placeholder");
            let mut entry = ui.new_child(egui::UiBuilder::new().id_salt(FIELD).max_rect(area));
            entry.style_mut().visuals.weak_text_color = Some(palette.text_muted);
            let mut editor = surface
                .text_edit(
                    TextEdit::singleline(&mut find.query)
                        .id(field)
                        .font(FontId::proportional(13.5))
                        .text_color(palette.text)
                        .hint_text(placeholder)
                        .frame(Frame::NONE)
                        .margin(Margin::ZERO)
                        .min_size(area.size())
                        .align(Align2::LEFT_CENTER)
                        .desired_width(area.width()),
                )
                .show(&mut entry);
            editor.response.widget_info(|| {
                egui::WidgetInfo::labeled(egui::Role::TextInput, true, placeholder)
            });
            if std::mem::take(&mut find.focus) {
                editor.response.request_focus();
                editor
                    .state
                    .cursor
                    .set_char_range(Some(egui::text::CCursorRange::two(
                        egui::text::CCursor::new(0),
                        egui::text::CCursor::new(find.query.chars().count()),
                    )));
                editor.state.store(ui.ctx(), editor.response.id);
            }
            find.focused = editor.response.has_focus();
            if editor.response.changed() && command.is_none() {
                command = Some(Command::Search);
            }

            surface.finish(ui, rect, crate::overlay_glass::Role::Panel);
        });
    command
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::*;

    #[test]
    fn find_targets_one_search_field_on_the_requesting_tab() {
        let ctx = egui::Context::default();
        let tab = TabId::from_raw(1);
        let ask = || ctx.data_mut(|data| data.insert_temp(page_search(), tab));
        ask();
        route_page_search(&ctx, Some(TabId::from_raw(2)));
        assert!(!page_search_asked(&ctx));
        ask();
        route_page_search(&ctx, None);
        assert!(!page_search_asked(&ctx));
        ask();
        route_page_search(&ctx, Some(tab));
        assert!(page_search_asked(&ctx));
        assert!(!page_search_asked(&ctx));
        assert!(!has_search(TabKind::Downloads, false));
        assert!(has_search(TabKind::Downloads, true));
    }

    #[test]
    fn the_query_cannot_escape_its_string() {
        let script = script("\"); alert(1); (\"", 3, None, Options::default());
        assert!(
            script.ends_with(
                r#"("\"); alert(1); (\"", 3, null, {matchCase:false,wholeWords:false})"#
            )
        );
    }

    #[test]
    fn matches_are_tinted_with_the_accent() {
        let options = Options {
            match_case: true,
            whole_words: false,
        };
        let script = script("a", -1, Some(Color32::from_rgb(255, 0, 0)), options);
        assert!(script.ends_with(
            "(\"a\", -1, {current:[1,0,0,0.55],other:[1,0,0,0.22]}, {matchCase:true,wholeWords:false})"
        ));
    }

    #[test]
    fn results_are_read_from_the_page() {
        let value = JSValue::Object(HashMap::from([
            ("total".to_owned(), JSValue::Number(12.0)),
            ("index".to_owned(), JSValue::Number(2.0)),
            ("capped".to_owned(), JSValue::Boolean(false)),
        ]));
        assert_eq!(
            Found::from_js(&value),
            Some(Found {
                total: 12,
                index: 2,
                capped: false
            })
        );
        assert_eq!(Found::from_js(&JSValue::Undefined), None);
        let negative = JSValue::Object(HashMap::from([
            ("total".to_owned(), JSValue::Number(-1.0)),
            ("index".to_owned(), JSValue::Number(0.0)),
        ]));
        assert_eq!(Found::from_js(&negative), None);
    }
}
