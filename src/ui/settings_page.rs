//! `heion://settings`.
//!
//! Every section of it — appearance, general, layout, passwords, about — the
//! search across them and the way down a long one. The rail is in `rail`, and
//! what it shares with Heion's other pages in `page`. This is where the great
//! majority of `chrome.settings` is read and written; almost nowhere else
//! touches it.

use crate::l10n::text as tr;
use crate::state::SettingsSection;
use egui::{
    Align2, CornerRadius, CursorIcon, FontId, Frame, Id, Margin, Rect, RichText, Sense, Shape,
    Stroke, TextEdit, Ui, Vec2, pos2, vec2,
};

use crate::glass;
use crate::icons::{self, Icon};
use crate::settings::{NewTabPage, SearchEngine};
use crate::theme::{self, AccentColor, Palette, ThemeMode, Tier};
use crate::widgets;

use super::*;
mod about;
mod appearance;
mod choices;
mod downloads;
mod general;
mod history;
mod layout;
mod new_tab;
mod page;
mod privacy;
mod protection;
pub(in crate::ui) use protection::protection_button;
mod rail;
mod search;
use crate::state::SettingsNavigation;
pub(crate) use search::{setting_destination, settings_address};
mod sidebar_window;

use about::settings_about;
pub(in crate::ui) use about::update_icon;
pub(in crate::ui) use appearance::*;
use choices::*;
use downloads::*;
use general::*;
use history::*;
pub(in crate::ui) use history::{confirm_clear_history, danger_ink};
use layout::*;
use new_tab::*;
pub(in crate::ui) use page::*;
pub(in crate::ui) use privacy::*;
use sidebar_window::*;

/// The widest the cards grow beside the rail. A row's control is on its far
/// side, and past this the eye loses the row on the way there.
const CARDS_MAX: f32 = 780.0;

