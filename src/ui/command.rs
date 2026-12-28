use super::*;
use crate::engines::Mark;

const MAX_ROWS: usize = 7;
const ROW_HEIGHT: f32 = 36.0;
const SITE_HEIGHT: f32 = 50.0;
const ROW_GAP: f32 = 5.0;
const CAPTION_HEIGHT: f32 = 24.0;
const FIELD_HEIGHT: f32 = 44.0;
const PADDING: i8 = 14;

#[derive(Debug, Clone, Copy)]
pub enum CommandMode {
    NewTab,
    CurrentTab,
    TabSearch,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Scope {
    Search,
    Tabs,
    Actions,
}

pub struct CommandBar {
    mode: CommandMode,
    scope: Scope,
    query: String,
    completion: Option<Completion>,
    selection: usize,
    select_all: bool,
    reset_scroll: bool,
    /// The non-morphing palette has a short entrance too. Its text field
    /// stays at its full width so immediate typing and completion work.
    appeared: Option<f64>,
    transition: Option<Transition>,
}

struct Transition {
    origin: Rect,
    opened_at: Option<f64>,
    closing: Option<(f64, f32)>,
}

impl Transition {
    fn progress(&mut self, now: f64, duration: f32) -> f32 {
        if duration <= 0.0 {
            return if self.closing.is_some() { 0.0 } else { 1.0 };
        }
        let opened = *self.opened_at.get_or_insert(now);
        let (started, elapsed) = if let Some((closed, from)) = self.closing {
            (from, -((now - closed) as f32))
        } else {
            (0.0, (now - opened) as f32)
        };
        (started + elapsed / duration).clamp(0.0, 1.0)
    }
}

impl CommandBar {
    pub fn new(mode: CommandMode, address: &str) -> Self {
        Self {
            mode,
            scope: if matches!(mode, CommandMode::TabSearch) {
                Scope::Tabs
            } else {
                Scope::Search
            },
            query: match mode {
                CommandMode::NewTab | CommandMode::TabSearch => String::new(),
                CommandMode::CurrentTab => address.to_owned(),
            },
            completion: None,
            selection: 0,
            select_all: true,
            reset_scroll: true,
            appeared: None,
            transition: None,
        }
    }

    pub(crate) fn from_new_tab(origin: Rect) -> Self {
        Self {
            transition: Some(Transition {
                origin,
                opened_at: None,
                closing: None,
            }),
            ..Self::new(CommandMode::CurrentTab, "")
        }
    }

    pub(crate) fn opened_from_home(&self) -> bool {
        self.transition.is_some()
    }

    fn scope(&self) -> Scope {
        if self.scope == Scope::Search && self.query.trim_start().starts_with('>') {
            Scope::Actions
        } else {
            self.scope
        }
    }

    fn change_scope(&mut self, next: Scope, address: &str) {
        if let Some(completion) = self.completion.take() {
            self.query.truncate(completion.typed);
        }
        // Never feed an initially selected address to the action picker.
        // Keep what the person typed when they change where to search.
        if self.scope == Scope::Search && self.query == address {
            self.query.clear();
        } else if self.scope() == Scope::Actions {
            self.query = self
                .query
                .trim_start()
                .trim_start_matches('>')
                .trim_start()
                .to_owned();
        }
        self.scope = next;
        self.selection = 0;
        self.reset_scroll = true;
        self.select_all = true;
    }

    fn result_mode(&self) -> CommandMode {
        if self.scope == Scope::Tabs {
            CommandMode::TabSearch
        } else if matches!(self.mode, CommandMode::NewTab) {
            CommandMode::NewTab
        } else {
            CommandMode::CurrentTab
        }
    }

    fn prepare_editor(&mut self, ctx: &egui::Context, id: Id) -> bool {
        if std::mem::take(&mut self.select_all) {
            // TextEdit processes input as it draws, including a paste in the
            // same frame as ⌘L. Start with a fresh undo history for each bar.
            let mut state = egui::text_edit::TextEditState::default();
            state
                .cursor
                .set_char_range(Some(egui::text::CCursorRange::select_all_str(&self.query)));
            state.store(ctx, id);
            ctx.memory_mut(|memory| memory.request_focus(id));
        }
        ctx.memory(|memory| memory.has_focus(id))
    }
}

fn query_field(ui: &mut Ui, edit: TextEdit<'_>, editing: bool) -> egui::text_edit::TextEditOutput {
    let editor = crate::overlay_glass::text_field(ui, edit);
    // On first open the modal measures its contents with disabled widgets.
    // Registering the editor then clears focus. Restore only focus, keeping
    // any text and caret changes already made by an immediate keystroke.
    if editing && ui.is_sizing_pass() {
        editor.response.request_focus();
    }
    editor
}

fn next_selection(current: usize, count: usize, down: bool, up: bool) -> usize {
    match (down, up) {
        _ if count == 0 => 0,
        (true, _) => (current + 1) % count,
        (_, true) => (current + count - 1) % count,
        _ => current.min(count - 1),
    }
}

struct ResultRow<'a> {
    title: &'a str,
    site: Option<&'a str>,
    detail: &'a str,
    mark: Mark,
    action: UiAction,
}

impl ResultRow<'_> {
    fn height(&self) -> f32 {
        if self.site.is_some() {
            SITE_HEIGHT
        } else {
            ROW_HEIGHT
        }
    }

    fn activate(self, new_tab: bool) -> UiAction {
        if new_tab {
            match self.action {
                UiAction::Navigate(url) => return UiAction::OpenAddress(url),
                UiAction::SelectTab(_) if let Some(url) = self.site => {
                    return UiAction::OpenAddress(url.to_owned());
                },
                _ => {},
            }
        }
        self.action
    }
}

/// The editor selects the added suffix. The original, ASCII prefix keeps
/// driving all other rows, including the plain search directly below it.
struct Completion {
    typed: usize,
    origin: String,
}

fn complete_host(query: &str, address: &str) -> Option<(String, Completion)> {
    // Don't extend a complete address to a different domain, or guess while
    // someone is typing a command, a path, a port or a multi-word search.
    if query.len() < 2
        || !query
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-')
        || typed_address(query).is_some()
    {
        return None;
    }
    let url = url::Url::parse(address).ok()?;
    if url.scheme() != "https"
        || url.port().is_some()
        || !url.username().is_empty()
        || url.password().is_some()
    {
        return None;
    }
    let domain = url.domain()?;
    let host = domain.strip_prefix("www.").unwrap_or(domain);
    let prefix = host.get(..query.len())?;
    if !host.contains('.')
        || !prefix.eq_ignore_ascii_case(query)
        || host.split('.').any(|label| label.starts_with("xn--"))
    {
        return None;
    }
    Some((
        format!("{query}{}", &host[query.len()..]),
        Completion {
            typed: query.len(),
            origin: format!("https://{domain}/"),
        },
    ))
}

