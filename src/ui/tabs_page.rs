//! heion://tabs — tabs in Spaces of the same privacy mode: which are awake
//! and which asleep, what Heion is using, and the means to put tabs to
//! sleep, wake them, pin them, send them to another Space or close them.
//!
//! Reached from the fixed row at the top of the sidebar's open tabs, which
//! cannot be closed or moved, and by typing its address.

use std::time::Duration;

use egui::{
    Align, Color32, CornerRadius, CursorIcon, FontId, Layout, Rect, RichText, Sense, Stroke,
    StrokeKind, Ui, pos2, vec2,
};

use super::settings_page::{builtin_search, page_heading, setting_row};
use super::{
    ChromeContext, UiAction, builtin_card, builtin_page_rect, centre_builtin_column,
    internal_glyph, paint_builtin_page, stat_tiles,
};
use crate::glass;
use crate::icons::{self, Icon};
use crate::l10n::text as tr;
use crate::state::{BrowserState, Tab, TabKind, Workspace};
use crate::theme::{Palette, Tier};

/// The choices for putting background tabs to sleep, in minutes.
pub(crate) const SLEEP_AFTER: [u32; 6] = [0, 15, 30, 60, 240, 720];

pub(crate) fn sleep_after_label(minutes: u32) -> String {
    match minutes {
        0 => tr("tabs-sleep-never").to_owned(),
        minutes if minutes < 60 => crate::l10n::message(
            "tabs-sleep-after-minutes",
            [("count", i64::from(minutes).into())],
        ),
        minutes => crate::l10n::message(
            "tabs-sleep-after-hours",
            [("count", i64::from(minutes / 60).into())],
        ),
    }
}

/// The ComboBox choosing when background tabs go to sleep, shared by this
/// page and the sidebar settings.
pub(crate) fn sleep_after_choice(
    ui: &mut Ui,
    chrome: &mut ChromeContext,
    actions: &mut Vec<UiAction>,
) {
    use crate::overlay_glass::ComboBoxGlassExt as _;
    egui::ComboBox::from_id_salt("tabs_sleep_after")
        .selected_text(sleep_after_label(chrome.settings.suspend_tabs_after))
        .width(170.0)
        .show_glass(ui, |ui| {
            for minutes in SLEEP_AFTER {
                if ui
                    .selectable_value(
                        &mut chrome.settings.suspend_tabs_after,
                        minutes,
                        sleep_after_label(minutes),
                    )
                    .changed()
                {
                    actions.push(UiAction::SettingsChanged);
                }
            }
        });
}

/// One tab as the page shows it, with where it lives.
struct Entry<'a> {
    tab: &'a Tab,
    space: usize,
    space_name: &'a str,
    space_colour: Color32,
    folder: Option<&'a str>,
}

/// What a tab is doing, as a word and a colour.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum State {
    Front,
    Playing,
    Awake,
    Asleep,
    /// One of Heion's own pages, which has no engine view to sleep.
    Heion,
}

impl State {
    pub(super) fn label(self) -> &'static str {
        tr(match self {
            Self::Front => "tabs-state-front",
            Self::Playing => "tabs-state-playing",
            Self::Awake => "tabs-state-awake",
            Self::Asleep => "tabs-state-asleep",
            Self::Heion => "tabs-state-heion",
        })
    }

    fn colour(self, palette: &Palette) -> Color32 {
        match self {
            Self::Front | Self::Playing => palette.accent_ink(),
            Self::Awake => palette.success,
            Self::Asleep | Self::Heion => palette.text_muted,
        }
    }
}

/// Keep the original indices for Space colours, filters and move actions.
fn visible_spaces(browser: &BrowserState) -> impl Iterator<Item = (usize, &Workspace)> + Clone {
    let private = browser.workspaces[browser.active_workspace].private;
    browser
        .workspaces
        .iter()
        .enumerate()
        .filter(move |(_, space)| space.private == private)
}