pub(crate) fn draw_settings_page(
    root: &mut Ui,
    chrome: &mut ChromeContext,
    content_rect: Rect,
    actions: &mut Vec<UiAction>,
) {
    let Some(tab_id) = chrome.browser.active_tab else {
        return;
    };
    let Some(mut nav) = chrome
        .browser
        .tab_mut(tab_id)
        .and_then(|tab| tab.settings_navigation.take())
    else {
        return;
    };
    let palette = chrome.palette;
    let ctx = root.ctx().clone();
    paint_builtin_page(root, content_rect, &palette);
    let page = builtin_page_rect(content_rect, chrome.window_controls_room(content_rect));
    let mut area = root.new_child(
        egui::UiBuilder::new()
            .id_salt(("settings", tab_id))
            .max_rect(page),
    );
    area.set_clip_rect(builtin_clip(page).intersect(root.clip_rect()));
    let before = nav.page.query.clone();
    let results = search::find(
        &ctx,
        &before,
        chrome.updates.enabled(),
        &chrome.native_glass,
    );
    let found = (!before.trim().is_empty())
        .then(|| SettingsSection::ALL.map(|s| results.iter().filter(|t| t.section == s).count()));
    let wide = page.width() >= 700.0 && page.height() >= rail::LEAST;
    let column = if wide {
        // The rail and the cards are one group. Centre the group so the
        // cards never drift away from the rail on a wide window.
        let column = (page.width() - rail::WIDTH - rail::GAP).min(CARDS_MAX);
        let group = rail::WIDTH + rail::GAP + column;
        let left = page.left() + ((page.width() - group) * 0.5).max(0.0);
        let side = Rect::from_min_size(pos2(left, page.top()), vec2(rail::WIDTH, page.height()));
        rail::draw(&mut area, side, chrome, &palette, found, actions, &mut nav);
        Rect::from_min_size(
            pos2(side.right() + rail::GAP, page.top()),
            vec2(column, page.height()),
        )
    } else {
        centre_builtin_column(page)
    };

    let mut body = area.new_child(
        egui::UiBuilder::new()
            .max_rect(column)
            .layout(egui::Layout::top_down(egui::Align::Min)),
    );
    body.shrink_clip_rect(builtin_clip(column));
    if !wide {
        builtin_search(
            &mut body,
            &palette,
            "settings_search",
            &mut nav.page.query,
            tr("settings-find"),
        );
        body.add_space(8.0);
        rail::draw_narrow(&mut body, &mut nav, &palette, found);
        body.add_space(12.0);
    }
    let results = if nav.page.query != before {
        if nav.pending.is_none() {
            nav.query_changed();
        }
        ctx.request_repaint();
        search::find(
            &ctx,
            &nav.page.query,
            chrome.updates.enabled(),
            &chrome.native_glass,
        )
    } else {
        results
    };
    let section = nav.page.section;
    let searching = !nav.page.query.trim().is_empty();
    let (rise, opacity) = arrival(&area, &palette, (section, searching));
    // The title travels a shorter distance than the cards below it.
    body.add_space(rise * 0.65);
    body.multiply_opacity(opacity);
    if !searching
        && nav.can_return_to_results()
        && widgets::action_button(
            &mut body,
            &palette,
            Icon::Back,
            tr("settings-back-results"),
            false,
        )
        .clicked()
    {
        actions.push(UiAction::Back);
    }
    page_header(
        &mut body,
        &palette,
        section,
        searching,
        chrome.updates,
        actions,
    );

    body.add_space(rise * 0.55);
    let seen_id = area.scope_id().with(("settings_cards_seen", section));
    let mut measuring_links = false;
    if !searching {
        let seen: Seen = ctx.data(|data| data.get_temp(seen_id)).unwrap_or_default();
        measuring_links = seen.cards.is_empty() && body.available_height() >= LINKS_HEIGHT;
        if let Some(card) = jump_chips(&mut body, &palette, seen_id, &seen) {
            nav.pending = Some(card);
        }
        if let Some(key) = nav.pending.take() {
            ctx.data_mut(|d| {
                d.insert_temp(jump_id(), key);
                d.insert_temp(seen_id.with("held"), key);
            });
        }
    }

    let mut scroll = egui::ScrollArea::vertical().id_salt((
        "settings_cards",
        if searching { None } else { Some(section) },
    ));
    if std::mem::take(&mut nav.restore_scroll) {
        scroll = scroll.vertical_scroll_offset(nav.page.offset);
    }
    let shown = builtin_scroll(&mut body, scroll, |ui| {
        if searching {
            search_results(ui, &palette, &mut nav, &results, actions);
        } else {
            draw_settings_cards(ui, section, chrome, &palette, actions);
        }
    });
    let offset = shown.state.clamped_offset().y;
    nav.page.offset = offset;
    if !searching {
        let top = shown.inner_rect.top() - offset;
        let cards = take::<Vec<(&'static str, f32)>>(&ctx, cards_id()).unwrap_or_default();
        if measuring_links && cards.len() >= LINKS_MIN {
            // Reserve the first row of links before showing the new section.
            ctx.request_discard("measure Settings section links");
        }
        let seen = Seen {
            cards: cards.into_iter().map(|(key, at)| (key, at - top)).collect(),
            offset,
            end: shown.content_size.y - shown.inner_rect.height(),
        };
        ctx.data_mut(|data| {
            data.insert_temp(seen_id, seen);
            data.remove::<&'static str>(jump_id());
        });
    }
    if let Some(tab) = chrome.browser.tab_mut(tab_id) {
        tab.store_settings_navigation(nav);
    }
    // The heading stands clear of the cards until they pass under it.
    let passed = (offset / 18.0).clamp(0.0, 1.0);
    if passed > 0.0 {
        body.painter().hline(
            column.x_range(),
            shown.inner_rect.top(),
            Stroke::new(1.0, palette.border.gamma_multiply(passed)),
        );
    }
}

fn ctx_time(ctx: &egui::Context) -> f64 {
    ctx.input(|input| input.time)
}

/// A new section, or a new search, rises a few points into place and fades
/// in, rather than replacing the page in a single frame. Returns how far
/// below its place it is and how much of it is there.
fn arrival(area: &Ui, palette: &Palette, shown: (SettingsSection, bool)) -> (f32, f32) {
    let ctx = area.ctx();
    let id = area.scope_id().with("settings_page_switch");
    let now = ctx_time(ctx);
    let (last, started) = ctx
        .data(|data| data.get_temp::<((SettingsSection, bool), f64)>(id))
        .unwrap_or((shown, f64::NEG_INFINITY));
    let started = if last == shown { started } else { now };
    ctx.data_mut(|data| data.insert_temp(id, (shown, started)));
    let duration = f64::from(palette.material.animation * 1.3);
    let t = if duration > 0.0 {
        ((now - started) / duration).clamp(0.0, 1.0) as f32
    } else {
        1.0
    };
    if t < 1.0 {
        ctx.request_repaint();
    }
    let eased = glass::ease_out(t);
    (10.0 * (1.0 - eased), 0.35 + 0.65 * eased)
}

/// What was left in egui's memory under `id`, which then forgets it.
fn take<T: Clone + Send + Sync + 'static>(ctx: &egui::Context, id: Id) -> Option<T> {
    ctx.data_mut(|data| {
        let left = data.get_temp::<T>(id);
        data.remove::<T>(id);
        left
    })
}

