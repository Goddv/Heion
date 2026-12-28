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
mod rail;
mod sidebar_window;

use about::*;
pub(in crate::ui) use appearance::*;
use choices::*;
use downloads::*;
pub(in crate::ui) use general::*;
pub(in crate::ui) use history::danger_ink;
use history::*;
use layout::*;
use new_tab::*;
pub(in crate::ui) use page::*;
pub(in crate::ui) use privacy::*;
pub(in crate::ui) use sidebar_window::*;

/// The widest the cards grow beside the rail. A row's control is on its far
/// side, and past this the eye loses the row on the way there.
const CARDS_MAX: f32 = 780.0;

pub(crate) fn draw_settings_page(
    root: &mut Ui,
    chrome: &mut ChromeContext,
    content_rect: Rect,
    actions: &mut Vec<UiAction>,
) {
    let palette = chrome.palette;
    let ctx = root.ctx().clone();
    paint_builtin_page(root, content_rect, &palette);
    let page = builtin_page_rect(content_rect, chrome.window_controls_room(content_rect));
    let mut area = root.new_child(egui::UiBuilder::new().max_rect(page));
    area.set_clip_rect(page.expand2(vec2(9.0, 0.0)).intersect(root.clip_rect()));

    // A card of the results was opened where it belongs.
    if !chrome.browser.settings_query.is_empty()
        && let Some(jump) = ctx.data(|data| data.get_temp::<Jump>(jump_id()))
    {
        chrome.browser.settings_section = jump.section;
        chrome.browser.settings_query.clear();
    }
    let found_id = Id::unique("settings_found");
    let found = (!chrome.browser.settings_query.trim().is_empty()).then(|| {
        ctx.data(|data| data.get_temp::<rail::Found>(found_id))
            // Not counted yet: none is faded until it is known to be empty.
            .unwrap_or([1; SettingsSection::ALL.len()])
    });
    let wide = page.width() >= 700.0 && page.height() >= rail::LEAST;
    let column = if wide {
        // The rail and the cards are one group. Centre the group so the
        // cards never drift away from the rail on a wide window.
        let column = (page.width() - rail::WIDTH - rail::GAP).min(CARDS_MAX);
        let group = rail::WIDTH + rail::GAP + column;
        let left = page.left() + ((page.width() - group) * 0.5).max(0.0);
        let side = Rect::from_min_size(pos2(left, page.top()), vec2(rail::WIDTH, page.height()));
        rail::draw(&mut area, side, chrome, &palette, found, actions);
        Rect::from_min_size(
            pos2(side.right() + rail::GAP, page.top()),
            vec2(column, page.height()),
        )
    } else {
        centre_builtin_column(page)
    };

    let section = chrome.browser.settings_section;
    let words: std::sync::Arc<[String]> = chrome
        .browser
        .settings_query
        .split_whitespace()
        .map(str::to_lowercase)
        .collect();
    let searching = !words.is_empty();
    let (rise, opacity) = arrival(&ctx, &palette, (section, searching));
    let mut body = area.new_child(
        egui::UiBuilder::new()
            .max_rect(column.translate(vec2(0.0, if wide { rise } else { 0.0 })))
            .layout(egui::Layout::top_down(egui::Align::Min)),
    );
    // A row's light reaches past the column it is in.
    body.set_clip_rect(body.clip_rect().intersect(column.expand2(vec2(9.0, 0.0))));
    if !wide {
        builtin_search(
            &mut body,
            &palette,
            "settings_search",
            &mut chrome.browser.settings_query,
            tr("settings-find"),
        );
        body.add_space(8.0);
        rail::draw_narrow(&mut body, chrome, &palette, found);
        body.add_space(14.0 + rise);
    }
    body.multiply_opacity(opacity);
    page_header(
        &mut body,
        &palette,
        section,
        searching,
        chrome.updates,
        actions,
    );

    let seen_id = Id::unique("settings_cards_seen").with(section);
    if !searching {
        let seen: Seen = ctx.data(|data| data.get_temp(seen_id)).unwrap_or_default();
        if let Some(card) = jump_chips(&mut body, &palette, section, &seen) {
            come_to(&ctx, section, card, seen_id.with("held"));
        }
    }

    ctx.data_mut(|data| data.insert_temp(cards_id(), Vec::<(String, f32)>::new()));
    let shown = egui::ScrollArea::vertical()
        .id_salt((
            "settings_cards",
            if searching { None } else { Some(section) },
        ))
        .auto_shrink([false, false])
        .show(&mut body, |ui| {
            if searching {
                let found = search_cards(ui, chrome, &palette, &words, actions);
                if ctx.data(|data| data.get_temp(found_id)) != Some(found) {
                    ctx.data_mut(|data| data.insert_temp(found_id, found));
                    ctx.request_repaint();
                }
            } else {
                draw_settings_cards(ui, section, chrome, &palette, actions);
            }
        });
    let cards = ctx
        .data_mut(|data| data.remove_temp::<Vec<(String, f32)>>(cards_id()))
        .unwrap_or_default();
    let offset = shown.state.clamped_offset().y;
    if !searching {
        let top = shown.inner_rect.top() - offset;
        let seen = Seen {
            cards: cards
                .into_iter()
                .map(|(title, at)| (title, at - top))
                .collect(),
            offset,
            end: shown.content_size.y - shown.inner_rect.height(),
        };
        ctx.data_mut(|data| {
            data.insert_temp(seen_id, seen);
            // Its card has been drawn by now, if there is one.
            data.remove::<Jump>(jump_id());
        });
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

/// Bring `card` into view. Its chip stays the chosen one, `held` under that
/// id, until the page is moved by hand.
fn come_to(ctx: &egui::Context, section: SettingsSection, card: String, held: Id) {
    // Asked for first: inside the closure the context would wait for itself.
    let now = ctx_time(ctx);
    let jump = Jump {
        section,
        card: card.clone(),
    };
    ctx.data_mut(|data| {
        data.insert_temp(jump_id(), jump);
        data.insert_temp(held, (card, now));
    });
    ctx.request_repaint();
}

fn ctx_time(ctx: &egui::Context) -> f64 {
    ctx.input(|input| input.time)
}

/// A new section, or a new search, rises a few points into place and fades
/// in, rather than replacing the page in a single frame. Returns how far
/// below its place it is and how much of it is there.
fn arrival(ctx: &egui::Context, palette: &Palette, shown: (SettingsSection, bool)) -> (f32, f32) {
    let id = Id::unique("settings_page_switch");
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

/// A card to bring into view, in the section it is in.
#[derive(Clone)]
struct Jump {
    section: SettingsSection,
    card: String,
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
    cards: Vec<(String, f32)>,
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

/// The cards of a long section by name, each a way straight to it. Returns
/// the one pressed.
fn jump_chips(
    ui: &mut Ui,
    palette: &Palette,
    section: SettingsSection,
    seen: &Seen,
) -> Option<String> {
    // A small window has more use for the room, and a short section is seen
    // whole.
    if seen.cards.len() < 4 || ui.available_width() < 440.0 || ui.available_height() < 290.0 {
        return None;
    }
    // The last cards may not reach the top. The one that was asked for stays
    // marked until the reader scrolls on.
    let held_id = Id::unique("settings_cards_seen").with(section).with("held");
    let held = ui
        .ctx()
        .data(|data| data.get_temp::<(String, f64)>(held_id));
    let moved = ui.input(|input| {
        input.smooth_scroll_delta().y != 0.0 || input.pointer.is_decidedly_dragging()
    });
    let mut reading = seen.reading();
    if let Some((title, _)) = held {
        if moved {
            ui.ctx()
                .data_mut(|data| data.remove::<(String, f64)>(held_id));
        } else if let Some(index) = seen.cards.iter().position(|(each, _)| *each == title) {
            reading = index;
        }
    }
    let mut pressed = None;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(4.0, 4.0);
        for (index, (title, _)) in seen.cards.iter().enumerate() {
            if jump_chip(ui, palette, title, index == reading).clicked() {
                pressed = Some(title.clone());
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

/// Every card that answers the search, section by section. Returns how many
/// there are in each.
fn search_cards(
    ui: &mut Ui,
    chrome: &mut ChromeContext,
    palette: &Palette,
    words: &std::sync::Arc<[String]>,
    actions: &mut Vec<UiAction>,
) -> rail::Found {
    let id = settings_search_id();
    let ctx = ui.ctx().clone();
    let found = SettingsSection::ALL.map(|section| {
        let filter = CardSearch {
            words: words.clone(),
            section,
            name: section.label().to_lowercase().into(),
            matches: 0,
            reading: false,
        };
        ctx.data_mut(|data| data.insert_temp(id, filter));
        draw_settings_cards(ui, section, chrome, palette, actions);
        let found = take::<CardSearch>(&ctx, id).map_or(0, |search| search.matches);
        if found == 0 {
            // Nor does it leave the space that sets two sections apart.
            ui.add_space(-ui.spacing().item_spacing.y);
        }
        found
    });
    if found.iter().all(|&cards| cards == 0) {
        ui.vertical_centered(|ui| {
            super::history_page::activity_empty(
                ui,
                palette,
                Icon::Search,
                tr("settings-no-results"),
            );
        });
    }
    found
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
        && section != SettingsSection::Updates;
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
                actions.push(UiAction::OpenSettingsSection(SettingsSection::Updates));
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
        SettingsSection::History => "history-description",
        SettingsSection::Downloads => "downloads-description",
        SettingsSection::Updates => "settings-updates-description",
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

/// The search in force while the cards of one section are drawn.
#[derive(Clone)]
struct CardSearch {
    words: std::sync::Arc<[String]>,
    section: SettingsSection,
    /// The section's name, as the words are compared with it.
    name: std::sync::Arc<str>,
    /// How many of its cards answered so far.
    matches: usize,
    /// Whether a card is only being read for its words, unseen.
    reading: bool,
}

fn settings_search_id() -> Id {
    Id::unique("settings_card_search")
}

/// Whether a row by itself answers the search in force, if there is one.
fn answers_search(ctx: &egui::Context, title: &str, description: Option<&str>) -> bool {
    let Some(words) = ctx.data(|data| {
        data.get_temp::<CardSearch>(settings_search_id())
            .map(|search| search.words)
    }) else {
        return false;
    };
    let text = format!("{title} {}", description.unwrap_or_default()).to_lowercase();
    words.iter().all(|word| text.contains(word.as_str()))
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
        SettingsSection::History => settings_history(ui, chrome, palette, actions),
        SettingsSection::Downloads => settings_downloads(ui, chrome, palette, actions),
        SettingsSection::Updates => about::settings_updates(ui, palette, chrome.updates, actions),
        SettingsSection::About => settings_about(ui, palette, actions),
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

pub(crate) fn settings_section(
    ui: &mut Ui,
    palette: &Palette,
    title: &str,
    add_contents: impl FnMut(&mut Ui),
) {
    section_card(ui, palette, title, false, add_contents);
}

/// A section whose controls cannot be taken back: a red mark before its
/// heading and a card tinted red, so it reads as apart from the rest.
fn danger_section(ui: &mut Ui, palette: &Palette, title: &str, add_contents: impl FnMut(&mut Ui)) {
    section_card(ui, palette, title, true, add_contents);
}

fn section_card(
    ui: &mut Ui,
    palette: &Palette,
    title: &str,
    danger: bool,
    mut add_contents: impl FnMut(&mut Ui),
) {
    let search = ui
        .ctx()
        .data(|data| data.get_temp::<CardSearch>(settings_search_id()));
    if let Some(mut search) = search {
        let lower = title.to_lowercase();
        // A word can name the card, its section, or anything written in it:
        // an option, a choice, or a note. Words the heading and the section
        // already cover never need the card drawn to look.
        let heading = |word: &String| lower.contains(word) || search.name.contains(word);
        let answers = search.words.iter().all(heading) || {
            let contents = card_text(ui, &lower, &mut add_contents);
            search
                .words
                .iter()
                .all(|word| heading(word) || contents.contains(word.as_str()))
        };
        if !answers {
            return;
        }
        ui.add_space(2.0);
        if result_heading(ui, palette, search.section, title) {
            let jump = Jump {
                section: search.section,
                card: title.to_owned(),
            };
            ui.ctx().data_mut(|data| data.insert_temp(jump_id(), jump));
            ui.ctx().request_repaint();
        }
        search.matches += 1;
        ui.ctx()
            .data_mut(|data| data.insert_temp(settings_search_id(), search));
    } else {
        // A heading above a grouped card: the card holds the controls, the
        // heading names the group, large enough to find the group by.
        ui.add_space(2.0);
        let heading = ui
            .horizontal(|ui| {
                ui.add_space(3.0);
                if danger {
                    let (dot, _) = ui.allocate_exact_size(vec2(10.0, 18.0), Sense::hover());
                    ui.painter()
                        .circle_filled(dot.center(), 4.0, palette.danger);
                }
                ui.label(weighted(title, 15.5, 620.0, palette.text));
            })
            .response
            .rect;
        note_card(ui, palette, title, heading);
    }
    ui.add_space(8.0);
    let mut card = builtin_card(palette);
    if danger {
        card = card.stroke(Stroke::new(1.0, palette.danger.gamma_multiply(0.35)));
    }
    super::show_card(ui, palette, card, |ui| {
        ui.set_width(ui.available_width());
        ui.spacing_mut().item_spacing.y = 6.0;
        ui.push_id(title, add_contents);
    });
    ui.add_space(22.0);
}

/// Tell the chips above where a card is, and come to it if one of them, or a
/// result of a search, asked for it.
fn note_card(ui: &Ui, palette: &Palette, title: &str, heading: Rect) {
    let wanted = ui.ctx().data_mut(|data| {
        data.get_temp_mut_or_default::<Vec<(String, f32)>>(cards_id())
            .push((title.to_owned(), heading.top()));
        let wanted = data
            .get_temp::<Jump>(jump_id())
            .is_some_and(|jump| jump.card == title);
        if wanted {
            data.remove::<Jump>(jump_id());
        }
        wanted
    });
    if wanted {
        let top = heading.translate(vec2(0.0, -4.0));
        ui.scroll_to_rect_animation(top, Some(egui::Align::TOP), travel(palette));
    }
}

/// The heading of a card among the results of a search: its section, then
/// its name. True when it was pressed, which opens the card where it is.
fn result_heading(ui: &mut Ui, palette: &Palette, section: SettingsSection, title: &str) -> bool {
    let place = ui.painter().layout_no_wrap(
        section.label().to_owned(),
        FontId::proportional(14.0),
        egui::Color32::PLACEHOLDER,
    );
    let name = ui
        .painter()
        .layout_job(weighted(title, 15.5, 620.0, palette.text));
    let size = vec2(40.0 + place.size().x + name.size().x + 22.0, 26.0);
    let (rect, response) =
        ui.allocate_exact_size(size.min(vec2(ui.available_width(), 26.0)), Sense::click());
    let label = format!("{} › {title}", section.label());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Link, true, &label));
    let hover = glass::ease_out(ui.ctx().animate_bool_with_time(
        response.id,
        response.hovered() || response.has_focus(),
        palette.material.animation.min(0.12),
    ));
    let muted = theme::mix(palette.text_muted, palette.accent_ink(), hover);
    let middle = rect.center().y;
    let glyph = |x: f32, size: f32| Rect::from_center_size(pos2(x, middle), vec2(size, size));
    let painter = ui.painter();
    let mut x = rect.left() + 11.0;
    icons::draw_icon(painter, glyph(x, 15.0), rail::icon_of(section), muted);
    x += 14.0;
    let width = place.size().x;
    painter.galley(pos2(x, middle - place.size().y * 0.5), place, muted);
    x += width + 9.0;
    icons::draw_icon(painter, glyph(x, 10.0), Icon::CaretRight, muted);
    x += 9.0;
    painter.galley(
        pos2(x + 2.0 * hover, middle - name.size().y * 0.5),
        name,
        palette.text,
    );
    if response.has_focus() {
        icons::paint_focus(ui, palette, rect, Tier::Row);
    }
    response.on_hover_cursor(CursorIcon::PointingHand).clicked()
}

/// Everything a card would write, lowercased, for search.
///
/// The card is drawn once far outside the window, where nothing can hover or
/// click it, under its own id so its widgets never clash with the card drawn
/// for real. Its shapes are read for their text and then blanked, so nothing
/// of it reaches the screen.
fn card_text(ui: &mut Ui, title: &str, add_contents: &mut dyn FnMut(&mut Ui)) -> String {
    let layer = ui.layer_id();
    let start = ui
        .ctx()
        .graphics_mut(|graphics| graphics.entry(layer).next_idx());
    let far = Rect::from_min_size(
        pos2(-1.0e6, -1.0e6),
        vec2(ui.available_width().max(200.0), 1.0e5),
    );
    let mut probe = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(far)
            .id_salt(("settings_search_probe", title))
            .layout(egui::Layout::top_down(egui::Align::Min)),
    );
    probe.set_clip_rect(far);
    let ctx = ui.ctx().clone();
    let reading = |on: bool| {
        ctx.data_mut(|data| {
            if let Some(mut search) = data.get_temp::<CardSearch>(settings_search_id()) {
                search.reading = on;
                data.insert_temp(settings_search_id(), search);
            }
        });
    };
    reading(true);
    add_contents(&mut probe);
    reading(false);

    let mut text = String::new();
    fn collect(shape: &Shape, text: &mut String) {
        match shape {
            Shape::Text(shape) => {
                text.push_str(shape.galley.text());
                text.push('\n');
            },
            Shape::Vec(shapes) => shapes.iter().for_each(|shape| collect(shape, text)),
            _ => {},
        }
    }
    ui.ctx().graphics_mut(|graphics| {
        let list = graphics.entry(layer);
        let end = list.next_idx().0;
        for clipped in list.all_entries().skip(start.0) {
            collect(&clipped.shape, &mut text);
        }
        for index in start.0..end {
            list.reset_shape(egui::layers::ShapeIdx(index));
        }
    });
    text.to_lowercase()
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

    #[test]
    fn a_pressed_chip_asks_for_its_card_and_stays_chosen() {
        let ctx = egui::Context::default();
        let held = Id::unique("held");
        come_to(&ctx, SettingsSection::General, "Trackpad".to_owned(), held);
        let jump = take::<Jump>(&ctx, jump_id()).expect("a card to come to");
        assert_eq!(jump.card, "Trackpad");
        let (card, _) = take::<(String, f64)>(&ctx, held).expect("a chosen chip");
        assert_eq!(card, "Trackpad");
    }
}