pub(super) fn draw(
    root: &mut Ui,
    chrome: &mut ChromeContext,
    content_rect: Rect,
    actions: &mut Vec<UiAction>,
) {
    let palette = chrome.palette;
    paint_builtin_page(root, content_rect, &palette);
    let page = centre_builtin_column(builtin_page_rect(
        content_rect,
        chrome.window_controls_room(content_rect),
    ));
    let mut ui = root.new_child(
        egui::UiBuilder::new()
            // Each manager owns its editor undo history, scroll and popups.
            .id_salt(("tabs_page", chrome.browser.active_tab))
            .max_rect(page)
            .layout(Layout::top_down(Align::Min)),
    );
    ui.shrink_clip_rect(page);

    let awake_in_back = !chrome.browser.suspendable_tabs().is_empty();
    page_heading(
        &mut ui,
        &palette,
        tr("tabs-title"),
        Some(tr("tabs-description")),
        |ui| {
            let workspace = chrome.browser.active_workspace;
            if action_button(ui, &palette, Icon::Plus, tr("common-new-tab"), true).clicked() {
                actions.push(UiAction::NewTab { workspace });
            }
            ui.add_space(6.0);
            let sleep = ui.add_enabled_ui(awake_in_back, |ui| {
                action_button(ui, &palette, Icon::Moon, tr("tabs-suspend-idle"), false)
            });
            if sleep.inner.clicked() {
                actions.push(UiAction::SuspendIdleTabs);
            }
        },
    );

    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(&mut ui, |ui| {
            overview(ui, chrome);
            ui.add_space(6.0);
            sleep_settings(ui, chrome, actions);
            ui.add_space(18.0);
            filters(ui, chrome);
            ui.add_space(14.0);
            lists(ui, chrome, actions);
            ui.add_space(24.0);
        });
}

/// Open tabs, asleep, and the memory Heion is using.
fn overview(ui: &mut Ui, chrome: &ChromeContext) {
    let palette = chrome.palette;
    let tabs = visible_spaces(chrome.browser)
        .flat_map(|(_, space)| &space.tabs)
        .filter(|tab| tab.kind != TabKind::Tabs);
    let open = tabs.clone().count();
    let asleep = tabs.filter(|tab| tab.is_asleep()).count();
    // Read by the frame, at most once a second; come back for a newer one.
    let memory = chrome.memory_footprint;
    ui.ctx().request_repaint_after(Duration::from_secs(2));
    let mut tiles = vec![
        (Icon::Tabs, open.to_string(), tr("tabs-stat-open")),
        (Icon::Moon, asleep.to_string(), tr("tabs-stat-asleep")),
    ];
    if let Some(bytes) = memory {
        tiles.push((
            Icon::Memory,
            crate::downloads::format_bytes(bytes),
            tr("tabs-stat-memory"),
        ));
    }
    stat_tiles(ui, &palette, &tiles);
}

/// When background tabs go to sleep by themselves, and closing duplicates.
fn sleep_settings(ui: &mut Ui, chrome: &mut ChromeContext, actions: &mut Vec<UiAction>) {
    let palette = chrome.palette;
    let duplicates = chrome.browser.duplicate_tabs().len();
    let card = builtin_card(&palette);
    super::show_card(ui, &palette, card, |ui| {
        ui.set_width(ui.available_width());
        setting_row(
            ui,
            &palette,
            tr("tabs-sleep-title"),
            Some(tr("tabs-sleep-description")),
            |ui| sleep_after_choice(ui, chrome, actions),
        );
        let note = if duplicates == 0 {
            tr("tabs-duplicates-none").to_owned()
        } else {
            crate::l10n::message(
                "tabs-duplicates-found",
                [("count", (duplicates as i64).into())],
            )
        };
        setting_row(
            ui,
            &palette,
            tr("tabs-duplicates-title"),
            Some(&note),
            |ui| {
                let close = ui.add_enabled_ui(duplicates > 0, |ui| {
                    action_button(ui, &palette, Icon::Copy, tr("tabs-duplicates-close"), false)
                });
                if close.inner.clicked() {
                    actions.push(UiAction::CloseDuplicateTabs);
                }
            },
        );
    });
}

fn clear_stale_filter(browser: &mut BrowserState) {
    if browser
        .tabs_space
        .is_some_and(|chosen| !visible_spaces(browser).any(|(index, _)| index == chosen))
    {
        browser.tabs_space = None;
        browser.tabs_query.clear();
    }
}

