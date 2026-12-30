//! heion://tabs — tabs in Spaces of the same privacy mode: which are awake
//! and which asleep, what Heion is using, and the means to put tabs to
//! sleep, wake them, pin them, send them to another Space or close them.
//!
//! Reached from the overview control, which
//! cannot be closed or moved, and by typing its address.

use std::time::Duration;

use egui::{
    Align, Color32, CursorIcon, FontId, Layout, Rect, RichText, Sense, Stroke, StrokeKind, Ui,
    pos2, vec2,
};

use super::settings_page::{builtin_search, page_heading, page_heading_icon, setting_row};
use super::tab_volume::Source;
use super::{
    ChromeContext, UiAction, activity_filter, activity_heading, builtin_card, builtin_page_rect,
    centre_builtin_column, internal_glyph, paint_builtin_page,
};
use crate::glass;
use crate::icons::{self, Icon};
use crate::l10n::text as tr;
use crate::state::{BrowserState, Tab, TabId, TabKind, Workspace};
use crate::theme::{Palette, Tier};
use crate::widgets::action_button;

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
    sleep_choice(ui, &mut chrome.settings.suspend_tabs_after, actions);
}

fn sleep_choice(ui: &mut Ui, after: &mut u32, actions: &mut Vec<UiAction>) {
    use crate::overlay_glass::ComboBoxGlassExt as _;
    egui::ComboBox::from_id_salt("tabs_sleep_after")
        .selected_text(sleep_after_label(*after))
        .width(170.0_f32.min(ui.available_width()))
        .show_glass(ui, |ui| {
            for minutes in SLEEP_AFTER {
                if ui
                    .selectable_value(after, minutes, sleep_after_label(minutes))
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
pub(super) fn visible_spaces(
    browser: &BrowserState,
) -> impl Iterator<Item = (usize, &Workspace)> + Clone {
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
    ui.shrink_clip_rect(super::builtin_clip(page));

    let new_tab = |ui: &mut Ui| {
        let new = if page.width() < 430.0 {
            icons::labelled_button(ui, Icon::Plus, 17.0, &palette, true, tr("common-new-tab"))
        } else {
            action_button(ui, &palette, Icon::Plus, tr("common-new-tab"), true)
        };
        if new.clicked() {
            actions.push(UiAction::NewTab {
                workspace: chrome.browser.active_workspace,
            });
        }
    };
    if page.width() >= 530.0 {
        page_heading_icon(
            &mut ui,
            &palette,
            Icon::Tabs,
            tr("tabs-title"),
            Some(tr("tabs-description")),
            new_tab,
        );
    } else {
        page_heading(&mut ui, &palette, tr("tabs-title"), None, new_tab);
    }

    super::builtin_scroll(&mut ui, egui::ScrollArea::vertical(), |ui| {
        filters(ui, chrome);
        let mut entries = matching_tabs(chrome.browser, chrome.settings.space_colour);
        let mut memory = egui::collapsing_header::CollapsingState::load_with_default_open(
            ui.ctx(),
            ui.scope_id().with("memory"),
            false,
        );
        let states = entries.iter().map(|entry| state_of(chrome, entry.tab));
        let activity = overview(ui, &palette, states, chrome.memory_footprint, &mut memory);
        entries.retain(|entry| activity.includes(state_of(chrome, entry.tab)));
        memory.show_body_unindented(ui, |ui| {
            if chrome.memory_footprint.is_some() {
                ui.label(
                    RichText::new(tr("tabs-memory-scope"))
                        .size(12.5)
                        .color(palette.text_muted),
                );
            }
            sleep_settings(
                ui,
                &palette,
                bulk_targets(chrome.browser, &entries),
                &mut chrome.settings.suspend_tabs_after,
                actions,
            );
        });
        ui.add_space(10.0);
        if entries.is_empty() {
            empty_results(ui, &palette, chrome.browser, activity);
        } else {
            lists(ui, chrome, &entries, actions);
        }
        ui.add_space(24.0);
    });
}

/// Counts and results use exactly the same predicates, within the current
/// search and Space. Filtering never wakes a tab or touches the engine.
#[derive(Clone, Copy, PartialEq, Default)]
enum Activity {
    #[default]
    All,
    Awake,
    Playing,
    Asleep,
}

impl Activity {
    fn includes(self, state: State) -> bool {
        match self {
            Self::All => true,
            Self::Awake => state == State::Awake,
            Self::Playing => state == State::Playing,
            Self::Asleep => state == State::Asleep,
        }
    }

    fn label(self) -> &'static str {
        tr(match self {
            Self::All => "tabs-stat-open",
            Self::Awake => "tabs-stat-awake",
            Self::Playing => "tabs-state-playing",
            Self::Asleep => "tabs-stat-asleep",
        })
    }

    /// Read each tab once, using the same state predicates as the list.
    fn counts(states: impl Iterator<Item = State>) -> [(Self, usize); 4] {
        let mut totals =
            [Self::All, Self::Awake, Self::Playing, Self::Asleep].map(|filter| (filter, 0));
        for state in states {
            for (filter, count) in &mut totals {
                *count += usize::from(filter.includes(state));
            }
        }
        totals
    }
}

fn overview(
    ui: &mut Ui,
    palette: &Palette,
    states: impl Iterator<Item = State>,
    footprint: Option<u64>,
    memory: &mut egui::collapsing_header::CollapsingState,
) -> Activity {
    let id = ui.scope_id().with("activity");
    let mut selected = ui
        .ctx()
        .data(|d| d.get_temp::<Activity>(id))
        .unwrap_or_default();
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
        for (filter, count) in Activity::counts(states) {
            let chip = activity_filter(ui, palette, filter.label(), count, filter == selected);
            if chip.gained_focus() {
                chip.scroll_to_me(None);
            }
            if chip.clicked() {
                selected = filter;
                ui.ctx().data_mut(|d| d.insert_temp(id, selected));
                ui.ctx().request_repaint();
            }
        }
        let mut label = tr("tabs-stat-memory").to_owned();
        if let Some(bytes) = footprint {
            label.push_str(" · ");
            label.push_str(&crate::downloads::format_bytes(bytes));
        }
        let font = FontId::proportional(12.5);
        let text = ui
            .painter()
            .layout_no_wrap(label.clone(), font.clone(), palette.text);
        let width = (text.size().x + 56.0).min(ui.max_rect().width());
        let gap = (ui.available_size_before_wrap().x - width).floor() - 1.0;
        if gap > 0.0 {
            ui.add_space(gap);
        }
        let (rect, button) = ui.allocate_exact_size(vec2(width, 32.0), Sense::click());
        if button.gained_focus() {
            button.scroll_to_me(None);
        }
        if button.clicked() {
            memory.toggle(ui);
        }
        let hint = format!(
            "{} · {}",
            tr("tabs-sleep-title"),
            tr("tabs-duplicates-title")
        );
        button.widget_info(|| {
            egui::WidgetInfo::labeled(
                egui::Role::DisclosureTriangle,
                true,
                format!("{label} · {hint}"),
            )
        });
        ui.ctx().accesskit_node_builder(button.id, |node| {
            node.set_expanded(memory.is_open());
            if footprint.is_some() {
                node.set_description(tr("tabs-memory-scope"));
            }
        });
        let ink = if button.hovered() || memory.is_open() {
            palette.text
        } else {
            palette.text_muted
        };
        if button.hovered() {
            ui.painter()
                .rect_filled(rect, palette.corner(Tier::Row), palette.surface_hover);
        }
        if button.has_focus() {
            icons::paint_focus(ui, palette, rect, Tier::Row);
        }
        let center = rect.center().y;
        icons::draw_icon(
            ui.painter(),
            Rect::from_center_size(pos2(rect.left() + 14.0, center), vec2(16.0, 16.0)),
            Icon::Memory,
            ink,
        );
        crate::overlay_glass::row_label(ui, rect.shrink2(vec2(28.0, 0.0)), &label, font, ink);
        icons::draw_icon_turned(
            ui.painter(),
            pos2(rect.right() - 13.0, center),
            12.0,
            Icon::CaretDown,
            ink,
            1.0,
            memory.openness(ui.ctx()) * std::f32::consts::PI,
        );
        crate::overlay_glass::tooltip(
            button.on_hover_cursor(CursorIcon::PointingHand),
            palette,
            if footprint.is_some() {
                format!("{}\n{hint}", tr("tabs-memory-scope"))
            } else {
                hint
            },
        );
    });
    // The frame samples memory at most once a second.
    ui.ctx().request_repaint_after(Duration::from_secs(2));
    selected
}

fn memory_row(
    ui: &mut Ui,
    palette: &Palette,
    title: &str,
    description: &str,
    control: impl FnOnce(&mut Ui),
) {
    if ui.available_width() >= 440.0 {
        setting_row(ui, palette, title, Some(description), control);
    } else {
        super::settings_page::row_divider(ui, palette);
        ui.label(RichText::new(title).size(13.5).color(palette.text));
        ui.label(
            RichText::new(description)
                .size(12.0)
                .color(palette.text_muted),
        );
        control(ui);
        ui.add_space(6.0);
    }
}

struct BulkTargets {
    copies: Vec<TabId>,
    idle: Vec<TabId>,
}

/// Count and act on the same results, including the Space, activity and
/// text filters. The automatic sleep interval is a profile preference.
fn bulk_targets(browser: &BrowserState, entries: &[Entry<'_>]) -> BulkTargets {
    let visible: std::collections::HashSet<_> = entries.iter().map(|entry| entry.tab.id).collect();
    let mut idle = browser.suspendable_tabs();
    idle.retain(|id| visible.contains(id));
    BulkTargets {
        copies: browser.duplicate_tabs_matching(|id| visible.contains(&id)),
        idle,
    }
}

fn sleep_settings(
    ui: &mut Ui,
    palette: &Palette,
    targets: BulkTargets,
    after: &mut u32,
    actions: &mut Vec<UiAction>,
) {
    let duplicates = targets.copies.len();
    let note = if duplicates == 0 {
        tr("tabs-duplicates-none").to_owned()
    } else {
        crate::l10n::message(
            "tabs-duplicates-found",
            [("count", (duplicates as i64).into())],
        )
    };
    let card = builtin_card(palette).inner_margin(egui::Margin::same(13));
    super::show_card(ui, palette, card, |ui| {
        ui.set_width(ui.available_width());
        memory_row(
            ui,
            palette,
            tr("tabs-sleep-title"),
            tr("tabs-sleep-description"),
            |ui| {
                sleep_choice(ui, after, actions);
            },
        );
        memory_row(
            ui,
            palette,
            tr("tabs-sleep-ready"),
            tr("tabs-sleep-results"),
            |ui| {
                let count = targets.idle.len();
                let label = format!("{} · {count}", tr("tabs-suspend-idle"));
                let sleep = ui.add_enabled_ui(count > 0, |ui| {
                    action_button(ui, palette, Icon::Moon, &label, false)
                });
                if sleep.inner.clicked() {
                    actions.extend(targets.idle.iter().copied().map(UiAction::SuspendTab));
                }
            },
        );
        memory_row(ui, palette, tr("tabs-duplicates-title"), &note, |ui| {
            let close = ui.add_enabled_ui(duplicates > 0, |ui| {
                action_button(ui, palette, Icon::Copy, tr("tabs-duplicates-close"), false)
            });
            if close.inner.clicked() {
                actions.extend(targets.copies.iter().copied().map(UiAction::CloseTab));
            }
        });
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
    builtin_search(
        ui,
        &palette,
        "tabs_search",
        &mut chrome.browser.tabs_query,
        tr("tabs-search"),
    );
    ui.add_space(8.0);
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
                || entry
                    .folder
                    .is_some_and(|name| name.to_lowercase().contains(&query))
        })
        .collect()
}

fn empty_results(ui: &mut Ui, palette: &Palette, browser: &mut BrowserState, activity: Activity) {
    let filtered = !browser.tabs_query.trim().is_empty()
        || browser.tabs_space.is_some()
        || activity != Activity::All;
    let message = if filtered {
        tr("tabs-no-match")
    } else {
        tr("chrome-nothing-here-yet")
    };
    let clear = ui.vertical_centered(|ui| {
        super::history_page::activity_empty(ui, palette, Icon::Tabs, message);
        filtered
            && action_button(ui, palette, Icon::Reset, tr("tabs-clear-filters"), false).clicked()
    });
    if clear.inner {
        browser.tabs_space = None;
        browser.tabs_query.clear();
        let id = ui.scope_id().with("activity");
        ui.ctx().data_mut(|d| d.remove::<Activity>(id));
        ui.ctx().request_repaint();
    }
}

/// Keep the same reading order and hit targets in both groups. Only paint
/// visible thumbnails and never request an engine capture from this page.
fn lists(ui: &mut Ui, chrome: &ChromeContext, entries: &[Entry<'_>], actions: &mut Vec<UiAction>) {
    let palette = chrome.palette;
    // Both groups share the filtered entries instead of allocating two more
    // lists for every frame.
    let kept = |entry: &Entry<'_>| entry.tab.pinned || entry.folder.is_some();
    let kept_count = entries.iter().filter(|entry| kept(entry)).count();
    for (label, count, is_kept) in [
        (tr("tabs-pinned-and-folders"), kept_count, true),
        (tr("sidebar-open-tabs"), entries.len() - kept_count, false),
    ] {
        if count == 0 {
            continue;
        }
        activity_heading(ui, &palette, label, count);
        let card = builtin_card(&palette).inner_margin(egui::Margin::symmetric(8, 5));
        super::show_card(ui, &palette, card, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 0.0;
            for (index, entry) in entries
                .iter()
                .filter(|entry| kept(entry) == is_kept)
                .enumerate()
            {
                if index > 0 {
                    super::settings_page::row_divider(ui, &palette);
                }
                tab_row(ui, chrome, entry, actions);
            }
        });
        ui.add_space(12.0);
    }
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
fn seen(tab: &Tab, state: State) -> String {
    if state == State::Front {
        return tr("tabs-seen-now").to_owned();
    }
    let Some(at) = tab.last_seen else {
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

/// Use only the pictures already held for sidebar previews. Check policy
/// again here in case a tab was just pinned or previews were switched off.
fn tab_badge(ui: &Ui, chrome: &ChromeContext, entry: &Entry, rect: Rect) {
    let palette = chrome.palette;
    let tab = entry.tab;
    let radius = palette.corner(Tier::Row);
    if let Some(&texture) = chrome.tab_previews.get(&tab.id)
        && crate::tab_previews::allowed(chrome.browser, chrome.settings.tab_previews, tab.id)
    {
        ui.painter().add(
            egui::epaint::RectShape::filled(rect, radius, Color32::WHITE)
                .with_texture(texture, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0))),
        );
    } else {
        ui.painter()
            .rect_filled(rect, radius, entry.space_colour.gamma_multiply(0.10));
        let icon = Rect::from_center_size(rect.center(), vec2(19.0, 19.0));
        if let Some(favicon) = chrome.tab_icon(ui.ctx(), tab) {
            favicon.paint(
                ui.painter(),
                icon,
                palette.dark,
                if tab.is_asleep() { 0.7 } else { 1.0 },
            );
        } else {
            icons::draw_icon(
                ui.painter(),
                icon,
                internal_glyph(tab.kind).unwrap_or(Icon::Globe),
                crate::theme::mix(entry.space_colour, palette.text, 0.48),
            );
        }
    }
    ui.painter().rect_stroke(
        rect,
        radius,
        Stroke::new(1.0, palette.hairline()),
        StrokeKind::Inside,
    );
}

fn draw_state(ui: &Ui, palette: &Palette, rect: Rect, state: State, opacity: f32) {
    let icon = match state {
        State::Playing => Icon::Music,
        State::Asleep => Icon::Moon,
        State::Awake => Icon::Sun,
        State::Front | State::Heion => Icon::Browser,
    };
    let ink = state.colour(palette).gamma_multiply(opacity);
    icons::draw_icon(
        ui.painter(),
        Rect::from_center_size(pos2(rect.left() + 8.0, rect.center().y), vec2(14.0, 14.0)),
        icon,
        ink,
    );
    if rect.width() > 45.0 {
        crate::overlay_glass::row_label(
            ui,
            rect.with_min_x(rect.left() + 20.0),
            state.label(),
            FontId::proportional(11.5),
            ink,
        );
    }
}

fn speaker_id(tab: TabId) -> egui::Id {
    egui::Id::unique(("tab_page_speaker", tab))
}

/// Fixed slots keep Close, Move and Pin in the same columns across rows.
/// Every hit target has an identity tied to the tab, independent of order.
fn tab_controls(
    ui: &Ui,
    chrome: &ChromeContext,
    entry: &Entry,
    state: State,
    tools: Rect,
    actions: &mut Vec<UiAction>,
) {
    let tab = entry.tab;
    let palette = chrome.palette;
    let slot = |index: usize| {
        let w = tools.width() / 4.0;
        Rect::from_min_size(
            tools.min + vec2(index as f32 * w, 0.0),
            vec2(w, tools.height()),
        )
    };
    let action = |index: usize, icon, label: &str| {
        let rect = slot(index);
        let button = ui.interact(
            rect,
            ui.scope_id().with(("tab-tool", tab.id, index)),
            Sense::click(),
        );
        button.widget_info(|| {
            egui::WidgetInfo::labeled(
                egui::Role::Button,
                true,
                format!("{} · {}", label, super::display_name(&tab.title, &tab.url)),
            )
        });
        if button.gained_focus() {
            button.scroll_to_me(None);
        }
        if index == 1 && tab.pinned {
            ui.painter().rect_filled(
                rect,
                palette.corner(Tier::Row),
                palette.accent.gamma_multiply(0.18),
            );
        }
        icons::paint_icon_button(ui, &button, icon, 15.0, &palette);
        crate::overlay_glass::tooltip(button, &palette, label)
    };
    let primary = match state {
        State::Asleep => Some((Icon::Sun, tr("tabs-wake"), UiAction::WakeTab(tab.id))),
        State::Awake if tab.capture.is_none() && !chrome.browser.protected_from_sleep(tab.id) => {
            Some((Icon::Moon, tr("tabs-suspend"), UiAction::SuspendTab(tab.id)))
        },
        _ => None,
    };
    if let Some(devices) = tab.capture {
        let rect = Rect::from_center_size(slot(0).center(), vec2(24., 24.));
        let button = super::capture::stop_button(ui, &palette, rect, tab.id, devices, actions);
        super::capture::paint(ui, &palette, &button, devices, true);
    } else if state == State::Playing {
        let source = Source {
            id: speaker_id(tab.id),
            tab: tab.id,
            title: &tab.title,
            sound: tab.sound,
            shown: tab.audible || tab.sound.muted,
            dragging: false,
        };
        let place = Rect::from_center_size(slot(0).center(), vec2(22.0, 22.0));
        let badge = (Color32::TRANSPARENT, palette.text_muted);
        if let Some(speaker) = super::tab_volume::over(ui, source, place, badge, &palette, actions)
        {
            if speaker.button.gained_focus() {
                speaker.button.scroll_to_me(None);
            }
            if speaker.is_folded() {
                speaker.paint(ui, &palette, palette.text_muted);
            }
        }
    }
    if let Some((icon, label, event)) = primary
        && action(0, icon, label).clicked()
    {
        actions.push(event);
    }
    if tab.kind == TabKind::Web {
        let label = if tab.pinned {
            tr("tabs-unpin")
        } else {
            tr("tabs-pin")
        };
        if action(1, Icon::Pin, label).clicked() {
            actions.push(UiAction::TogglePin(tab.id));
        }
        let mut targets =
            crate::state::tab_move_targets(&chrome.browser.workspaces, entry.space).peekable();
        if state != State::Front && targets.peek().is_some() {
            let button = action(2, Icon::Stack, tr("tabs-move"));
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
    if !tab.pinned && action(3, Icon::Close, tr("common-close")).clicked() {
        actions.push(UiAction::CloseTab(tab.id));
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
    super::afterglow::marker(ui, pos2(row.left() + 14.0, row.center().y), colour, palette);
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

/// On compact pages move tools below the title, never on top of it.
fn row_parts(row: Rect, stacked: bool) -> (Rect, Rect, Rect) {
    let y = if stacked {
        row.bottom() - 18.0
    } else {
        row.center().y
    };
    let width = (row.width() - 32.0).clamp(0.0, 124.0);
    let tools = Rect::from_center_size(pos2(row.right() - width / 2.0, y), vec2(width, 28.0));
    let state_left = if stacked {
        row.left() + 6.0
    } else {
        tools.left() - 108.0
    };
    let state = Rect::from_min_max(
        pos2(state_left, tools.top()),
        pos2(tools.left() - 4.0, tools.bottom()),
    );
    let lead = if stacked {
        row.with_max_y(tools.top() - 1.0)
    } else {
        row.with_max_x(state.left() - 6.0)
    };
    (lead, state, tools)
}

fn tab_row(ui: &mut Ui, chrome: &ChromeContext, entry: &Entry, actions: &mut Vec<UiAction>) {
    let palette = chrome.palette;
    let tab = entry.tab;
    let stacked = ui.available_width() < 470.0;
    let height = if stacked { 89.0 } else { 62.0 };
    let (_, row) = ui.allocate_space(vec2(ui.available_width(), height));
    let (lead, status, tools) = row_parts(row.shrink2(vec2(0.0, 3.0)), stacked);
    let button = ui
        .interact(lead, ui.scope_id().with(("go", tab.id)), Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand);
    if button.gained_focus() {
        button.scroll_to_me(None);
    }
    if button.clicked() {
        actions.push(UiAction::SelectTab(tab.id));
    }
    let state = state_of(chrome, tab);
    let title = super::display_name(&tab.title, &tab.url);
    button.widget_info(|| {
        egui::WidgetInfo::labeled(
            egui::Role::Button,
            true,
            format!(
                "{} · {} · {} · {}",
                tr("tabs-switch"),
                title,
                entry.space_name,
                state.label()
            ),
        )
    });
    if !ui.is_rect_visible(row) {
        return;
    }
    let hover = glass::ease_out(ui.ctx().animate_bool_with_time(
        button.id.with("hover"),
        button.hovered() || button.has_focus(),
        palette.material.animation.min(0.16),
    ));
    super::afterglow::selection(ui, lead, &palette, hover);
    if button.has_focus() {
        icons::paint_focus(ui, &palette, lead, Tier::Row);
    }

    let middle = lead.center().y;
    let picture = Rect::from_center_size(
        pos2(lead.left() + 39.0, middle),
        vec2(56.0, 56.0 * super::TAB_PICTURE_ASPECT) * (1.0 + hover * 0.045),
    );
    tab_badge(ui, chrome, entry, picture);
    let lines = lead
        .with_min_x(lead.left() + 78.0)
        .with_max_x(lead.right() - 13.0);
    crate::overlay_glass::row_label(
        ui,
        lines.translate(vec2(0.0, -8.5)),
        title,
        FontId::proportional(13.5),
        palette.text,
    );
    let location = format!("{} · {}", meta(entry), seen(tab, state));
    crate::overlay_glass::row_label(
        ui,
        lines.translate(vec2(0.0, 9.0)),
        &location,
        FontId::proportional(11.5),
        palette.text_muted,
    );
    if button.hovered() {
        crate::overlay_glass::tooltip(
            button,
            &palette,
            format!("{} · {title}\n{location}", tr("tabs-switch")),
        );
    }
    // An open volume slider takes the place of the state.
    let opacity = 1.0 - super::tab_volume::openness(ui.ctx(), speaker_id(tab.id), &palette);
    draw_state(ui, &palette, status, state, opacity);
    tab_controls(ui, chrome, entry, state, tools, actions);
}

/// A Space chip: its colour, its name and count. Limit very long names to
/// one line and keep the original label for keyboard and pointer access.
fn chip(
    ui: &mut Ui,
    palette: &Palette,
    colour: Option<Color32>,
    label: &str,
    selected: bool,
) -> egui::Response {
    let font = FontId::proportional(12.5);
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_owned(), font.clone(), palette.text);
    let lead = if colour.is_some() { 32.0 } else { 14.0 };
    let natural = galley.size().x + lead + 14.0;
    let (rect, response) = ui.allocate_exact_size(
        vec2(natural.min(ui.max_rect().width()), 30.0),
        Sense::click(),
    );
    let duration = palette.material.animation.min(0.16);
    let hover = glass::ease_out(ui.ctx().animate_bool_with_time(
        response.id.with("hover"),
        response.hovered(),
        duration,
    ));
    let on = glass::ease_out(ui.ctx().animate_bool_with_time(
        response.id.with("on"),
        selected,
        duration,
    ));
    if hover > 0.0 {
        ui.painter().rect_filled(
            rect,
            palette.corner(Tier::Row),
            palette.surface_hover.gamma_multiply(hover),
        );
    }
    super::afterglow::selection(ui, rect, palette, on);
    if response.has_focus() {
        icons::paint_focus(ui, palette, rect, Tier::Row);
    }
    if let Some(colour) = colour {
        super::afterglow::marker(
            ui,
            pos2(rect.left() + 17.0, rect.center().y),
            colour,
            palette,
        );
    }
    crate::overlay_glass::row_label(
        ui,
        rect.with_min_x(rect.left() + lead)
            .with_max_x(rect.right() - 10.0),
        label,
        font,
        crate::theme::mix(palette.text_muted, palette.text, on.max(hover)),
    );
    response
        .widget_info(|| egui::WidgetInfo::selected(egui::Role::RadioButton, true, selected, label));
    if response.gained_focus() {
        response.scroll_to_me(None);
    }
    let response = response.on_hover_cursor(CursorIcon::PointingHand);
    if natural > rect.width() {
        crate::overlay_glass::tooltip(response, palette, label)
    } else {
        response
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bulk_close_keeps_hidden_spaces_and_the_first_visible_copy() {
        let mut browser = BrowserState::new("https://home.test/");
        let work = browser.add_workspace("Work");
        browser.add_tab(work, "https://work.test/");
        let second = browser.add_tab(work, "https://work.test/");
        let third = browser.add_tab(work, "https://work.test/");
        browser.tab_mut(second).unwrap().title = "Draft".into();
        browser.tab_mut(third).unwrap().title = "Draft 2".into();
        let copies =
            |browser: &BrowserState| bulk_targets(browser, &matching_tabs(browser, 0)).copies;
        assert_eq!(copies(&browser), [second, third]);
        browser.tabs_space = Some(0);
        assert!(copies(&browser).is_empty());
        browser.tabs_space = Some(work);
        browser.tabs_query = "Draft".into();
        assert_eq!(copies(&browser), [third]);
        browser.tabs_query = "Draft 2".into();
        assert!(copies(&browser).is_empty());
    }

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
    fn folder_search_combines_with_space_and_privacy_filters() {
        let mut browser = BrowserState::new("https://regular.test/");
        let work = browser.add_workspace("Work");
        let private = browser.add_private_workspace("Private");
        for space in [work, private] {
            let folder = browser.add_folder(space, "Listening".into());
            let tab = browser.add_tab(space, "https://radio.example/");
            browser.tab_mut(tab).unwrap().folder = Some(folder);
        }
        browser.tabs_query = "  LISTEN  ".into();
        let results = matching_tabs(&browser, 0);
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].space, work);
        assert_eq!(results[0].folder, Some("Listening"));
        browser.tabs_space = Some(0);
        assert!(matching_tabs(&browser, 0).is_empty());
    }

    #[test]
    fn activity_filters_keep_internal_pages_out_of_audio_and_sleep_counts() {
        let states = [
            State::Front,
            State::Heion,
            State::Playing,
            State::Awake,
            State::Awake,
            State::Asleep,
        ];
        assert_eq!(
            Activity::counts(states.into_iter()).map(|(_, n)| n),
            [6, 2, 1, 1]
        );
        for state in states {
            assert!(Activity::All.includes(state));
            assert_eq!(Activity::Awake.includes(state), state == State::Awake);
            assert_eq!(Activity::Playing.includes(state), state == State::Playing);
            assert_eq!(Activity::Asleep.includes(state), state == State::Asleep);
        }
    }

    #[test]
    fn activity_toolbar_wraps_and_accepts_keyboard_input_in_both_appearances() {
        use crate::theme;
        use egui::Key::{Enter, Tab};

        for (dark, width) in [(false, 280.0), (true, 780.0)] {
            let ctx = egui::Context::default();
            crate::redraw::install_fonts(&ctx);
            let mut palette = theme::resolve(
                theme::ThemeMode::Auto,
                dark,
                theme::AccentColor::Sky,
                &theme::Appearance::default(),
            );
            palette.material.animation = 0.0;
            theme::apply(&ctx, &palette);
            let mut selected = Activity::All;
            let mut expanded = false;
            for (step, key) in [Tab, Tab, Enter, Tab, Enter, Tab, Tab, Enter]
                .into_iter()
                .enumerate()
            {
                for pressed in [true, false] {
                    let input = egui::RawInput {
                        events: vec![egui::Event::Key {
                            key,
                            physical_key: None,
                            pressed,
                            repeat: false,
                            modifiers: egui::Modifiers::NONE,
                        }],
                        ..Default::default()
                    };
                    let mut output = ctx.run_ui(input, |ui| {
                        let area = Rect::from_min_size(ui.cursor().min, vec2(width, 480.0));
                        let mut pane = ui.new_child(egui::UiBuilder::new().max_rect(area));
                        let mut memory =
                            egui::collapsing_header::CollapsingState::load_with_default_open(
                                &ctx,
                                pane.scope_id().with("memory"),
                                false,
                            );
                        selected = overview(
                            &mut pane,
                            &palette,
                            [State::Awake, State::Playing, State::Asleep].into_iter(),
                            Some(800_000),
                            &mut memory,
                        );
                        expanded = memory.is_open();
                        memory.store(&ctx);
                        assert!(pane.min_rect().width() <= width + 1.0);
                    });
                    output.textures_delta.clear();
                }
                if step == 2 {
                    assert!(selected == Activity::Awake);
                }
            }
            assert!(selected == Activity::Playing);
            assert!(expanded);
        }
    }

    #[test]
    fn sleep_button_shows_and_targets_only_the_counted_tabs() {
        use crate::theme;
        use egui::{Event, Modifiers, PointerButton, RawInput, Shape};

        let mut browser = BrowserState::new("https://home.test/");
        let a = browser.add_tab(0, "https://a.test/");
        let b = browser.add_tab(0, "https://b.test/");
        for (dark, width) in [(false, 280.0), (true, 780.0)] {
            let ctx = egui::Context::default();
            crate::redraw::install_fonts(&ctx);
            let palette = theme::resolve(
                theme::ThemeMode::Auto,
                dark,
                theme::AccentColor::Sky,
                &theme::Appearance::default(),
            );
            theme::apply(&ctx, &palette);
            let frame = |ids: &[TabId], events| {
                let mut actions = Vec::new();
                let input = RawInput {
                    screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(width, 800.0))),
                    events,
                    ..Default::default()
                };
                let mut after = 30;
                let mut output = ctx.run_ui(input, |ui| {
                    let targets = BulkTargets {
                        idle: ids.to_vec(),
                        copies: Vec::new(),
                    };
                    sleep_settings(ui, &palette, targets, &mut after, &mut actions);
                    assert!(ui.min_rect().width() <= width + 1.0);
                });
                output.textures_delta.clear();
                let label = format!("{} · {}", tr("tabs-suspend-idle"), ids.len());
                let button = output.shapes.iter().find_map(|s| match &s.shape {
                    Shape::Text(text) if text.galley.text() == label => {
                        Some(text.pos + 0.5 * text.galley.size())
                    },
                    _ => None,
                });
                (button.expect("count on the sleep button"), actions)
            };
            for ids in [&[a, b][..], &[]] {
                frame(ids, Vec::new());
                let pos = frame(ids, Vec::new()).0;
                let click = |pressed| Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed,
                    modifiers: Modifiers::NONE,
                };
                assert!(
                    frame(ids, vec![Event::PointerMoved(pos), click(true)])
                        .1
                        .is_empty()
                );
                let actions = frame(ids, vec![click(false)]).1;
                if ids.is_empty() {
                    assert!(actions.is_empty());
                } else {
                    assert!(
                        matches!(actions.as_slice(), [UiAction::SuspendTab(x), UiAction::SuspendTab(y)] if (*x, *y) == (a, b))
                    );
                }
            }
        }
    }

    #[test]
    fn clear_filters_restores_all_visible_tabs_from_the_keyboard() {
        use crate::theme;
        use egui::Key::{Enter, Tab};

        let ctx = egui::Context::default();
        crate::redraw::install_fonts(&ctx);
        let palette = theme::resolve(
            theme::ThemeMode::Light,
            false,
            theme::AccentColor::Sky,
            &theme::Appearance::default(),
        );
        let mut browser = BrowserState::new("https://home.test/");
        let private = browser.add_private_workspace("Private");
        browser.add_tab(private, "https://secret.test/");
        browser.tabs_space = Some(0);
        browser.tabs_query = "missing".into();
        let mut started = false;
        let mut activity = Activity::Awake;
        for key in [Tab, Enter] {
            for pressed in [true, false] {
                let input = egui::RawInput {
                    events: vec![egui::Event::Key {
                        key,
                        physical_key: None,
                        pressed,
                        repeat: false,
                        modifiers: egui::Modifiers::NONE,
                    }],
                    ..Default::default()
                };
                let mut output = ctx.run_ui(input, |ui| {
                    let id = ui.scope_id().with("activity");
                    if !started {
                        ctx.data_mut(|d| d.insert_temp(id, activity));
                        started = true;
                    }
                    empty_results(ui, &palette, &mut browser, activity);
                    activity = ctx.data(|d| d.get_temp::<Activity>(id)).unwrap_or_default();
                });
                output.textures_delta.clear();
            }
        }
        assert!(activity == Activity::All);
        assert!(browser.tabs_space.is_none() && browser.tabs_query.is_empty());
        assert_eq!(matching_tabs(&browser, 0).len(), 1);
    }

    #[test]
    fn tab_switch_target_never_covers_the_action_buttons() {
        for width in [148.0, 240.0, 320.0, 469.0, 470.0, 720.0, 850.0] {
            let stacked = width < 470.0;
            let height = if stacked { 83.0 } else { 56.0 };
            let row = Rect::from_min_size(pos2(13.0, 55.0), vec2(width, height));
            let (lead, status, tools) = row_parts(row, stacked);
            for part in [lead, status, tools] {
                assert!(part.is_positive() && row.contains_rect(part));
            }
            assert!(!lead.intersects(tools));
            assert!(!lead.intersects(status));
            assert!(!status.intersects(tools));
            assert!(tools.width() / 4.0 >= 28.0);
        }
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