fn jump_id() -> Id {
    Id::unique("settings_jump")
}

/// Where the cards leave their names and places as they are drawn.
fn cards_id() -> Id {
    Id::unique("settings_cards_now")
}

/// The cards of a section as they were last drawn: each one's heading and
/// how far down it is, how far the section was scrolled and how far it goes.
#[derive(Clone, Default)]
struct Seen {
    cards: Vec<(&'static str, f32)>,
    offset: f32,
    end: f32,
}

impl Seen {
    /// The card being read: the last whose heading has come up to the top,
    /// or the last of all once there is no more to scroll.
    fn reading(&self) -> usize {
        if self.offset > 1.0 && self.offset >= self.end - 1.0 {
            return self.cards.len().saturating_sub(1);
        }
        self.cards
            .iter()
            .rposition(|(_, top)| *top <= self.offset + 48.0)
            .unwrap_or_default()
    }
}

const LINKS_MIN: usize = 4;
const LINKS_HEIGHT: f32 = 290.0;

/// The cards of a long section by name, each a way straight to it. Returns
/// the one pressed.
fn jump_chips(ui: &mut Ui, palette: &Palette, seen_id: Id, seen: &Seen) -> Option<&'static str> {
    // A small window has more use for the room, and a short section is seen
    // whole.
    if seen.cards.len() < LINKS_MIN || ui.available_height() < LINKS_HEIGHT {
        return None;
    }
    // The last cards may not reach the top. The one that was asked for stays
    // marked until the reader scrolls on.
    let held_id = seen_id.with("held");
    let held = ui.ctx().data(|data| data.get_temp::<&'static str>(held_id));
    let moved = ui.input(|input| {
        input.smooth_scroll_delta().y != 0.0 || input.pointer.is_decidedly_dragging()
    });
    let mut reading = seen.reading();
    if let Some(title) = held {
        if moved {
            ui.ctx()
                .data_mut(|data| data.remove::<&'static str>(held_id));
        } else if let Some(index) = seen.cards.iter().position(|(each, _)| *each == title) {
            reading = index;
        }
    }
    let mut pressed = None;
    let total: f32 = seen
        .cards
        .iter()
        .map(|(key, _)| {
            ui.painter()
                .layout_no_wrap(tr(key).into(), FontId::proportional(12.5), palette.text)
                .size()
                .x
                + 28.0
        })
        .sum();
    if total > ui.available_width() {
        egui::ComboBox::from_id_salt(seen_id.with("jump"))
            .width(ui.available_width())
            .selected_text(format!(
                "{}  ·  {}",
                tr("settings-in-section"),
                tr(seen.cards[reading].0)
            ))
            .wrap()
            .show_glass(ui, |ui| {
                for (i, &(key, _)) in seen.cards.iter().enumerate() {
                    if ui.selectable_label(i == reading, tr(key)).clicked() {
                        pressed = Some(key);
                        ui.close();
                    }
                }
            });
        ui.add_space(8.0);
        return pressed;
    }
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(4.0, 4.0);
        for (index, (title, _)) in seen.cards.iter().enumerate() {
            if jump_chip(ui, palette, tr(title), index == reading).clicked() {
                pressed = Some(*title);
            }
        }
    });
    ui.add_space(8.0);
    pressed
}