/// The Space chips and the search field.
fn filters(ui: &mut Ui, chrome: &mut ChromeContext) {
    let palette = chrome.palette;
    clear_stale_filter(chrome.browser);
    if visible_spaces(chrome.browser).nth(1).is_some() {
        let first = chrome.settings.space_colour;
        let mut chosen = chrome.browser.tabs_space;
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
            if chip(ui, &palette, None, tr("tabs-all-spaces"), chosen.is_none()).clicked() {
                chosen = None;
            }
            for (index, space) in visible_spaces(chrome.browser) {
                let colour = chrome.browser.space_colour(index, first);
                let count = space
                    .tabs
                    .iter()
                    .filter(|tab| tab.kind != TabKind::Tabs)
                    .count();
                let label = format!("{}  {count}", space.name);
                if chip(ui, &palette, Some(colour), &label, chosen == Some(index)).clicked() {
                    chosen = Some(index);
                }
            }
        });
        chrome.browser.tabs_space = chosen;
        ui.add_space(10.0);
    }
    builtin_search(
        ui,
        &palette,
        "tabs_search",
        &mut chrome.browser.tabs_query,
        tr("tabs-search"),
    );
}

fn matching_tabs(browser: &BrowserState, first: usize) -> Vec<Entry<'_>> {
    let query = browser.tabs_query.trim().to_lowercase();
    visible_spaces(browser)
        .filter(|(index, _)| browser.tabs_space.is_none_or(|only| only == *index))
        .flat_map(|(index, space)| {
            let colour = browser.space_colour(index, first);
            space
                .tabs
                .iter()
                .filter(|tab| tab.kind != TabKind::Tabs)
                .map(move |tab| Entry {
                    tab,
                    space: index,
                    space_name: &space.name,
                    space_colour: colour,
                    folder: tab.folder.and_then(|id| {
                        space
                            .folders
                            .iter()
                            .find(|folder| folder.id == id)
                            .map(|folder| folder.name.as_str())
                    }),
                })
        })
        .filter(|entry| {
            query.is_empty()
                || entry.tab.title.to_lowercase().contains(&query)
                || entry.tab.url.to_lowercase().contains(&query)
                || entry.space_name.to_lowercase().contains(&query)
        })
        .collect()
}

/// Pinned tabs and those in folders as rows, then the open tabs as cards.
fn lists(ui: &mut Ui, chrome: &ChromeContext, actions: &mut Vec<UiAction>) {
    let palette = chrome.palette;
    let entries = matching_tabs(chrome.browser, chrome.settings.space_colour);
    if entries.is_empty() {
        ui.add_space(24.0);
        ui.vertical_centered(|ui| {
            ui.label(
                RichText::new(if chrome.browser.tabs_query.trim().is_empty() {
                    tr("chrome-nothing-here-yet")
                } else {
                    tr("tabs-no-match")
                })
                .size(13.0)
                .color(palette.text_muted),
            );
        });
        return;
    }

    let (kept, open): (Vec<&Entry>, Vec<&Entry>) = entries
        .iter()
        .partition(|entry| entry.tab.pinned || entry.folder.is_some());

    if !kept.is_empty() {
        group_heading(ui, &palette, tr("tabs-pinned-and-folders"), kept.len());
        let card = builtin_card(&palette);
        super::show_card(ui, &palette, card, |ui| {
            ui.set_width(ui.available_width());
            for (index, entry) in kept.iter().enumerate() {
                if index > 0 {
                    super::settings_page::row_divider(ui, &palette);
                }
                tab_row(ui, chrome, entry, actions);
            }
        });
        ui.add_space(18.0);
    }

    if !open.is_empty() {
        group_heading(ui, &palette, tr("sidebar-open-tabs"), open.len());
        let width = ui.available_width();
        let columns = if width >= 620.0 {
            3
        } else if width >= 380.0 {
            2
        } else {
            1
        };
        for row in open.chunks(columns) {
            ui.columns(columns, |cells| {
                for (cell, entry) in cells.iter_mut().zip(row) {
                    tab_card(cell, chrome, entry, actions);
                }
            });
            ui.add_space(4.0);
        }
    }
}

fn group_heading(ui: &mut Ui, palette: &Palette, title: &str, count: usize) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(title).size(16.5).strong().color(palette.text));
        ui.label(
            RichText::new(count.to_string())
                .size(12.5)
                .color(palette.text_muted),
        );
    });
    ui.add_space(8.0);
}