/// Only direct text entry may create a selection. Pasting, deleting, undo
/// and IME composition must leave the field exactly as the editor made it.
fn can_complete(
    events: &[egui::Event],
    cursor: Option<egui::text::CCursorRange>,
    query: &str,
) -> bool {
    cursor.is_some_and(|range| range.is_empty() && range.primary.index == query.len().into())
        && events.iter().any(|e| matches!(e, egui::Event::Text(_)))
        && !events.iter().any(|e| {
            matches!(
                e,
                egui::Event::Ime(_)
                    | egui::Event::Paste(_)
                    | egui::Event::Key {
                        key: Key::Backspace | Key::Delete,
                        pressed: true,
                        ..
                    }
            )
        })
}

/// The bar's corner while it opens, `open` of the way: a page card's at first,
/// and a dialog's once it has settled.
fn opening_radius(palette: &Palette, open: f32) -> f32 {
    egui::lerp(
        f32::from(palette.radius(Tier::Panel))..=f32::from(palette.radius(Tier::Dialog)),
        open,
    )
}

/// Keep the modes visible beside the close button. The current/new tab
/// destination stays separate from the choice of where to look.
fn scope_buttons(ui: &mut Ui, area: Rect, palette: &Palette, bar: &mut CommandBar, address: &str) {
    let scopes = [
        (Scope::Search, Icon::Search, tr("common-search")),
        (Scope::Tabs, Icon::Tabs, tr("sidebar-open-tabs")),
        (Scope::Actions, Icon::Sliders, tr("command-actions")),
    ];
    let widths = scopes.map(|(_, _, label)| {
        ui.painter()
            .layout_no_wrap(label.to_owned(), FontId::proportional(12.), palette.text)
            .size()
            .x
            + 33.
    });
    let labels = widths.iter().sum::<f32>() + 6. <= area.width();
    let mut x = area.left();
    for (index, (scope, icon, label)) in scopes.into_iter().enumerate() {
        let w = if labels {
            widths[index]
        } else {
            ((area.width() - 6.) / 3.).min(32.)
        };
        let rect = Rect::from_min_size(pos2(x, area.top()), vec2(w, area.height()));
        let response = ui.interact(rect, ui.scope_id().with(("scope", index)), Sense::click());
        let selected = bar.scope() == scope;
        response.widget_info(|| {
            egui::WidgetInfo::selected(egui::Role::RadioButton, true, selected, label)
        });
        let ink = icons::tool_ink(ui, &response, palette, selected);
        let centre = if labels {
            rect.left_center() + vec2(14., 0.)
        } else {
            rect.center()
        };
        icons::draw_icon(
            ui.painter(),
            Rect::from_center_size(centre, vec2(14., 14.)),
            icon,
            ink,
        );
        if labels {
            ui.painter().text(
                rect.left_center() + vec2(25., 0.),
                Align2::LEFT_CENTER,
                label,
                FontId::proportional(12.),
                ink,
            );
        }
        let response = if labels {
            response
        } else {
            response.on_hover_text(label)
        };
        if response.clicked() {
            bar.change_scope(scope, address);
            ui.ctx().request_repaint();
        }
        x += w + 3.;
    }
}