fn jump_chip(ui: &mut Ui, palette: &Palette, label: &str, current: bool) -> egui::Response {
    let text = ui.painter().layout_no_wrap(
        label.to_owned(),
        FontId::proportional(12.5),
        egui::Color32::PLACEHOLDER,
    );
    let (rect, response) = ui.allocate_exact_size(vec2(text.size().x + 24.0, 28.0), Sense::click());
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, current, label));
    let duration = palette.material.animation;
    let on = glass::ease_out(ui.ctx().animate_bool_with_time(
        response.id.with("current"),
        current,
        duration,
    ));
    let hover = glass::ease_out(ui.ctx().animate_bool_with_time(
        response.id.with("hover"),
        response.hovered(),
        duration.min(0.12),
    ));
    if hover > 0.0 {
        ui.painter().rect_filled(
            rect,
            palette.corner(Tier::Row),
            palette.surface_hover.gamma_multiply(hover),
        );
    }
    afterglow::selection(ui, rect, palette, on);
    let ink = theme::mix(palette.text_muted, palette.text, on.max(hover));
    ui.painter()
        .galley(rect.center() - text.size() * 0.5, text, ink);
    if response.has_focus() {
        icons::paint_focus(ui, palette, rect, Tier::Row);
    }
    response.on_hover_cursor(CursorIcon::PointingHand)
}

/// What an update is doing and the colour that says so, where there is
/// something to say.
fn update_state(
    status: crate::updates::Status,
    palette: &Palette,
) -> Option<(&'static str, egui::Color32)> {
    use crate::updates::Status;
    match status {
        Status::Current => Some((tr("settings-status-up-to-date"), palette.success)),
        Status::Checking => Some((tr("settings-status-checking"), palette.text_muted)),
        Status::Available | Status::Downloading | Status::Staging => {
            Some((tr("settings-status-update-available"), palette.accent_ink()))
        },
        Status::Ready | Status::Installing => {
            Some((tr("settings-status-update-ready"), palette.accent_ink()))
        },
        _ => None,
    }
}

/// The top of a section: its icon, its name and a line on what is in it. On
/// the right, a pill while an update waits, which goes to Updates.
fn page_header(
    ui: &mut Ui,
    palette: &Palette,
    section: SettingsSection,
    searching: bool,
    updates: &crate::updates::Snapshot,
    actions: &mut Vec<UiAction>,
) {
    use crate::updates::Status;
    if searching {
        page_heading_icon(
            ui,
            palette,
            Icon::Search,
            tr("settings-search-results"),
            None,
            |_| {},
        );
        return;
    }
    let waiting = !matches!(updates.status, Status::Current | Status::Checking)
        && section != SettingsSection::About;
    let pill = update_state(updates.status, palette).filter(|_| waiting);
    page_heading_icon(
        ui,
        palette,
        rail::icon_of(section),
        section.label(),
        Some(section_description(section)),
        |ui| {
            if let Some((label, colour)) = pill
                && status_pill(ui, palette, label, colour, Sense::click()).clicked()
            {
                actions.push(UiAction::OpenSetting("settings-updates-status"));
            }
        },
    );
}

fn section_description(section: crate::state::SettingsSection) -> &'static str {
    tr(match section {
        SettingsSection::General => "settings-general-description",
        SettingsSection::Appearance => "settings-appearance-description",
        SettingsSection::Sidebar => "settings-sidebar-description",
        SettingsSection::NewTab => "settings-new-tab-description",
        SettingsSection::Privacy => "settings-privacy-description",
        SettingsSection::Profiles => "settings-profiles-description",
        SettingsSection::Passwords => "settings-passwords-description",
        SettingsSection::Websites => "settings-websites-description",
        SettingsSection::About => "settings-about-description",
    })
}