pub(super) fn state_of(chrome: &ChromeContext, tab: &Tab) -> State {
    if chrome.browser.active_tab == Some(tab.id) {
        State::Front
    } else if tab.kind != TabKind::Web {
        State::Heion
    } else if tab.webview.is_none() {
        State::Asleep
    } else if tab.playing {
        State::Playing
    } else {
        State::Awake
    }
}

/// "Seen 5 min ago", or that the tab has not been opened since launch.
fn seen(chrome: &ChromeContext, tab: &Tab, state: State) -> String {
    if state == State::Front {
        return tr("tabs-seen-now").to_owned();
    }
    let Some(at) = chrome.browser.last_seen.get(&tab.id) else {
        return tr("tabs-seen-never").to_owned();
    };
    let minutes = at.elapsed().as_secs() / 60;
    if minutes == 0 {
        tr("tabs-seen-now").to_owned()
    } else if minutes < 60 {
        crate::l10n::message("tabs-seen-minutes", [("count", (minutes as i64).into())])
    } else {
        crate::l10n::message(
            "tabs-seen-hours",
            [("count", ((minutes / 60) as i64).into())],
        )
    }
}

/// The host a tab is on, or its address for one of Heion's own pages.
fn place(tab: &Tab) -> String {
    url::Url::parse(&tab.url)
        .ok()
        .and_then(|url| url.host_str().map(str::to_owned))
        .map(|host| host.trim_start_matches("www.").to_owned())
        .unwrap_or_else(|| tab.url.clone())
}

fn meta(entry: &Entry) -> String {
    let mut meta = format!("{} · {}", place(entry.tab), entry.space_name);
    if let Some(folder) = entry.folder {
        meta.push_str(" · ");
        meta.push_str(folder);
    }
    meta
}

/// A tab's icon in a soft square: its favicon, Heion's glyph for its page,
/// or a globe.
fn tab_badge(ui: &mut Ui, chrome: &ChromeContext, tab: &Tab, size: f32, asleep: bool) {
    let palette = chrome.palette;
    let (rect, _) = ui.allocate_exact_size(vec2(size, size), Sense::hover());
    ui.painter().rect_filled(
        rect,
        (size * 0.28).min(f32::from(palette.radius(Tier::Control))),
        palette.field_fill(),
    );
    let inner = rect.shrink(size * 0.24);
    let opacity = if asleep { 0.55 } else { 1.0 };
    let favicon = chrome.tab_icon(ui.ctx(), tab);
    if let Some(icon) = favicon.as_ref() {
        icon.paint(ui.painter(), inner, ui.visuals().dark_mode, opacity);
    } else {
        icons::draw_icon(
            ui.painter(),
            inner,
            internal_glyph(tab.kind).unwrap_or(Icon::Globe),
            palette.text_muted.gamma_multiply(opacity),
        );
    }
}

/// A short coloured state with a dot, or a moon for a sleeping tab.
fn state_chip(ui: &mut Ui, palette: &Palette, state: State) {
    let colour = state.colour(palette);
    let galley = ui.painter().layout_no_wrap(
        state.label().to_owned(),
        FontId::proportional(11.5),
        palette.text,
    );
    let (rect, _) = ui.allocate_exact_size(vec2(galley.size().x + 26.0, 22.0), Sense::hover());
    ui.painter().rect_filled(
        rect,
        palette.rounding(Tier::Pill, rect),
        colour.gamma_multiply(0.14),
    );
    let mark = pos2(rect.left() + 11.0, rect.center().y);
    if state == State::Asleep {
        icons::draw_icon(
            ui.painter(),
            Rect::from_center_size(mark, vec2(11.0, 11.0)),
            Icon::Moon,
            colour,
        );
    } else {
        ui.painter().circle_filled(mark, 3.0, colour);
    }
    ui.painter().galley(
        pos2(rect.left() + 19.0, rect.center().y - galley.size().y * 0.5),
        galley,
        palette.text,
    );
}