pub(super) fn draw(root: &Ui, chrome: &mut ChromeContext, actions: &mut Vec<UiAction>) -> bool {
    let Some(mut bar) = chrome.browser.command_bar.take() else {
        return false;
    };
    let ctx = root.ctx();
    let palette = chrome.palette;
    let id = Id::unique("heion_command_bar");
    let window = ctx.content_rect();
    let top = (window.height() * 0.12).clamp(24.0, 56.0);
    let width = (window.width() - 64.0).clamp(1.0, 568.0);
    let now = ctx.input(|input| input.time);
    let duration = palette.material.animation;
    let arrival = if duration > 0.0 && !bar.opened_from_home() {
        let start = *bar.appeared.get_or_insert(now);
        glass::ease_out(((now - start) as f32 / duration).clamp(0.0, 1.0))
    } else {
        1.0
    };
    let top = top + 12.0 * (1.0 - arrival);
    let mut progress = 1.0;
    let mut closing = false;
    let mut area = egui::Modal::default_area(id)
        .anchor(Align2::CENTER_TOP, vec2(0.0, top))
        .fade_in(false);
    let mut field = Rect::from_min_size(
        pos2(
            window.center().x - width * 0.5,
            window.top() + top + f32::from(PADDING) + CAPTION_HEIGHT + ROW_GAP,
        ),
        vec2(width, FIELD_HEIGHT),
    );
    if let Some(transition) = &mut bar.transition {
        progress = transition.progress(now, duration);
        closing = transition.closing.is_some();
        if closing && progress <= 0.0 {
            ctx.request_repaint();
            return false;
        }
        field = lerp_rect(transition.origin, field, crate::glass::ease_out(progress));
    }
    let eased = crate::glass::ease_out(progress);
    let padding = (f32::from(PADDING) * eased).round() as i8;
    let caption_height = CAPTION_HEIGHT * eased;
    let spacing = ROW_GAP * eased;
    if bar.opened_from_home() {
        let margin = f32::from(padding);
        area = egui::Area::new(id)
            .kind(egui::UiKind::Modal)
            .sense(Sense::hover())
            .order(egui::Order::Foreground)
            .fixed_pos(field.min - vec2(margin, margin + caption_height + spacing))
            .constrain(false)
            .fade_in(false);
    }
    let shade = Color32::from_black_alpha(if palette.dark { 105 } else { 53 });
    let width = field.width().max(1.0);
    let modal = egui::Modal::new(id)
        .area(area)
        .backdrop_color(shade.gamma_multiply(eased * arrival))
        .frame(Frame::NONE)
        .show(ctx, |ui| {
            let surface = crate::overlay_glass::Surface::begin(ui);
            if arrival < 1.0 {
                ctx.request_repaint();
                if !cfg!(target_os = "macos") || !surface.is_native() {
                    ui.multiply_opacity(0.45 + 0.55 * arrival);
                }
            }
            let mut frame = Frame::NONE.inner_margin(padding);
            if !surface.is_native() {
                frame = frame
                    .fill(palette.surface)
                    .stroke(Stroke::new(1.0_f32, palette.border))
                    // Opens at a panel's corner and rounds out as it settles.
                    .corner_radius(opening_radius(&palette, eased).round() as u8)
                    .shadow(egui::epaint::Shadow {
                        offset: [0, 14],
                        blur: 38,
                        spread: 0,
                        color: Color32::from_black_alpha(95).gamma_multiply(eased),
                    });
            }
            let card = frame.show(ui, |ui| {
                ui.set_width(width);
                ui.spacing_mut().item_spacing.y = spacing;
                if closing {
                    ui.disable();
                }
                let edit_id = id.with("query");
                // Resolve focus before the scope controls. On a scope click
                // egui finishes moving focus at the end of the frame. The
                // new editor selection belongs to the following frame.
                // Leave Enter to a focused result.
                let editing = bar.prepare_editor(ctx, edit_id);
                let consume =
                    |mods, key| editing && ui.input_mut(|input| input.consume_key(mods, key));
                let down = consume(egui::Modifiers::NONE, Key::ArrowDown);
                let up = consume(egui::Modifiers::NONE, Key::ArrowUp);
                let new_tab = consume(egui::Modifiers::COMMAND, Key::Enter);
                let enter = new_tab || consume(egui::Modifiers::NONE, Key::Enter);

                let caption = match bar.mode {
                    CommandMode::NewTab => tr("common-new-tab"),
                    CommandMode::CurrentTab => tr("command-current-tab"),
                    CommandMode::TabSearch => tr("command-switch-tab"),
                };
                let (title, _) =
                    ui.allocate_exact_size(vec2(width, caption_height), Sense::hover());
                if eased > 0.35 {
                    let alpha = ((eased - 0.35) / 0.65).clamp(0.0, 1.0);
                    let ink = palette.text_muted.gamma_multiply(alpha);
                    let mark = title.left_center() + vec2(9.0, 0.0);
                    for (offset, ink) in [
                        (-3.2, palette.accent_ink()),
                        (
                            3.2,
                            theme::mix(
                                palette.accent_ink(),
                                Color32::from_rgb(147, 136, 255),
                                0.72,
                            ),
                        ),
                    ] {
                        let shift = vec2(offset * (2.0 - arrival), 0.0);
                        ui.painter().rect_filled(
                            Rect::from_center_size(mark + shift, vec2(3.6, 12.0 * eased)),
                            2,
                            ink.gamma_multiply(alpha),
                        );
                    }
                    if eased >= 0.97 && width >= 176. {
                        let mut modes = title.shrink2(vec2(29., 0.));
                        // Keep the destination visible when there is room.
                        if width >= 490. && !matches!(bar.mode, CommandMode::TabSearch) {
                            let mut dest = modes;
                            dest.max.x = dest.left() + 123.;
                            crate::overlay_glass::row_label(
                                ui,
                                dest,
                                caption,
                                FontId::proportional(12.),
                                ink,
                            );
                            modes.min.x = dest.right() + 8.;
                        }
                        scope_buttons(ui, modes, &palette, &mut bar, &chrome.browser.address_bar);
                    }
                    let close = Rect::from_center_size(
                        title.right_center() - vec2(13.0, 0.0),
                        vec2(24.0, caption_height),
                    );
                    let response = ui.interact(close, id.with("close"), Sense::click());
                    response.widget_info(|| {
                        egui::WidgetInfo::labeled(egui::Role::Button, true, tr("common-close"))
                    });
                    if response.hovered() {
                        ui.painter().rect_filled(
                            close,
                            palette.corner(Tier::Control),
                            palette.surface_hover,
                        );
                    }
                    if response.has_focus() {
                        icons::paint_focus(ui, &palette, close, Tier::Control);
                    }
                    if response.on_hover_text(tr("common-close")).clicked() {
                        ui.close();
                    }
                    icons::draw_icon(
                        ui.painter(),
                        Rect::from_center_size(close.center(), vec2(13.0, 13.0)),
                        Icon::Close,
                        ink,
                    );
                }
                let switching = bar.scope == Scope::Tabs;
                let actions_only = bar.scope == Scope::Actions;
                let open_copy =
                    !switching && (new_tab || ui.input(|input| input.modifiers.command));
                let query_font = FontId::proportional(15.0 + 4.0 * eased);
                // The engine while this is a search, before anything is typed
                // as well, and a globe once it reads as an address.
                let (mark, hint) = if actions_only {
                    (Mark::Icon(Icon::Sliders), tr("command-actions"))
                } else if switching {
                    (Mark::Icon(Icon::Tabs), tr("tabs-search"))
                } else {
                    (
                        mark(bar.query.trim(), chrome),
                        tr("command-search-placeholder"),
                    )
                };
                let edit = TextEdit::singleline(&mut bar.query)
                    .id(edit_id)
                    .font(query_font.clone())
                    .text_color(palette.text)
                    .hint_text(RichText::new(hint).font(query_font))
                    .prefix(mark.atoms(ctx, 16.0 + 3.0 * eased, palette.text_muted))
                    .align(egui::Align2::LEFT_CENTER)
                    .desired_width(width)
                    .min_size(vec2(0.0, field.height()))
                    .margin(Margin::symmetric(12, 11))
                    .background_color(palette.surface);
                let mut editor = query_field(ui, edit, editing);
                editor
                    .response
                    .widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, hint));
                let changed = editor.response.changed();
                let cursor = editor.state.cursor.char_range();
                if changed {
                    bar.selection = 0;
                    bar.completion = None;
                    ctx.request_repaint();
                } else if let Some(completion) = &mut bar.completion {
                    let suffix = completion.typed.into()..bar.query.len().into();
                    if cursor.is_none_or(|range| range.as_sorted_char_range() != suffix) {
                        // Right or End accepts the suggestion. Keep the exact
                        // origin (including www) until the text changes.
                        completion.typed = bar.query.len();
                    }
                }
                let private = chrome.browser.workspaces[chrome.browser.active_workspace].private;
                let prefix = bar.completion.as_ref().map_or(bar.query.len(), |c| c.typed);
                let query = bar.query[..prefix].trim();
                let history = if switching || actions_only || private || query.starts_with('>') {
                    Vec::new()
                } else {
                    chrome.library.search(query, MAX_ROWS).to_vec()
                };
                if changed
                    && editor.response.has_focus()
                    && let Some(&top) = history.first()
                    && ui.input(|input| can_complete(&input.raw.events, cursor, &bar.query))
                    && let Some((text, completion)) =
                        complete_host(&bar.query, &chrome.library.history[top].url)
                {
                    bar.query = text;
                    bar.completion = Some(completion);
                    editor
                        .state
                        .cursor
                        .set_char_range(Some(egui::text::CCursorRange::two(
                            egui::text::CCursor::new(prefix),
                            egui::text::CCursor::new(bar.query.chars().count()),
                        )));
                    editor.state.store(ctx, editor.response.id);
                }
                let commands = actions_only.then(|| format!(">{}", bar.query));
                let rows = results(
                    commands.as_deref().unwrap_or(&bar.query),
                    bar.completion.as_ref(),
                    bar.result_mode(),
                    chrome,
                    &history,
                );
                ui.add_space(5.0 * eased);
                let max = rows.len();
                bar.selection = next_selection(bar.selection, max, down, up);
                let mut chosen = None;
                let reveal = ((eased - 0.22) / 0.78).clamp(0.0, 1.0);
                let available = window.bottom() - ui.cursor().top() - f32::from(padding) - 16.0;
                // Tab and action search keep every match reachable in the same compact palette.
                let natural_height = rows
                    .iter()
                    .take(MAX_ROWS)
                    .map(ResultRow::height)
                    .sum::<f32>()
                    .max(ROW_HEIGHT)
                    + max.min(MAX_ROWS).saturating_sub(1) as f32 * spacing;
                let results_height = natural_height.min(available.max(0.0)) * reveal;
                if results_height <= 0.0 {
                    return if enter && editor.response.has_focus() {
                        rows.into_iter()
                            .nth(bar.selection)
                            .map(|row| row.activate(open_copy))
                    } else {
                        None
                    };
                }
                // An Area starts with its last frame's size. Give the list
                // its own bounds so the folded field cannot cap its height.
                let (bounds, _) =
                    ui.allocate_exact_size(vec2(width, results_height), Sense::hover());
                let mut list = ui.new_child(
                    egui::UiBuilder::new()
                        .id_salt("results")
                        .max_rect(bounds)
                        .layout(egui::Layout::top_down(egui::Align::Min)),
                );
                list.set_clip_rect(ui.clip_rect().intersect(bounds));
                let mut scroll = egui::ScrollArea::vertical();
                if std::mem::take(&mut bar.reset_scroll) {
                    scroll = scroll.vertical_scroll_offset(0.0);
                }
                scroll
                    .animated(!switching && !actions_only && palette.material.animation > 0.0)
                    .max_height(results_height)
                    .min_scrolled_height(0.0)
                    .auto_shrink([false, false])
                    .show(&mut list, |ui| {
                        ui.multiply_opacity(reveal);
                        if rows.is_empty() {
                            ui.label(
                                RichText::new(if switching {
                                    tr("tabs-no-match")
                                } else {
                                    tr("command-no-matches")
                                })
                                .color(palette.text_muted),
                            );
                            return;
                        }
                        ctx.accesskit_node_builder(ui.unique_id(), |node| {
                            node.set_role(egui::Role::ListBox);
                            node.set_label(hint);
                        });
                        ctx.accesskit_node_builder(edit_id, |node| {
                            node.push_controlled(ui.unique_id().accesskit_id());
                        });
                        for (index, row) in rows.into_iter().enumerate() {
                            let response = result_row(
                                ui,
                                &row,
                                index,
                                &mut bar.selection,
                                &editor.response,
                                &palette,
                                chrome.saved_favicons,
                            );
                            let selected = index == bar.selection && editor.response.has_focus();
                            if response.gained_focus() || (selected && (down || up || changed)) {
                                response.scroll_to_me(None);
                            }
                            if response.clicked() || (enter && selected) {
                                chosen = Some(row.activate(open_copy));
                            }
                        }
                    });
                chosen
            });
            if !surface.is_native() {
                let radius = opening_radius(&palette, eased);
                crate::rim::touch(ui.painter(), card.response.rect, radius, palette.dark);
            }
            surface.fade(0.45 + 0.55 * arrival).finish(
                ui,
                card.response.rect,
                crate::overlay_glass::Role::Dialog,
            );
            card.inner
        });

    if let Some(action) = modal.inner {
        actions.push(action);
    } else if closing || !modal.should_close() {
        chrome.browser.command_bar = Some(bar);
        if progress < 1.0 || closing {
            ctx.request_repaint();
        }
        return true;
    } else if duration > 0.0
        && progress > 0.0
        && let Some(transition) = &mut bar.transition
    {
        transition.closing = Some((now, progress));
        chrome.browser.command_bar = Some(bar);
        ctx.memory_mut(|memory| memory.surrender_focus(id.with("query")));
        ctx.request_repaint();
        return true;
    }
    ctx.memory_mut(|memory| memory.surrender_focus(id.with("query")));
    ctx.request_repaint();
    false
}