/// A rounded pill with a coloured dot and a short state: a button where
/// `sense` says it can be pressed, and otherwise only there to be read.
fn status_pill(
    ui: &mut Ui,
    palette: &Palette,
    label: &str,
    colour: egui::Color32,
    sense: Sense,
) -> egui::Response {
    let pressable = sense.senses_click();
    let font = FontId::proportional(12.0);
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_owned(), font, palette.text);
    let size = vec2(galley.size().x + 32.0, 26.0);
    let (rect, response) = ui.allocate_exact_size(size, sense);
    let hover = ui.ctx().animate_bool_with_time(
        response.id,
        pressable && response.hovered(),
        palette.material.animation.min(0.12),
    );
    let round = palette.rounding(Tier::Pill, rect);
    ui.painter().rect(
        rect,
        round,
        builtin_card(palette)
            .fill
            .blend(colour.gamma_multiply(0.10 + 0.06 * hover)),
        Stroke::new(1.0, colour.gamma_multiply(0.35)),
        StrokeKind::Inside,
    );
    if pressable {
        crate::widgets::outline(ui, rect, round, 0.0);
    }
    if response.has_focus() {
        ui.painter().rect_stroke(
            rect,
            round,
            Stroke::new(1.5, palette.accent_ink()),
            StrokeKind::Inside,
        );
    }
    ui.painter()
        .circle_filled(pos2(rect.left() + 13.0, rect.center().y), 3.5, colour);
    ui.painter().galley(
        pos2(rect.left() + 22.0, rect.center().y - galley.size().y * 0.5),
        galley,
        palette.text,
    );
    let role = if pressable {
        egui::Role::Button
    } else {
        egui::Role::Label
    };
    response.widget_info(|| egui::WidgetInfo::labeled(role, true, label));
    if pressable {
        response.on_hover_cursor(CursorIcon::PointingHand)
    } else {
        response
    }
}

fn draw_settings_cards(
    ui: &mut Ui,
    section: SettingsSection,
    chrome: &mut ChromeContext,
    palette: &Palette,
    actions: &mut Vec<UiAction>,
) {
    ui.push_id(section, |ui| match section {
        SettingsSection::General => settings_general(ui, chrome, palette, actions),
        SettingsSection::Appearance => settings_appearance(ui, chrome, palette, actions),
        SettingsSection::Sidebar => settings_sidebar(ui, chrome, palette, actions),
        SettingsSection::NewTab => settings_new_tab(ui, chrome, palette, actions),
        SettingsSection::Privacy => settings_privacy(ui, chrome, palette, actions),
        SettingsSection::Profiles => settings_profiles(ui, chrome, palette, actions),
        SettingsSection::Passwords => settings_passwords(ui, chrome, palette, actions),
        SettingsSection::Websites => settings_websites(ui, chrome, palette, actions),
        SettingsSection::About => settings_about(ui, chrome, palette, actions),
    });
}

/// One switch row of a card: its name, what it does under that, and the
/// switch on the right, set apart from the row above by a hairline.
fn switch(
    ui: &mut Ui,
    value: &mut bool,
    label: &str,
    description: Option<&str>,
    palette: &Palette,
) -> bool {
    on_row(ui, palette, label, description, |ui| {
        widgets::toggle_row(ui, value, label, description, palette)
    })
}

/// The muted lines that go with a card's controls and say what they do.
fn note(ui: &mut Ui, palette: &Palette, text: impl Into<String>) {
    ui.add_space(4.0);
    ui.label(
        RichText::new(text.into())
            .size(12.5)
            .color(palette.text_muted),
    );
}

/// A labelled slider with its reading in the corner.
///
/// The reading is painted after the slider has run rather than before it: on a
/// drag the two are otherwise a frame apart, and a number trailing the handle
/// it belongs to is the kind of small wrongness nobody can name and everybody
/// sees. Same reserve-and-backfill the section cards use.
pub(in crate::ui) fn tuning(
    ui: &mut Ui,
    palette: &Palette,
    label: &str,
    value: &mut f32,
    range: std::ops::RangeInclusive<f32>,
    reading: impl Fn(f32) -> String,
) -> widgets::SliderOut {
    let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), 18.0), Sense::hover());
    ui.painter().text(
        pos2(row.min.x, row.center().y),
        Align2::LEFT_CENTER,
        label,
        FontId::proportional(13.0),
        palette.text,
    );
    let slot = ui.painter().add(Shape::Noop);
    let out = widgets::slider(ui, value, range, palette);
    let galley =
        ui.painter()
            .layout_no_wrap(reading(*value), FontId::monospace(11.0), palette.text_muted);
    ui.painter().set(
        slot,
        Shape::galley(
            pos2(
                row.max.x - galley.size().x,
                row.center().y - galley.size().y * 0.5,
            ),
            galley,
            palette.text_muted,
        ),
    );
    out
}