/// The controls every tab has: sleep or wake, pin, send to another Space,
/// and go to it. Laid right to left.
fn tab_controls(
    ui: &mut Ui,
    chrome: &ChromeContext,
    entry: &Entry,
    state: State,
    actions: &mut Vec<UiAction>,
) {
    let palette = chrome.palette;
    let tab = entry.tab;
    if state != State::Front
        && action_button(ui, &palette, Icon::ExternalLink, tr("tabs-switch"), false).clicked()
    {
        actions.push(UiAction::SelectTab(tab.id));
    }
    let sleep = match state {
        State::Asleep => Some((Icon::Sun, tr("tabs-wake"), UiAction::WakeTab(tab.id))),
        State::Awake if !chrome.browser.protected_from_sleep(tab.id) => {
            Some((Icon::Moon, tr("tabs-suspend"), UiAction::SuspendTab(tab.id)))
        },
        _ => None,
    };
    if let Some((icon, label, action)) = sleep
        && icons::labelled_button(ui, icon, 15.0, &palette, true, label).clicked()
    {
        actions.push(action);
    }
    if tab.kind == TabKind::Web {
        let label = if tab.pinned {
            tr("tabs-unpin")
        } else {
            tr("tabs-pin")
        };
        if icons::labelled_button(ui, Icon::Pin, 15.0, &palette, true, label).clicked() {
            actions.push(UiAction::TogglePin(tab.id));
        }
    }
    let mut targets =
        crate::state::tab_move_targets(&chrome.browser.workspaces, entry.space).peekable();
    // Heion's own pages stay put: each Space keeps one of each.
    if state != State::Front && tab.kind == TabKind::Web && targets.peek().is_some() {
        let button = icons::labelled_button(ui, Icon::Stack, 15.0, &palette, true, tr("tabs-move"));
        let popup =
            egui::Popup::menu(&button).close_behavior(egui::PopupCloseBehavior::CloseOnClick);
        crate::overlay_glass::popup(popup, ui.ctx(), |ui| {
            ui.set_width(200.0);
            let first = chrome.settings.space_colour;
            for (index, space) in targets {
                if space_row(
                    ui,
                    &palette,
                    chrome.browser.space_colour(index, first),
                    &space.name,
                )
                .clicked()
                {
                    actions.push(UiAction::SendTabToSpace {
                        tab: tab.id,
                        workspace: index,
                    });
                }
            }
        });
    }
}

/// One Space in the Move to Space menu: its colour and its name.
fn space_row(ui: &mut Ui, palette: &Palette, colour: Color32, name: &str) -> egui::Response {
    let (row, response) = ui.allocate_exact_size(vec2(ui.available_width(), 28.0), Sense::click());
    if response.hovered() || response.has_focus() {
        ui.painter()
            .rect_filled(row, palette.corner(Tier::Row), palette.surface_hover);
    }
    if response.has_focus() {
        icons::paint_focus(ui, palette, row, Tier::Row);
    }
    ui.painter()
        .circle_filled(pos2(row.left() + 14.0, row.center().y), 5.0, colour);
    crate::overlay_glass::row_label(
        ui,
        row.with_min_x(row.left() + 30.0)
            .with_max_x(row.right() - 8.0),
        name,
        FontId::proportional(13.0),
        palette.text,
    );
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::MenuItem, true, name));
    response.on_hover_cursor(CursorIcon::PointingHand)
}

/// A pinned tab or one in a folder: one row of the card.
fn tab_row(ui: &mut Ui, chrome: &ChromeContext, entry: &Entry, actions: &mut Vec<UiAction>) {
    let palette = chrome.palette;
    let state = state_of(chrome, entry.tab);
    ui.add_space(4.0);
    ui.allocate_ui_with_layout(
        vec2(ui.available_width(), 40.0),
        Layout::left_to_right(Align::Center),
        |ui| {
            tab_badge(ui, chrome, entry.tab, 34.0, state == State::Asleep);
            ui.add_space(4.0);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                tab_controls(ui, chrome, entry, state, actions);
                ui.add_space(6.0);
                state_chip(ui, &palette, state);
                ui.add_space(8.0);
                ui.with_layout(Layout::top_down(Align::Min), |ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    ui.add(
                        egui::Label::new(
                            RichText::new(&entry.tab.title)
                                .size(13.5)
                                .color(palette.text),
                        )
                        .truncate(),
                    );
                    ui.add(
                        egui::Label::new(
                            RichText::new(format!(
                                "{} · {}",
                                meta(entry),
                                seen(chrome, entry.tab, state)
                            ))
                            .size(11.5)
                            .color(palette.text_muted),
                        )
                        .truncate(),
                    );
                });
            });
        },
    );
    ui.add_space(4.0);
}