/// The current Space first, then other Spaces of the same privacy mode.
/// Keep separate tabs for the same URL, including their individual page state.
fn tab_results<'a>(browser: &'a BrowserState, query: &str) -> Vec<ResultRow<'a>> {
    use crate::library::contains_folded;

    let query = query.trim().to_lowercase();
    let private = browser.workspaces[browser.active_workspace].private;
    let mut hits = Vec::new();
    for (index, space) in browser.workspaces.iter().enumerate() {
        if space.private != private {
            continue;
        }
        let matches_space = contains_folded(&space.name, &query);
        for tab in &space.tabs {
            if Some(tab.id) == browser.active_tab || tab.kind == TabKind::Tabs {
                continue;
            }
            if matches_space
                || contains_folded(&tab.title, &query)
                || contains_folded(&tab.url, &query)
            {
                let rank = (
                    index != browser.active_workspace,
                    std::cmp::Reverse(browser.last_seen.get(&tab.id)),
                );
                hits.push((rank, tab, space.name.as_str()));
            }
        }
    }
    hits.sort_by_key(|(rank, ..)| *rank);
    hits.into_iter()
        .map(|(_, tab, space)| ResultRow {
            title: if tab.title.is_empty() {
                &tab.url
            } else {
                &tab.title
            },
            site: Some(&tab.url),
            detail: space,
            mark: Icon::Browser.into(),
            action: UiAction::SelectTab(tab.id),
        })
        .collect()
}