fn settings_section(ui: &mut Ui, palette: &Palette, key: &'static str, add: impl FnOnce(&mut Ui)) {
    section_card(ui, palette, key, false, add);
}

fn danger_section(ui: &mut Ui, palette: &Palette, key: &'static str, add: impl FnOnce(&mut Ui)) {
    section_card(ui, palette, key, true, add);
}

fn section_card(
    ui: &mut Ui,
    palette: &Palette,
    key: &'static str,
    danger: bool,
    add: impl FnOnce(&mut Ui),
) {
    ui.add_space(2.0);
    let heading = ui
        .horizontal(|ui| {
            ui.add_space(3.0);
            if danger {
                let (dot, _) = ui.allocate_exact_size(vec2(10.0, 18.0), Sense::hover());
                ui.painter()
                    .circle_filled(dot.center(), 4.0, palette.danger);
            }
            ui.label(weighted(tr(key), 15.5, 620.0, palette.text))
        })
        .inner;
    ui.ctx().data_mut(|d| {
        d.get_temp_mut_or_default::<Vec<(&'static str, f32)>>(cards_id())
            .push((key, heading.rect.top()));
    });
    if target_requested(ui, key) {
        // Put focus on the heading, never on a destructive action.
        let focus = ui.interact(
            heading.rect,
            heading.id.with("landing"),
            Sense::focusable_noninteractive(),
        );
        focus.request_focus();
        ui.scroll_to_rect_animation(
            heading.rect.expand(4.0),
            Some(egui::Align::TOP),
            travel(palette),
        );
    }
    ui.add_space(8.0);
    let mut card = builtin_card(palette);
    if danger {
        card = card.stroke(Stroke::new(1.0, palette.danger.gamma_multiply(0.35)));
    }
    super::show_card(ui, palette, card, |ui| {
        ui.set_width(ui.available_width());
        ui.spacing_mut().item_spacing.y = 6.0;
        ui.push_id(key, add);
    });
    ui.add_space(22.0);
}

fn target_requested(ui: &Ui, key: &'static str) -> bool {
    ui.ctx()
        .data(|d| d.get_temp::<&'static str>(jump_id()) == Some(key))
}

fn target_row<T>(ui: &mut Ui, key: &'static str, add: impl FnOnce(&mut Ui) -> T) -> T {
    let target = target_requested(ui, key);
    let top = ui.cursor().top();
    let value = add(ui);
    if target {
        let rect = Rect::from_min_max(pos2(ui.max_rect().left(), top), ui.min_rect().max);
        ui.scroll_to_rect_animation(
            rect.expand(4.0),
            Some(egui::Align::Center),
            egui::style::ScrollAnimation::none(),
        );
    }
    value
}

fn result_key_id() -> Id {
    Id::unique("settings_result_key")
}

fn search_results(
    ui: &mut Ui,
    palette: &Palette,
    nav: &mut SettingsNavigation,
    results: &[search::Task],
    actions: &mut Vec<UiAction>,
) {
    let key = take::<egui::Key>(ui.ctx(), result_key_id());
    if results.is_empty() {
        ui.vertical_centered(|ui| {
            super::history_page::activity_empty(
                ui,
                palette,
                Icon::Search,
                tr("settings-no-results"),
            );
        });
        return;
    }
    let selected = &mut nav.page.selected;
    *selected = (*selected).min(results.len() - 1);
    match key {
        Some(egui::Key::ArrowDown) => *selected = (*selected + 1) % results.len(),
        Some(egui::Key::ArrowUp) => *selected = (*selected + results.len() - 1) % results.len(),
        Some(egui::Key::Enter) => actions.push(UiAction::OpenSetting(results[*selected].key)),
        _ => {},
    }
    for (i, task) in results.iter().enumerate() {
        let title = task.label();
        let width = (ui.available_width() - 68.0).max(1.0);
        let label = ui.painter().layout(
            title.into(),
            FontId::proportional(14.5),
            palette.text,
            width,
        );
        let path = ui.painter().layout(
            task.section.label().into(),
            FontId::proportional(12.5),
            palette.text_muted,
            width,
        );
        let h = label.size().y + path.size().y + 24.0;
        let (rect, response) =
            ui.allocate_exact_size(vec2(ui.available_width(), h), Sense::click());
        response.widget_info(|| {
            egui::WidgetInfo::labeled(
                egui::Role::Button,
                true,
                format!("{title}, {}", task.section.label()),
            )
        });
        if response.clicked() {
            actions.push(UiAction::OpenSetting(task.key));
        }
        if response.gained_focus() {
            *selected = i;
        }
        if *selected == i && key.is_some() {
            response.scroll_to_me_animation(None, travel(palette));
        }
        let painter = ui.painter();
        if i == *selected {
            afterglow::selection(ui, rect, palette, 1.0);
        } else if response.hovered() {
            painter.rect_filled(rect, palette.corner(Tier::Row), palette.surface_hover);
        }
        let icon = |x, size| Rect::from_center_size(pos2(x, rect.center().y), Vec2::splat(size));
        icons::draw_icon(
            painter,
            icon(rect.left() + 22.0, 18.0),
            rail::icon_of(task.section),
            palette.accent_ink(),
        );
        icons::draw_icon(
            painter,
            icon(rect.right() - 16.0, 11.0),
            Icon::CaretRight,
            palette.text_muted,
        );
        painter.galley(rect.left_top() + vec2(42.0, 10.0), label, palette.text);
        painter.galley(
            pos2(rect.left() + 42.0, rect.bottom() - 10.0 - path.size().y),
            path,
            palette.text_muted,
        );
        if response.has_focus() {
            icons::paint_focus(ui, palette, rect, Tier::Row);
        }
        response.on_hover_cursor(CursorIcon::PointingHand);
    }
}

/// A path as Finder users read it: inside the home folder, starting with `~`.
pub(super) fn home_relative(path: &std::path::Path) -> String {
    dirs::home_dir()
        .and_then(|home| path.strip_prefix(home).ok())
        .map(|rest| format!("~/{}", rest.display()))
        .unwrap_or_else(|| path.display().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Event, Key, Modifiers, PointerButton, RawInput};

    #[test]
    fn search_opens_the_selected_task_with_keyboard_or_pointer() {
        let ctx = egui::Context::default();
        crate::redraw::install_fonts(&ctx);
        let palette = theme::resolve(
            ThemeMode::Dark,
            true,
            AccentColor::Blue,
            &theme::Appearance::default(),
        );
        let mut nav = SettingsNavigation::default();
        let mut frame = |events| {
            let input = RawInput {
                screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(430.0, 540.0))),
                events,
                ..Default::default()
            };
            let mut actions = Vec::new();
            let mut out = ctx.run_ui(input, |ui| {
                crate::find::route_page_search(&ctx, Some(crate::state::TabId::default()));
                builtin_search(
                    ui,
                    &palette,
                    "settings_search",
                    &mut nav.page.query,
                    tr("settings-find"),
                );
                let results = search::find(&ctx, &nav.page.query, true, &NativeGlass::default());
                search_results(ui, &palette, &mut nav, &results, &mut actions);
            });
            out.textures_delta.clear();
            let first = out.shapes.iter().find_map(|s| match &s.shape {
                Shape::Text(label) if label.galley.text() == tr("newtab-backdrop") => {
                    Some(label.pos + 0.5 * label.galley.size())
                },
                _ => None,
            });
            (actions, first)
        };
        let key = |key| Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: if key == Key::F {
                Modifiers::COMMAND
            } else {
                Modifiers::NONE
            },
        };
        frame(Vec::new());
        frame(vec![key(Key::F), Event::Text("wallpaper".into())]);
        let pos = frame(vec![key(Key::ArrowDown)]).1.expect("first result");
        assert!(matches!(
            frame(vec![key(Key::Enter)]).0.as_slice(),
            [UiAction::OpenSetting("newtab-wallpaper-animate")]
        ));
        let press = |pressed| Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        frame(vec![Event::PointerMoved(pos), press(true)]);
        assert!(matches!(
            frame(vec![press(false)]).0.as_slice(),
            [UiAction::OpenSetting("newtab-backdrop")]
        ));
    }
}