/// An open tab: a card with its Space's colour along the top.
fn tab_card(ui: &mut Ui, chrome: &ChromeContext, entry: &Entry, actions: &mut Vec<UiAction>) {
    let palette = chrome.palette;
    let tab = entry.tab;
    let state = state_of(chrome, tab);
    let card = builtin_card(&palette);
    let selected = state == State::Front;
    let frame = egui::Frame::new()
        .fill(card.fill)
        .stroke(if selected {
            Stroke::new(1.5, palette.accent.gamma_multiply(0.7))
        } else {
            card.stroke
        })
        .corner_radius(palette.corner(Tier::Card))
        .inner_margin(egui::Margin::same(12));
    let shown = super::show_card(ui, &palette, frame, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            tab_badge(ui, chrome, tab, 32.0, state == State::Asleep);
            ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
                let close = icons::labelled_button(
                    ui,
                    Icon::Close,
                    13.0,
                    &palette,
                    true,
                    &crate::l10n::message(
                        "chrome-close-tab",
                        [("title", tab.title.clone().into())],
                    ),
                );
                if close.clicked() {
                    actions.push(UiAction::CloseTab(tab.id));
                }
                ui.with_layout(Layout::top_down(Align::Min), |ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    ui.add(
                        egui::Label::new(RichText::new(&tab.title).size(13.5).color(palette.text))
                            .truncate(),
                    );
                    ui.add(
                        egui::Label::new(
                            RichText::new(meta(entry))
                                .size(11.5)
                                .color(palette.text_muted),
                        )
                        .truncate(),
                    );
                });
            });
        });
        ui.add_space(10.0);
        ui.horizontal(|ui| {
            state_chip(ui, &palette, state);
            ui.add(
                egui::Label::new(
                    RichText::new(seen(chrome, tab, state))
                        .size(11.5)
                        .color(palette.text_muted),
                )
                .truncate(),
            );
        });
        ui.add_space(8.0);
        ui.allocate_ui_with_layout(
            vec2(ui.available_width(), 30.0),
            Layout::right_to_left(Align::Center),
            |ui| tab_controls(ui, chrome, entry, state, actions),
        );
    });
    // The Space's colour, a short bar at the card's top-left.
    let rect = shown.response.rect;
    ui.painter().rect_filled(
        Rect::from_min_size(rect.min + vec2(14.0, 0.0), vec2(26.0, 3.0)),
        CornerRadius {
            nw: 0,
            ne: 0,
            sw: 2,
            se: 2,
        },
        entry.space_colour,
    );
}

/// The ring round a chip or button that has the keyboard. Text ink, as it has
/// to show on the accent too.
fn paint_focus(ui: &Ui, palette: &Palette, rect: Rect, radius: f32) {
    ui.painter().rect_stroke(
        rect,
        radius,
        Stroke::new(1.5, palette.text.gamma_multiply(0.7)),
        StrokeKind::Inside,
    );
}

/// A Space chip: its colour, its name and count; filled when chosen.
fn chip(
    ui: &mut Ui,
    palette: &Palette,
    colour: Option<Color32>,
    label: &str,
    selected: bool,
) -> egui::Response {
    let galley =
        ui.painter()
            .layout_no_wrap(label.to_owned(), FontId::proportional(12.5), palette.text);
    let lead = if colour.is_some() { 26.0 } else { 14.0 };
    let (rect, response) =
        ui.allocate_exact_size(vec2(galley.size().x + lead + 14.0, 30.0), Sense::click());
    let hover = ui
        .ctx()
        .animate_bool_with_time(response.id, response.hovered(), 0.12);
    let on = glass::ease_out(ui.ctx().animate_bool_with_time(
        response.id.with("on"),
        selected,
        palette.material.animation.min(0.16),
    ));
    let radius = palette.rounding(Tier::Pill, rect);
    crate::widgets::paint_control(ui, rect, radius, palette, hover, 0.0);
    ui.painter().rect(
        rect,
        radius,
        palette.accent.gamma_multiply(0.18 * on),
        Stroke::new(1.0, palette.accent.gamma_multiply(0.6 * on)),
        StrokeKind::Inside,
    );
    if response.has_focus() {
        paint_focus(ui, palette, rect, radius);
    }
    if let Some(colour) = colour {
        ui.painter()
            .circle_filled(pos2(rect.left() + 14.0, rect.center().y), 4.5, colour);
    }
    ui.painter().galley(
        pos2(rect.left() + lead, rect.center().y - galley.size().y * 0.5),
        galley,
        palette.text,
    );
    response
        .widget_info(|| egui::WidgetInfo::selected(egui::Role::RadioButton, true, selected, label));
    response.on_hover_cursor(CursorIcon::PointingHand)
}