fn results<'a>(
    text: &'a str,
    completion: Option<&'a Completion>,
    mode: CommandMode,
    chrome: &'a ChromeContext,
    history: &[usize],
) -> Vec<ResultRow<'a>> {
    use crate::library::contains_folded;

    if matches!(mode, CommandMode::TabSearch) {
        return tab_results(chrome.browser, text);
    }
    let query = completion.map_or(text, |c| &text[..c.typed]).trim();
    let workspace = chrome.browser.active_workspace;
    let private = chrome.browser.workspaces[workspace].private;
    let mut results = Vec::with_capacity(MAX_ROWS);
    let command_only = query.starts_with('>');
    let input = query.trim_start_matches('>').trim().to_lowercase();
    let matches = |title: &str, detail: &str| {
        contains_folded(title, &input) || contains_folded(detail, &input)
    };
    let open_url = |url: String| {
        if matches!(mode, CommandMode::NewTab) {
            UiAction::OpenAddress(url)
        } else {
            UiAction::Navigate(url)
        }
    };

    if !query.is_empty() && !command_only {
        let mut addresses = std::collections::HashSet::new();
        if let Some(completion) = completion {
            addresses.insert(completion.origin.as_str());
            results.push(ResultRow {
                title: text,
                site: Some(&completion.origin),
                detail: tr("common-open"),
                mark: Icon::Globe.into(),
                action: open_url(completion.origin.clone()),
            });
        }
        if completion.is_none_or(|c| c.typed < text.len()) {
            results.push(ResultRow {
                title: query,
                site: None,
                detail: if completion.is_some() {
                    tr("common-search")
                } else {
                    tr("command-open-or-search")
                },
                mark: mark(query, chrome),
                // A link of a scheme a site handles opens on that site; any
                // other address the bar does not know is a search.
                action: open_url(
                    handled(query, chrome)
                        .unwrap_or_else(|| normalize_url(query, chrome.settings.search_engine)),
                ),
            });
        }
        for space in &chrome.browser.workspaces {
            if space.private != private {
                continue;
            }
            for tab in &space.tabs {
                if results.len() >= MAX_ROWS - 1 {
                    break;
                }
                if Some(tab.id) != chrome.browser.active_tab
                    && matches(&tab.title, &tab.url)
                    && addresses.insert(tab.url.as_str())
                {
                    results.push(ResultRow {
                        title: &tab.title,
                        site: Some(&tab.url),
                        detail: tr("command-switch-tab"),
                        mark: Icon::Browser.into(),
                        action: UiAction::SelectTab(tab.id),
                    });
                }
            }
        }
        for favourite in &chrome.library.favourites {
            if results.len() >= MAX_ROWS - 1 {
                break;
            }
            if matches(&favourite.title, &favourite.url) && addresses.insert(&favourite.url) {
                results.push(ResultRow {
                    title: &favourite.title,
                    site: Some(&favourite.url),
                    detail: tr("common-favourites"),
                    mark: Icon::Star.into(),
                    action: open_url(favourite.url.clone()),
                });
            }
        }
        // Already ranked: the host typed first, then by how often and how
        // lately each address was visited. See `Library::search`.
        for visit in history
            .iter()
            .filter_map(|&index| chrome.library.history.get(index))
        {
            if results.len() >= MAX_ROWS - 1 {
                break;
            }
            if addresses.insert(&visit.url) {
                results.push(ResultRow {
                    site: Some(&visit.url),
                    title: if visit.title.is_empty() {
                        &visit.url
                    } else {
                        &visit.title
                    },
                    detail: tr("common-history"),
                    mark: Icon::History.into(),
                    action: open_url(visit.url.clone()),
                });
            }
        }
    }
    for (title, icon, action) in commands(
        chrome.browser.active_tab(),
        workspace,
        !chrome.downloads.items.is_empty(),
    ) {
        // The mixed list is a short set of suggestions. The Actions scope
        // is the full menu, including actions below the first screenful.
        if !command_only && results.len() >= MAX_ROWS {
            break;
        }
        if matches(title, "") {
            results.push(ResultRow {
                title,
                site: None,
                detail: if matches!(action, UiAction::OpenCommand(CommandMode::TabSearch)) {
                    if cfg!(target_os = "macos") {
                        "⇧⌘A"
                    } else {
                        "Ctrl+Shift+A"
                    }
                } else {
                    ""
                },
                mark: icon.into(),
                action,
            });
        }
    }
    results
}

/// The site that opens `query`, when it is a link of a scheme one handles.
fn handled(query: &str, chrome: &ChromeContext) -> Option<String> {
    let url = url::Url::parse(query).ok()?;
    chrome.protocol_handlers.destination(&url).map(String::from)
}

/// What stands in front of `query`: the engine it would go to, or what else
/// it is.
fn mark(query: &str, chrome: &ChromeContext) -> Mark {
    if query.starts_with('>') {
        Mark::Icon(Icon::Search)
    } else if typed_address(query).is_some() || handled(query, chrome).is_some() {
        Mark::Icon(Icon::Globe)
    } else {
        Mark::Engine(chrome.settings.search_engine)
    }
}

/// Everything `>` can do, in the order it lists them with nothing typed.
/// Page commands are offered only when there is a page to act on.
fn commands(
    active: Option<&crate::state::Tab>,
    workspace: usize,
    has_downloads: bool,
) -> Vec<(&'static str, Icon, UiAction)> {
    let mut commands = vec![
        (
            tr("command-open-new-tab"),
            Icon::Plus,
            UiAction::NewTab { workspace },
        ),
        (
            tr("command-switch-tab"),
            Icon::Tabs,
            UiAction::OpenCommand(CommandMode::TabSearch),
        ),
    ];
    if let Some(tab) = active {
        if tab.can_go_back {
            commands.push((tr("command-back"), Icon::Back, UiAction::Back));
        }
        if tab.can_go_forward {
            commands.push((tr("command-forward"), Icon::Forward, UiAction::Forward));
        }
        if reloadable(tab.kind) {
            commands.push(if tab.loading {
                (
                    tr("chrome-stop-loading"),
                    Icon::Close,
                    UiAction::StopLoading,
                )
            } else {
                (tr("command-reload"), Icon::Reload, UiAction::Reload)
            });
        }
    }
    if active.is_some_and(|tab| crate::find::has_search(tab.kind, has_downloads)) {
        commands.push((tr("command-find"), Icon::Search, UiAction::FindInPage));
    }
    if let Some(tab) = active.filter(|tab| tab.kind == TabKind::Web) {
        commands.push((
            tr("command-fill-login"),
            Icon::Lock,
            UiAction::FillSavedLogin,
        ));
        commands.push(if tab.pinned {
            (
                tr("command-unpin-tab"),
                Icon::Pin,
                UiAction::TogglePin(tab.id),
            )
        } else {
            (
                tr("command-pin-tab"),
                Icon::Pin,
                UiAction::TogglePin(tab.id),
            )
        });
    }
    commands.extend([
        (
            tr("command-reopen-closed"),
            Icon::Recent,
            UiAction::ReopenClosedTab,
        ),
        (
            tr("command-open-settings"),
            Icon::Gear,
            UiAction::OpenSettings,
        ),
        (
            tr("layout-customize"),
            Icon::Sliders,
            UiAction::CustomizeChrome,
        ),
        (tr("common-history"), Icon::History, UiAction::OpenHistory),
        (tr("tabs-title"), Icon::Tabs, UiAction::OpenTabManager),
        (
            tr("common-downloads"),
            Icon::Download,
            UiAction::OpenDownloads,
        ),
        (
            tr("chrome-new-workspace"),
            Icon::Stack,
            UiAction::NewWorkspace,
        ),
        (
            tr("space-new-private"),
            Icon::Lock,
            UiAction::NewPrivateWorkspace,
        ),
        (
            tr("command-toggle-compact"),
            Icon::Sidebar,
            UiAction::ToggleSidebar,
        ),
        (
            tr("command-suspend-idle"),
            Icon::Moon,
            UiAction::SuspendIdleTabs,
        ),
        (
            tr("command-close-duplicates"),
            Icon::Copy,
            UiAction::CloseDuplicateTabs,
        ),
        // Clearing cannot be taken back, so this opens the choices rather
        // than clearing anything.
        (
            tr("command-clear-browsing-data"),
            Icon::Trash,
            UiAction::OpenSettingsSection(crate::state::SettingsSection::Privacy),
        ),
        (
            tr("command-import-bookmarks"),
            Icon::BookOpen,
            UiAction::ImportBookmarks,
        ),
        (
            tr("command-export-bookmarks"),
            Icon::FileArrowDown,
            UiAction::ExportBookmarks,
        ),
    ]);
    commands
}

fn result_row(
    ui: &mut Ui,
    row: &ResultRow,
    index: usize,
    selection: &mut usize,
    editor: &egui::Response,
    palette: &Palette,
    favicons: &crate::favicons::Store,
) -> egui::Response {
    let (rect, response) =
        ui.allocate_exact_size(vec2(ui.available_width(), row.height()), Sense::click());
    // Arrow keys keep focus in the editor. Tab moves it onto a control
    // whose own click handles Return, including the scope and close buttons.
    let focused = response.has_focus();
    if focused {
        *selection = index;
    }
    let selected = focused || (index == *selection && editor.has_focus());
    let origin = std::cell::LazyCell::new(|| row.site.and_then(site_origin));
    response.widget_info(|| {
        let name = match origin.as_deref() {
            Some(origin) => format!("{}, {origin}, {}", row.title, row.detail),
            None if !row.detail.is_empty() => format!("{}, {}", row.title, row.detail),
            None => row.title.to_owned(),
        };
        egui::WidgetInfo::labeled(egui::Role::ListBoxOption, response.enabled(), name)
    });
    ui.ctx()
        .accesskit_node_builder(response.id, |node| node.set_selected(selected));
    if selected && !focused {
        ui.ctx().accesskit_node_builder(editor.id, |node| {
            node.set_active_descendant(response.id.accesskit_id());
        });
    }
    // Offscreen results still participate in keyboard and screen reader navigation.
    if !ui.is_rect_visible(rect) {
        return response;
    }
    let (ink, muted) = row_ink(palette, if selected { 1.0 } else { 0.0 });
    if selected {
        paint_tab_selection(ui, rect, palette, 1.0);
    } else if response.hovered() {
        ui.painter()
            .rect_filled(rect, palette.corner(Tier::Row), palette.surface_hover);
    }
    if focused {
        icons::paint_focus(ui, palette, rect, Tier::Row);
    }
    let icon = Rect::from_center_size(pos2(rect.left() + 20.0, rect.center().y), vec2(17.0, 17.0));
    if !row
        .site
        .is_some_and(|url| super::art::paint_site_icon(ui, favicons, url, icon))
    {
        row.mark.paint(ui.painter(), icon, muted);
    }
    let detail =
        ui.painter()
            .layout_no_wrap(row.detail.to_owned(), FontId::proportional(11.0), muted);
    let key = if selected && rect.width() >= 325. {
        afterglow::return_key(ui, rect.shrink2(vec2(10., 0.)), palette) + 7.
    } else {
        0.
    };
    let detail_width = if detail.size().x < rect.width() * 0.4 {
        detail.size().x
    } else {
        0.0
    };
    if detail_width > 0.0 {
        ui.painter().galley(
            pos2(
                rect.right() - key - detail_width - 10.0,
                rect.center().y - detail.size().y * 0.5,
            ),
            detail,
            muted,
        );
    }
    let x = rect.left() + 38.0;
    let available = (rect.right() - x - key - detail_width - 24.0).max(0.0);
    let label = |text: &str, y: f32, size: f32, ink| {
        let mut job = egui::text::LayoutJob::simple_singleline(
            text.to_owned(),
            FontId::proportional(size),
            ink,
        );
        job.wrap = egui::text::TextWrapping::truncate_at_width(available);
        let galley = ui.painter().layout_job(job);
        ui.painter()
            .galley(pos2(x, y - galley.size().y * 0.5), galley, ink);
    };
    let center = rect.center().y;
    if let Some(origin) = origin.as_deref() {
        label(row.title, center - 8.0, 13.5, ink);
        label(origin, center + 9.0, 11.5, muted);
    } else {
        label(row.title, center, 13.5, ink);
    }
    response.on_hover_cursor(CursorIcon::PointingHand)
}