/// A button with an icon and a word. The primary one is filled with the
/// accent; the others take the field's fill, as every button does.
fn action_button(
    ui: &mut Ui,
    palette: &Palette,
    icon: Icon,
    label: &str,
    primary: bool,
) -> egui::Response {
    let galley =
        ui.painter()
            .layout_no_wrap(label.to_owned(), FontId::proportional(12.5), palette.text);
    let (rect, response) =
        ui.allocate_exact_size(vec2(galley.size().x + 44.0, 30.0), Sense::click());
    let enabled = ui.is_enabled();
    let hover = ui
        .ctx()
        .animate_bool_with_time(response.id, response.hovered() && enabled, 0.12);
    let accent = f32::from(primary);
    let ink = crate::widgets::control_ink(palette, accent);
    let fade = if enabled { 1.0 } else { 0.45 };
    let radius = crate::widgets::control_radius(rect);
    crate::widgets::paint_control(ui, rect, radius, palette, hover, accent);
    if response.has_focus() {
        paint_focus(ui, palette, rect, radius);
    }
    icons::draw_icon(
        ui.painter(),
        Rect::from_center_size(pos2(rect.left() + 17.0, rect.center().y), vec2(14.0, 14.0)),
        icon,
        ink.gamma_multiply(fade),
    );
    ui.painter().galley_with_override_text_color(
        pos2(rect.left() + 30.0, rect.center().y - galley.size().y * 0.5),
        galley,
        ink.gamma_multiply(fade),
    );
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, label));
    if enabled {
        response.on_hover_cursor(CursorIcon::PointingHand)
    } else {
        response
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tab_manager_only_searches_spaces_of_its_own_privacy_mode() {
        let mut browser = BrowserState::new("https://regular.test/");
        let private = browser.add_private_workspace("Private");
        let secret = browser.add_tab(private, "https://secret.test/");
        let work = browser.add_workspace("Work");
        let business = browser.add_tab(work, "https://work.test/");
        let manager = browser.find_or_create_tab_manager();
        assert!(browser.select_tab(manager));
        assert!(
            visible_spaces(&browser)
                .map(|(index, _)| index)
                .eq([0, work])
        );
        assert_eq!(matching_tabs(&browser, 0).len(), 2);
        browser.tabs_space = Some(work);
        browser.tabs_query = "work".into();
        clear_stale_filter(&mut browser);
        assert_eq!(matching_tabs(&browser, 0)[0].tab.id, business);
        browser.tabs_space = None;
        browser.tabs_query = "secret".into();
        assert!(matching_tabs(&browser, 0).is_empty());

        assert!(browser.select_tab(secret));
        let manager = browser.find_or_create_tab_manager();
        assert!(browser.select_tab(manager));
        assert!(browser.tabs_query.is_empty());
        assert!(
            visible_spaces(&browser)
                .map(|(index, _)| index)
                .eq([private])
        );
        assert!(
            matching_tabs(&browser, 0)
                .iter()
                .map(|entry| entry.tab.id)
                .eq([secret])
        );
        browser.tabs_query = "regular".into();
        assert!(matching_tabs(&browser, 0).is_empty());
    }

    #[test]
    fn stale_space_filters_cannot_reveal_or_hide_tabs() {
        let mut browser = BrowserState::new("https://regular.test/");
        let private = browser.add_private_workspace("Private");
        browser.add_tab(private, "https://secret.test/");
        for stale in [private, usize::MAX] {
            browser.tabs_space = Some(stale);
            browser.tabs_query = "secret".into();
            assert!(matching_tabs(&browser, 0).is_empty());
            clear_stale_filter(&mut browser);
            assert_eq!(browser.tabs_space, None);
            assert!(browser.tabs_query.is_empty());
            assert_eq!(matching_tabs(&browser, 0).len(), 1);
        }
    }
}