fn site_origin(address: &str) -> Option<String> {
    let url = url::Url::parse(address).ok()?;
    matches!(url.scheme(), "http" | "https").then(|| url.origin().ascii_serialization())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tab_moves_the_return_target_and_accessible_selection_together() {
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        let palette = theme::resolve(
            theme::ThemeMode::Dark,
            true,
            theme::AccentColor::Blue,
            &theme::Appearance::default(),
        );
        let favicons = crate::favicons::Store::default();
        let mut selection = 1;
        let mut frame = |key: Option<Key>, initial: bool, expected: Option<usize>| {
            let mut input = egui::RawInput::default();
            if let Some(key) = key {
                input.events.push(egui::Event::Key {
                    key,
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers: egui::Modifiers::NONE,
                });
            }
            let mut clicked = None;
            let mut ids = [egui::accesskit::NodeId(0); 2];
            let mut out = ctx.run_ui(input, |ui| {
                let editor = ui.text_edit_singleline(&mut String::new());
                if initial {
                    editor.request_focus();
                }
                for (index, title) in ["First", "Second"].into_iter().enumerate() {
                    let row = ResultRow {
                        title,
                        site: None,
                        detail: "",
                        mark: Icon::Tabs.into(),
                        action: UiAction::OpenTabManager,
                    };
                    let button = result_row(
                        ui,
                        &row,
                        index,
                        &mut selection,
                        &editor,
                        &palette,
                        &favicons,
                    );
                    ids[index] = button.id.accesskit_id();
                    if button.clicked() {
                        clicked = Some(index);
                    }
                }
                let _ = ui.button("Close");
            });
            out.textures_delta.clear();
            let tree = out.platform_output.accesskit_update.unwrap();
            for (index, id) in ids.into_iter().enumerate() {
                let (_, node) = tree
                    .nodes
                    .iter()
                    .find(|(candidate, _)| *candidate == id)
                    .unwrap();
                assert_eq!(node.role(), egui::Role::ListBoxOption);
                assert_eq!(node.is_selected(), Some(expected == Some(index)));
                if expected == Some(index) {
                    if initial {
                        assert!(
                            tree.nodes
                                .iter()
                                .any(|(_, n)| n.active_descendant() == Some(id))
                        );
                    } else {
                        assert_eq!(tree.focus, id);
                    }
                }
            }
            clicked
        };
        frame(None, true, Some(1));
        frame(Some(Key::Tab), false, Some(0));
        frame(Some(Key::Tab), false, Some(1));
        assert_eq!(frame(Some(Key::Enter), false, Some(1)), Some(1));
        frame(Some(Key::Tab), false, None);
        assert_eq!(frame(Some(Key::Enter), false, None), None);
    }

    #[test]
    fn palette_actions_match_the_available_page_controls() {
        use crate::state::Tab;

        let id = TabId::from_raw(1);
        let downloads = Tab::new_downloads(id);
        assert!(
            !commands(Some(&downloads), 0, true)
                .iter()
                .any(|(_, _, action)| matches!(
                    action,
                    UiAction::TogglePin(_) | UiAction::Reload | UiAction::Back | UiAction::Forward
                ))
        );
        let mut web = Tab::new(id, "https://example.test");
        web.can_go_back = true;
        let list = commands(Some(&web), 0, false);
        assert!(
            list.iter()
                .any(|(_, _, action)| matches!(action, UiAction::TogglePin(tab) if *tab == id))
        );
        assert!(
            list.iter()
                .any(|(_, _, action)| matches!(action, UiAction::Back))
        );
        assert!(
            !list
                .iter()
                .any(|(_, _, action)| matches!(action, UiAction::Forward))
        );
        web.loading = true;
        let list = commands(Some(&web), 0, false);
        assert!(
            list.iter()
                .any(|(_, _, action)| matches!(action, UiAction::StopLoading))
        );
        assert!(
            !list
                .iter()
                .any(|(_, _, action)| matches!(action, UiAction::Reload))
        );
    }

    #[test]
    fn changing_scope_preserves_the_typed_query_and_destination() {
        let address = "https://example.test/";
        let mut current = CommandBar::new(CommandMode::CurrentTab, address);
        current.change_scope(Scope::Tabs, address);
        assert!(current.query.is_empty());
        current.query = "Résumé".into();
        current.change_scope(Scope::Actions, address);
        assert_eq!(current.query, "Résumé");
        assert!(matches!(current.result_mode(), CommandMode::CurrentTab));
        let mut new = CommandBar::new(CommandMode::NewTab, address);
        new.query = "> settings".into();
        assert_eq!(new.scope(), Scope::Actions);
        new.change_scope(Scope::Tabs, address);
        assert_eq!(new.query, "settings");
        assert!(matches!(new.result_mode(), CommandMode::TabSearch));
        new.change_scope(Scope::Search, address);
        assert!(matches!(new.result_mode(), CommandMode::NewTab));
        assert!(new.select_all && new.reset_scroll);
    }

    #[test]
    fn tab_switcher_finds_open_tabs_in_the_same_privacy_mode() {
        let mut browser = BrowserState::new("https://home.example/");
        let work = browser.add_workspace("Research");
        let report = browser.add_tab(work, "https://work.example/report");
        browser.tab_mut(report).unwrap().title = "Résumé".into();
        let private = browser.add_private_workspace("Personal");
        let secret = browser.add_tab(private, "https://secret.example/");
        browser.find_or_create_tab_manager();
        for query in ["", "  RÉSUMÉ  ", "work.EXAMPLE", "research"] {
            let rows = tab_results(&browser, query);
            assert_eq!(rows.len(), 1);
            assert_eq!(rows[0].detail, "Research");
            assert!(matches!(rows[0].action, UiAction::SelectTab(id) if id == report));
        }
        assert!(tab_results(&browser, "secret").is_empty());
        assert!(browser.select_tab(secret));
        assert!(tab_results(&browser, "").is_empty());
    }

    #[test]
    fn tab_switcher_reaches_duplicates_beyond_the_first_screen() {
        let mut browser = BrowserState::new("https://other.example/");
        let other = browser.active_tab.unwrap();
        let work = browser.add_workspace("Work");
        let active = browser.add_tab(work, "https://active.example/");
        let mut recent = active;
        for _ in 0..=MAX_ROWS {
            recent = browser.add_tab(work, "https://same.example/");
        }
        assert!(browser.select_tab(recent));
        assert!(browser.select_tab(active));
        let mut bar = CommandBar::new(CommandMode::TabSearch, &browser.address_bar);
        assert!(bar.query.is_empty());
        let rows = tab_results(&browser, &bar.query);
        assert_eq!(rows.len(), MAX_ROWS + 2);
        assert!(matches!(rows[0].action, UiAction::SelectTab(id) if id == recent));
        bar.selection = next_selection(bar.selection, rows.len(), false, true);
        let chosen = rows.into_iter().nth(bar.selection).unwrap();
        assert!(matches!(chosen.activate(false), UiAction::SelectTab(id) if id == other));
        assert_eq!(next_selection(bar.selection, 0, true, false), 0);
    }

    fn type_in_fresh_modal(
        mode: CommandMode,
        frames: impl IntoIterator<Item = Vec<egui::Event>>,
    ) -> String {
        let ctx = egui::Context::default();
        let id = Id::unique("heion_command_bar");
        let edit_id = id.with("query");
        let mut bar = CommandBar::new(mode, "https://example.test/前");
        for events in frames {
            let raw = egui::RawInput {
                events,
                ..Default::default()
            };
            let mut frame = ctx.run_ui(raw, |root| {
                egui::Modal::new(id).show(root.ctx(), |ui| {
                    let editing = bar.prepare_editor(ui.ctx(), edit_id);
                    let edit = TextEdit::singleline(&mut bar.query)
                        .id(edit_id)
                        .hint_text("Search");
                    query_field(ui, edit, editing);
                });
            });
            frame.textures_delta.clear();
            assert!(ctx.memory(|memory| memory.has_focus(edit_id)));
        }
        bar.query
    }

    #[test]
    fn typing_after_a_scope_click_goes_to_the_field() {
        let ctx = egui::Context::default();
        crate::redraw::install_fonts(&ctx);
        let mut bar = CommandBar::new(CommandMode::CurrentTab, "heion://downloads");
        let palette = theme::resolve(
            theme::ThemeMode::Dark,
            true,
            theme::AccentColor::Blue,
            &theme::Appearance::default(),
        );
        let id = Id::unique("command_focus_test");
        let edit_id = id.with("query");
        let mut pos = pos2(0., 0.);
        for frame in 0..8 {
            let events = match frame {
                2 => vec![egui::Event::PointerMoved(pos)],
                3 | 4 => vec![egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: frame == 3,
                    modifiers: egui::Modifiers::NONE,
                }],
                5 => vec![egui::Event::Text("H".into())],
                6 => vec![egui::Event::Text("i".into())],
                _ => Vec::new(),
            };
            let mut out = ctx.run_ui(
                egui::RawInput {
                    events,
                    ..Default::default()
                },
                |ui| {
                    egui::Modal::new(id).show(ui.ctx(), |ui| {
                        // Force the compact, icon-only header, independent of language.
                        let (area, _) = ui.allocate_exact_size(vec2(140., 24.), Sense::hover());
                        pos = area.left_center() + vec2(50., 0.);
                        let editing = bar.prepare_editor(ui.ctx(), edit_id);
                        scope_buttons(ui, area, &palette, &mut bar, "heion://downloads");
                        let edit = TextEdit::singleline(&mut bar.query).id(edit_id);
                        query_field(ui, edit, editing);
                    });
                },
            );
            out.textures_delta.clear();
        }
        assert_eq!(bar.scope(), Scope::Tabs);
        assert_eq!(bar.query, "Hi");
        assert!(ctx.memory(|m| m.has_focus(edit_id)));
    }

    #[test]
    fn first_tab_search_keeps_focus_until_typing_begins() {
        let frames = [vec![], vec![], vec![egui::Event::Text("site".into())]];
        assert_eq!(type_in_fresh_modal(CommandMode::TabSearch, frames), "site");
        let immediate = ["si", "te"].map(|text| vec![egui::Event::Text(text.into())]);
        assert_eq!(
            type_in_fresh_modal(CommandMode::TabSearch, immediate),
            "site"
        );
    }

    #[test]
    fn immediate_input_replaces_the_address_and_keeps_the_caret_at_the_end() {
        for event in [
            egui::Event::Text("新".into()),
            egui::Event::Paste("新".into()),
        ] {
            let frames = [vec![event], vec![egui::Event::Text("聞".into())]];
            assert_eq!(type_in_fresh_modal(CommandMode::CurrentTab, frames), "新聞");
        }
    }

    #[test]
    fn completion_uses_the_ranked_host_without_replaying_the_visit() {
        let mut library = crate::library::Library::default();
        for (i, url) in [
            "https://www.github.com/work?q=secret#readme",
            "https://gitlab.com/",
            "https://www.github.com/work?q=secret#readme",
        ]
        .iter()
        .enumerate()
        {
            library.record(url, "Code", i as i64);
        }
        let top = library.search("GiT", MAX_ROWS)[0];
        let (display, completion) = complete_host("GiT", &library.history[top].url).unwrap();
        assert_eq!(display, "GiThub.com");
        assert_eq!(&display[..completion.typed], "GiT");
        assert_eq!(completion.origin, "https://www.github.com/");
    }

    #[test]
    fn completion_preserves_explicit_addresses_commands_and_searches() {
        for query in [
            "g",
            ">git",
            "git ",
            "git repo",
            "git.org",
            "localhost:3000",
            "https://git",
            "日本",
        ] {
            assert!(
                complete_host(query, "https://git.org.example/").is_none(),
                "{query}"
            );
        }
        for address in [
            "http://github.com/",
            "https://git:secret@github.com/",
            "https://github.com:1234/",
            "https://other.example/git",
            "https://git.xn--bcher-kva.de/",
        ] {
            assert!(complete_host("git", address).is_none(), "{address}");
        }
        assert_eq!(
            site_origin("https://a:b@host.test:8443/path?q=1").as_deref(),
            Some("https://host.test:8443")
        );
    }

    #[test]
    fn only_direct_typing_at_the_end_completes_the_field() {
        let cursor = |index: usize| {
            Some(egui::text::CCursorRange::one(egui::text::CCursor::new(
                index,
            )))
        };
        let typed = egui::Event::Text("t".to_owned());
        assert!(can_complete(std::slice::from_ref(&typed), cursor(3), "git"));
        assert!(!can_complete(
            std::slice::from_ref(&typed),
            cursor(2),
            "git"
        ));
        assert!(!can_complete(
            &[egui::Event::Paste("git".into())],
            cursor(3),
            "git"
        ));
        assert!(!can_complete(
            &[egui::Event::Ime(egui::ImeEvent::Commit("t".into())), typed],
            cursor(3),
            "git"
        ));
        assert!(!can_complete(&[], cursor(3), "git"));
    }

    #[test]
    fn command_return_opens_a_new_tab_and_keeps_actions_intact() {
        let row = || ResultRow {
            title: "Test",
            site: None,
            detail: "",
            mark: Icon::Globe.into(),
            action: UiAction::Navigate("https://example.org/".to_owned()),
        };
        assert!(matches!(row().activate(false), UiAction::Navigate(_)));
        assert!(
            matches!(row().activate(true), UiAction::OpenAddress(url) if url == "https://example.org/")
        );
        let stop = ResultRow {
            action: UiAction::StopLoading,
            ..row()
        };
        assert!(matches!(stop.activate(true), UiAction::StopLoading));
    }

    #[test]
    fn search_morph_reverses_from_its_current_position() {
        let origin = Rect::from_min_size(pos2(50.0, 200.0), vec2(650.0, 54.0));
        let mut bar = CommandBar::from_new_tab(origin);
        let transition = bar.transition.as_mut().unwrap();
        assert_eq!(transition.progress(1.0, 0.25), 0.0);
        let partial = transition.progress(1.125, 0.25);
        assert_eq!(partial, 0.5);
        transition.closing = Some((1.125, partial));
        assert_eq!(transition.progress(1.125, 0.25), partial);
        assert_eq!(transition.progress(1.25, 0.25), 0.0);
        assert_eq!(transition.progress(1.125, 0.0), 0.0);
    }
}
