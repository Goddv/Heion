//! `heion://settings`.
//!
//! Every section of it — appearance, general, layout, passwords, about — and
//! the navigation column down the left. This is where the great majority of
//! `chrome.settings` is read and written; almost nowhere else touches it.

use crate::l10n::text as tr;
use egui::{
    Align2, CornerRadius, CursorIcon, FontId, Frame, Id, Margin, Rect, RichText, Sense, Shape,
    Stroke, TextEdit, Ui, Vec2, pos2, vec2,
};

use crate::glass::{self, Glass};
use crate::icons::{self, Icon};
use crate::settings::{MAX_ACCENT_STRENGTH, NewTabBackground, NewTabPage, SearchEngine};
use crate::theme::{self, AccentColor, Palette, ThemeMode, Tier};
use crate::widgets;

use super::*;
mod about;
mod appearance;
mod downloads;
mod general;
mod history;
mod new_tab;
mod privacy;
mod sidebar_window;

use about::*;
pub(in crate::ui) use appearance::*;
use downloads::*;
pub(in crate::ui) use general::*;
use history::*;
use new_tab::*;
pub(in crate::ui) use privacy::*;
pub(in crate::ui) use sidebar_window::*;

const SPECIMEN_HEIGHT: f32 = 190.0;

pub(crate) fn draw_settings_page(
    root: &mut Ui,
    chrome: &mut ChromeContext,
    content_rect: Rect,
    actions: &mut Vec<UiAction>,
) {
    let palette = chrome.palette;
    let ctx = root.ctx().clone();
    paint_builtin_page(root, content_rect, &palette);
    let page = builtin_page_rect(content_rect, chrome.window_controls_room());
    let wide = page.width() >= 680.0;
    let mut area = root.new_child(egui::UiBuilder::new().max_rect(page));
    area.set_clip_rect(page.intersect(root.clip_rect()));

    use crate::state::SettingsSection;
    let updates = chrome.updates;
    let selection = &mut chrome.browser.settings_section;
    let query = &mut chrome.browser.settings_query;
    let mut pane = page;
    if wide {
        // The navigation and the cards are one group. Centre the group so
        // the cards never drift away from the navigation on a wide window.
        const NAV_WIDTH: f32 = 196.0;
        const NAV_GAP: f32 = 28.0;
        let column = builtin_column(page.width() - NAV_WIDTH - NAV_GAP);
        let group = NAV_WIDTH + NAV_GAP + column;
        let left = page.left() + ((page.width() - group) * 0.5).max(0.0);
        let nav = Rect::from_min_size(pos2(left, page.top()), vec2(NAV_WIDTH, page.height()));
        let mut nav_area = area.new_child(egui::UiBuilder::new().max_rect(nav));
        nav_area.label(
            RichText::new(tr("common-settings"))
                .size(21.0)
                .strong()
                .color(palette.text),
        );
        nav_area.add_space(12.0);
        // Search heads the rail, as it does in System Settings: it looks
        // through every category, so it belongs above them, not inside one.
        builtin_search(
            &mut nav_area,
            &palette,
            "settings_search",
            query,
            tr("settings-find"),
        );
        nav_area.add_space(12.0);
        for section in SettingsSection::ALL {
            if settings_nav(
                &mut nav_area,
                section,
                *selection == section && query.is_empty(),
                true,
                &palette,
            ) {
                *selection = section;
                query.clear();
            }
        }
        if nav_area.min_rect().bottom() + 96.0 < nav.bottom() {
            version_card(&mut nav_area, &palette, nav, updates, actions);
        }
        pane.min.x = nav.right() + NAV_GAP;
        pane.max.x = (pane.min.x + column).min(page.right());
    } else {
        area.label(
            RichText::new(tr("common-settings"))
                .size(20.0)
                .strong()
                .color(palette.text),
        );
        area.add_space(5.0);
        area.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(3.0, 4.0);
            for section in SettingsSection::ALL {
                if settings_nav(
                    ui,
                    section,
                    *selection == section && query.is_empty(),
                    false,
                    &palette,
                ) {
                    *selection = section;
                    query.clear();
                }
            }
        });
        pane.min.y = area.min_rect().bottom() + 10.0;
    }

    let column = if wide {
        pane
    } else {
        centre_builtin_column(pane)
    };
    // A new category, or a new search, rises a few points into place and
    // fades in, rather than replacing the page in a single frame.
    let (rise, opacity) = {
        let id = Id::unique("settings_page_switch");
        let shown = (*selection, query.is_empty());
        let now = ctx.input(|input| input.time);
        let (last, started) = ctx
            .data(|data| data.get_temp::<((crate::state::SettingsSection, bool), f64)>(id))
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
    };
    let mut body = area.new_child(
        egui::UiBuilder::new()
            .max_rect(column.translate(vec2(0.0, rise)))
            .layout(egui::Layout::top_down(egui::Align::Min)),
    );
    body.set_clip_rect(body.clip_rect().intersect(column));
    body.multiply_opacity(opacity);
    if !wide {
        builtin_search(
            &mut body,
            &palette,
            "settings_search",
            query,
            tr("settings-find"),
        );
        body.add_space(15.0);
    }
    let section = *selection;
    let words: Vec<_> = query.split_whitespace().map(str::to_lowercase).collect();
    let searching = !words.is_empty();
    if page_header(&mut body, &palette, section, searching, updates) {
        *selection = SettingsSection::About;
        query.clear();
    }

    egui::ScrollArea::vertical()
        .id_salt((
            "settings_cards",
            if searching { None } else { Some(section) },
        ))
        .auto_shrink([false, false])
        .show(&mut body, |ui| {
            if searching {
                let id = settings_search_id();
                let mut matches = 0_usize;
                let words: std::sync::Arc<[String]> = words.into();
                for section in SettingsSection::ALL {
                    let filter = CardSearch {
                        words: words.clone(),
                        category: section.label().to_lowercase().into(),
                        matches,
                    };
                    ctx.data_mut(|data| data.insert_temp(id, filter));
                    draw_settings_cards(ui, section, chrome, &palette, actions);
                    if let Some(filter) = ctx.data_mut(|data| data.remove_temp::<CardSearch>(id)) {
                        matches = filter.matches;
                    }
                }
                if matches == 0 {
                    ui.label(RichText::new(tr("settings-no-results")).color(palette.text_muted));
                }
            } else {
                if cfg!(windows) && section == SettingsSection::Appearance {
                    let (rect, _) = ui.allocate_exact_size(
                        vec2(ui.available_width(), SPECIMEN_HEIGHT),
                        Sense::hover(),
                    );
                    appearance_specimen(ui, &palette, rect);
                    ui.add_space(14.0);
                }
                draw_settings_cards(ui, section, chrome, &palette, actions);
            }
        });
}

/// The top of a category: its name, a line on what is in it, and on the
/// right a pill with the state of updates. True when the pill was clicked,
/// which goes to About, where updates are.
fn page_header(
    ui: &mut Ui,
    palette: &Palette,
    section: crate::state::SettingsSection,
    searching: bool,
    updates: &crate::updates::Snapshot,
) -> bool {
    use crate::updates::Status;
    let (title, description) = if searching {
        (tr("settings-search-results"), None)
    } else {
        (section.label(), Some(section_description(section)))
    };
    let pill = match updates.status {
        Status::Current => Some((tr("settings-status-up-to-date"), palette.success)),
        Status::Checking => Some((tr("settings-status-checking"), palette.text_muted)),
        Status::Available | Status::Downloading | Status::Staging => {
            Some((tr("settings-status-update-available"), palette.accent))
        },
        Status::Ready | Status::Installing => {
            Some((tr("settings-status-update-ready"), palette.accent))
        },
        _ => None,
    };
    let mut clicked = false;
    page_heading(ui, palette, title, description, |ui| {
        if let Some((label, colour)) = pill.filter(|_| !searching) {
            clicked = status_pill(ui, palette, label, colour);
        }
    });
    clicked
}

/// The top of a built-in page: its title, a line on what is in it, whatever
/// `trailing` adds on the right, and a rule under it all.
pub(super) fn page_heading(
    ui: &mut Ui,
    palette: &Palette,
    title: &str,
    description: Option<&str>,
    trailing: impl FnOnce(&mut Ui),
) {
    ui.allocate_ui_with_layout(
        vec2(ui.available_width(), 34.0),
        egui::Layout::right_to_left(egui::Align::Min),
        |ui| {
            trailing(ui);
            ui.add_space(12.0);
            ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
                ui.spacing_mut().item_spacing.y = 4.0;
                ui.label(
                    RichText::new(title)
                        .size(BUILTIN_HEADING)
                        .strong()
                        .color(palette.text),
                );
                if let Some(description) = description {
                    ui.label(
                        RichText::new(description)
                            .size(13.0)
                            .color(palette.text_muted),
                    );
                }
            });
        },
    );
    ui.add_space(12.0);
    let (rule, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
    ui.painter().hline(
        rule.x_range(),
        rule.center().y,
        Stroke::new(1.0, palette.border),
    );
    ui.add_space(16.0);
}

fn section_description(section: crate::state::SettingsSection) -> &'static str {
    use crate::state::SettingsSection;
    tr(match section {
        SettingsSection::General => "settings-general-description",
        SettingsSection::Appearance => "settings-appearance-description",
        SettingsSection::Sidebar => "settings-sidebar-description",
        SettingsSection::NewTab => "settings-new-tab-description",
        SettingsSection::Privacy => "settings-privacy-description",
        SettingsSection::History => "history-description",
        SettingsSection::Downloads => "downloads-description",
        SettingsSection::About => "settings-about-description",
    })
}

/// How a section's icon moves: `hovered_for` seconds into a hover, and
/// `chosen_for` seconds after the section was chosen. Returns how far it is
/// moved, its scale and turn, and whether it is still moving.
fn icon_motion(
    section: crate::state::SettingsSection,
    hovered: bool,
    hovered_for: f32,
    chosen_for: f32,
) -> (Vec2, f32, f32, bool) {
    use crate::state::SettingsSection as S;
    use std::f32::consts::{PI, TAU};
    const CHOSEN: f32 = 0.7;
    // Eased in over the first fifth of a second, so a hover never jumps.
    let grow = if hovered {
        (hovered_for / 0.2).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let t = hovered_for;
    let (mut offset, mut scale, mut angle) = (Vec2::ZERO, 1.0 + 0.1 * grow, 0.0);
    if grow > 0.0 {
        match section {
            S::General => angle = t * 3.2,
            S::Appearance => angle = (t * 6.0).sin() * 0.38 * grow,
            S::Sidebar => offset.x = (t * 5.0).sin() * 2.6 * grow,
            S::NewTab => scale += (t * 5.0).sin().abs() * 0.16 * grow,
            S::Privacy => {
                // A shake, a rest, a shake: a lock being tried.
                let phase = t % 1.1;
                let burst = if phase < 0.45 {
                    (phase / 0.45 * PI).sin()
                } else {
                    0.0
                };
                offset.x = (t * 30.0).sin() * 1.8 * burst * grow;
                angle = (t * 30.0).sin() * 0.12 * burst * grow;
            },
            S::History => angle = -t * 2.6,
            S::Downloads => {
                offset.y = (t * 4.5).sin().abs() * 3.2 * grow;
                scale += (1.0 - (t * 4.5).sin().abs()) * 0.06 * grow;
            },
            S::About => {
                offset.y = -(t * 4.5).sin().abs() * 3.2 * grow;
                angle = (t * 2.25).sin() * 0.15 * grow;
            },
        }
    }
    let chosen = chosen_for / CHOSEN;
    if (0.0..1.0).contains(&chosen) {
        // A spring: up past its size and settling back.
        let spring = (chosen * PI * 2.5).sin() * (1.0 - chosen).powi(2);
        scale += 0.45 * spring.max(-0.4);
        let eased = 1.0 - (1.0 - chosen).powi(3);
        match section {
            S::General => angle += eased * TAU,
            S::History => angle -= eased * TAU,
            S::Appearance => angle += spring * 0.6,
            S::Privacy => offset.x += (chosen * 40.0).sin() * 2.5 * (1.0 - chosen),
            S::Sidebar => offset.x += spring * 4.0,
            S::Downloads => offset.y += spring * 4.0,
            S::About => offset.y -= spring * 4.0,
            S::NewTab => scale += 0.15 * spring,
        }
    }
    (
        offset,
        scale,
        angle,
        grow > 0.0 || (0.0..1.0).contains(&chosen),
    )
}

/// A rounded pill with a coloured dot and a short state. True when clicked.
pub(super) fn status_pill(
    ui: &mut Ui,
    palette: &Palette,
    label: &str,
    colour: egui::Color32,
) -> bool {
    let font = FontId::proportional(12.0);
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_owned(), font, palette.text);
    let size = vec2(galley.size().x + 32.0, 26.0);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    let hover = ui
        .ctx()
        .animate_bool_with_time(response.id, response.hovered(), 0.12);
    let radius = CornerRadius::same(13);
    ui.painter().rect_filled(
        rect,
        radius,
        theme::mix(builtin_card(palette).fill, colour, 0.10 + 0.06 * hover),
    );
    ui.painter().rect_stroke(
        rect,
        radius,
        Stroke::new(1.0, colour.gamma_multiply(0.35)),
        StrokeKind::Inside,
    );
    ui.painter()
        .circle_filled(pos2(rect.left() + 13.0, rect.center().y), 3.5, colour);
    ui.painter().galley(
        pos2(rect.left() + 22.0, rect.center().y - galley.size().y * 0.5),
        galley,
        palette.text,
    );
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label));
    response.on_hover_cursor(CursorIcon::PointingHand).clicked()
}

/// The version of Heion and of its engine, at the foot of the rail.
fn version_card(
    ui: &mut Ui,
    palette: &Palette,
    nav: Rect,
    updates: &crate::updates::Snapshot,
    actions: &mut Vec<UiAction>,
) {
    let rect = Rect::from_min_max(
        pos2(nav.left(), nav.bottom() - 64.0),
        pos2(nav.right(), nav.bottom() - 8.0),
    );
    let card = builtin_card(palette);
    ui.painter()
        .rect_filled(rect, palette.corner(Tier::Card), card.fill);
    ui.painter().rect_stroke(
        rect,
        palette.corner(Tier::Card),
        Stroke::new(1.0, palette.border),
        StrokeKind::Inside,
    );
    let name = format!(
        "{} {}",
        heion_core::APP_NAME,
        crate::updates::installed_version()
    );
    ui.painter().text(
        pos2(rect.left() + 14.0, rect.top() + 18.0),
        Align2::LEFT_CENTER,
        name,
        FontId::proportional(12.5),
        palette.text,
    );
    ui.painter().text(
        pos2(rect.left() + 14.0, rect.top() + 37.0),
        Align2::LEFT_CENTER,
        concat!("Servo ", env!("HEION_SERVO_VERSION")),
        FontId::proportional(11.5),
        palette.text_muted,
    );
    // Check for updates from here. Where this build cannot update itself,
    // the button opens the release notes instead, which say how.
    let button =
        Rect::from_center_size(pos2(rect.right() - 24.0, rect.center().y), vec2(32.0, 32.0));
    let response = ui.interact(
        button,
        Id::unique("heion_version_card_update"),
        Sense::click(),
    );
    let checking = matches!(updates.status, crate::updates::Status::Checking);
    if checking {
        // Turn the arrows while the check runs.
        let t = ui.input(|input| input.time) as f32;
        let centre = button.center();
        let painter = ui.painter();
        painter.circle_stroke(
            centre,
            8.0,
            Stroke::new(1.6, palette.text_muted.gamma_multiply(0.3)),
        );
        let arc: Vec<_> = (0..=16)
            .map(|step| {
                let angle = t * 4.0 + step as f32 / 16.0 * std::f32::consts::FRAC_PI_2 * 1.5;
                centre + vec2(angle.cos(), angle.sin()) * 8.0
            })
            .collect();
        painter.add(Shape::line(arc, Stroke::new(1.8, palette.accent)));
        ui.ctx().request_repaint();
    } else {
        icons::paint_icon_button(ui, &response, Icon::Sync, 16.0, palette);
    }
    let label = if updates.can_check {
        tr("updates-check")
    } else {
        tr("updates-release-notes")
    };
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label));
    if crate::overlay_glass::tooltip(response, palette, label).clicked() && !checking {
        actions.push(if updates.can_check {
            UiAction::CheckForUpdates
        } else {
            UiAction::OpenUpdates
        });
    }
}

#[derive(Clone, Default)]
struct CardSearch {
    words: std::sync::Arc<[String]>,
    category: std::sync::Arc<str>,
    matches: usize,
}

fn settings_search_id() -> Id {
    Id::unique("settings_card_search")
}

fn draw_settings_cards(
    ui: &mut Ui,
    section: crate::state::SettingsSection,
    chrome: &mut ChromeContext,
    palette: &Palette,
    actions: &mut Vec<UiAction>,
) {
    use crate::state::SettingsSection;
    ui.push_id(section, |ui| match section {
        SettingsSection::General => settings_general(ui, chrome, palette, actions),
        SettingsSection::Appearance => settings_appearance(ui, chrome, palette, actions),
        SettingsSection::Sidebar => settings_sidebar(ui, chrome, palette, actions),
        SettingsSection::NewTab => settings_new_tab(ui, chrome, palette, actions),
        SettingsSection::Privacy => settings_privacy(ui, chrome, palette, actions),
        SettingsSection::History => settings_history(ui, chrome, palette, actions),
        SettingsSection::Downloads => settings_downloads(ui, chrome, palette, actions),
        SettingsSection::About => settings_about(ui, palette, chrome.updates, actions),
    });
}

fn settings_nav(
    ui: &mut Ui,
    section: crate::state::SettingsSection,
    selected: bool,
    wide: bool,
    palette: &Palette,
) -> bool {
    use crate::state::SettingsSection;
    let icon = match section {
        SettingsSection::General => Icon::Gear,
        SettingsSection::Appearance => Icon::Palette,
        SettingsSection::Sidebar => Icon::Sidebar,
        SettingsSection::NewTab => Icon::Apps,
        SettingsSection::Privacy => Icon::Lock,
        SettingsSection::History => Icon::History,
        SettingsSection::Downloads => Icon::Download,
        SettingsSection::About => Icon::Info,
    };
    let font = FontId::proportional(13.5);
    let ink = if selected {
        palette.text
    } else {
        palette.text_muted
    };
    let label = ui
        .painter()
        .layout_no_wrap(section.label().to_owned(), font.clone(), ink);
    let width = if wide {
        ui.available_width()
    } else {
        label.size().x + 45.0
    };
    let (row, response) = ui.allocate_exact_size(vec2(width, 34.0), Sense::click());
    let motion = palette.material.animation;
    let select_t = glass::ease_out(ui.ctx().animate_bool_with_time(
        response.id.with("selected"),
        selected,
        motion,
    ));
    let hover_t = glass::ease_out(ui.ctx().animate_bool_with_time(
        response.id.with("hovered"),
        response.hovered() && !selected,
        motion,
    ));
    if hover_t > 0.0 {
        ui.painter().rect_filled(
            row,
            palette.corner(Tier::Row),
            palette.surface_hover.gamma_multiply(hover_t),
        );
    }
    if select_t > 0.0 {
        // The chosen category is tinted with the accent and its icon takes
        // the accent, so the rail says where you are at a glance.
        ui.painter().rect_filled(
            row,
            palette.corner(Tier::Row),
            palette.accent.gamma_multiply(0.15 * select_t),
        );
        ui.painter().rect_filled(
            Rect::from_center_size(
                pos2(row.left() + 4.0, row.center().y),
                vec2(3.0, 16.0 * select_t),
            ),
            2,
            palette.accent.gamma_multiply(select_t),
        );
    }
    // The icon acts out its section: looping while the row is hovered, and
    // once, with a springy pop, as the row is chosen.
    let reduced = motion <= 0.0;
    let now = ui.input(|input| input.time);
    let (hover_for, chosen_for) = ui.ctx().data_mut(|data| {
        let hover_key = response.id.with("hover_since");
        let hover_since = if response.hovered() {
            *data.get_temp_mut_or_insert_with(hover_key, || now)
        } else {
            data.remove::<f64>(hover_key);
            now
        };
        let was_key = response.id.with("was_selected");
        let chosen_key = response.id.with("chosen_at");
        let was = data.get_temp::<bool>(was_key).unwrap_or(selected);
        if selected && !was {
            data.insert_temp(chosen_key, now);
        }
        data.insert_temp(was_key, selected);
        let chosen_at = data
            .get_temp::<f64>(chosen_key)
            .unwrap_or(f64::NEG_INFINITY);
        ((now - hover_since) as f32, (now - chosen_at) as f32)
    });
    let (offset, scale, angle) = if reduced {
        (Vec2::ZERO, 1.0, 0.0)
    } else {
        let (offset, scale, angle, busy) =
            icon_motion(section, response.hovered(), hover_for, chosen_for);
        if busy {
            ui.ctx().request_repaint();
        }
        (offset, scale, angle)
    };
    icons::draw_icon_turned(
        ui.painter(),
        pos2(row.left() + 16.0, row.center().y) + offset,
        15.0,
        icon,
        theme::mix(ink, palette.accent, select_t.max(hover_t * 0.5)),
        scale,
        angle,
    );
    crate::overlay_glass::row_label(
        ui,
        Rect::from_min_max(
            pos2(row.left() + 31.0, row.top()),
            pos2(row.right() - 8.0, row.bottom()),
        ),
        section.label(),
        font,
        ink,
    );
    if response.has_focus() {
        icons::paint_focus(ui, palette, row, Tier::Row);
    }
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::Role::Tab, true, selected, section.label())
    });
    response.on_hover_cursor(CursorIcon::PointingHand).clicked()
}

pub(super) fn builtin_search(
    ui: &mut Ui,
    palette: &Palette,
    id: &str,
    query: &mut String,
    label: &str,
) {
    let (field, _) = ui.allocate_exact_size(vec2(ui.available_width(), 34.0), Sense::hover());
    let surface = crate::overlay_glass::Surface::begin(ui);
    let role = crate::overlay_glass::Role::Field;
    let fill = palette.field_fill();
    ui.painter().rect_filled(
        field,
        role.radius(),
        fill.gamma_multiply(if surface.is_native() { 0.60 } else { 1.0 }),
    );
    // A light card on the light page needs an edge to read as a field.
    ui.painter().rect_stroke(
        field,
        role.radius(),
        Stroke::new(1.0_f32, palette.border),
        StrokeKind::Inside,
    );
    icons::draw_icon(
        ui.painter(),
        Rect::from_center_size(
            pos2(field.left() + 18.0, field.center().y),
            vec2(15.0, 15.0),
        ),
        Icon::Search,
        palette.text_muted,
    );
    let area = field
        .with_min_x(field.left() + 34.0)
        .with_max_x(field.right() - 34.0);
    let mut entry = ui.new_child(egui::UiBuilder::new().id_salt(id).max_rect(area));
    entry.style_mut().visuals.weak_text_color = Some(palette.text_muted);
    let search = entry.put(
        area,
        TextEdit::singleline(query)
            .font(FontId::proportional(13.5))
            .text_color(palette.text)
            .hint_text(label)
            .frame(Frame::NONE)
            .margin(Margin::ZERO)
            .min_size(area.size())
            .align(Align2::LEFT_CENTER)
            .desired_width(area.width()),
    );
    search.widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, label));
    let focused = search.has_focus();
    if focused && entry.input(|input| input.key_pressed(Key::Escape)) {
        query.clear();
    }
    if focused || !surface.is_native() {
        let stroke = if focused {
            ui.visuals().selection.stroke
        } else {
            Stroke::new(1.0, palette.border)
        };
        ui.painter()
            .rect_stroke(field, role.radius(), stroke, StrokeKind::Inside);
    }
    if !query.is_empty() {
        let rect = Rect::from_center_size(
            pos2(field.right() - 17.0, field.center().y),
            vec2(24.0, 24.0),
        );
        let clear = ui.interact(rect, entry.scope_id().with("clear"), Sense::click());
        icons::paint_icon_button(ui, &clear, Icon::Close, 12.0, palette);
        if crate::overlay_glass::tooltip(clear, palette, tr("settings-clear-search")).clicked() {
            query.clear();
            search.request_focus();
        }
    }
    surface.finish(ui, field, role);
}

/// A hairline between two rows of a card. Nothing is drawn above the first
/// row, so a card never opens on a line.
pub(super) fn row_divider(ui: &mut Ui, palette: &Palette) {
    if ui.min_rect().height() <= 0.5 {
        return;
    }
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
    ui.painter().hline(
        rect.x_range(),
        rect.center().y,
        Stroke::new(1.0, palette.border.gamma_multiply(0.75)),
    );
}

/// One row of a card: its name and, under that, what it does, with the
/// control on the right, set apart from the row above by a hairline.
pub(super) fn setting_row(
    ui: &mut Ui,
    palette: &Palette,
    title: &str,
    description: Option<&str>,
    control: impl FnOnce(&mut Ui),
) {
    row_divider(ui, palette);
    ui.add_space(3.0);
    // Sized to one control's height, so the controls centre on the row and
    // not on whatever is left of the page below it.
    ui.allocate_ui_with_layout(
        vec2(ui.available_width(), 30.0),
        egui::Layout::right_to_left(egui::Align::Center),
        |ui| {
            control(ui);
            ui.add_space(12.0);
            let description = description.filter(|text| !text.is_empty());
            // A lone title centres on the control; a title with a line under
            // it sits at the top, the pair centred as one block.
            let layout = if description.is_some() {
                egui::Layout::top_down(egui::Align::Min)
            } else {
                egui::Layout::left_to_right(egui::Align::Center)
            };
            ui.with_layout(layout, |ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                ui.label(RichText::new(title).size(13.5).color(palette.text));
                if let Some(description) = description {
                    ui.label(
                        RichText::new(description)
                            .size(12.0)
                            .color(palette.text_muted),
                    );
                }
            });
        },
    );
    ui.add_space(3.0);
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
    row_divider(ui, palette);
    widgets::toggle_row(ui, value, label, description, palette)
}

/// The muted line that goes under a control and says what it does.
/// A heading for a group of controls inside one card.
fn subhead(ui: &mut Ui, palette: &Palette, text: &str) {
    ui.label(RichText::new(text).size(13.0).strong().color(palette.text));
}

fn note(ui: &mut Ui, palette: &Palette, text: impl Into<String>) {
    ui.add_space(4.0);
    ui.label(
        RichText::new(text.into())
            .size(11.5)
            .color(palette.text_muted),
    );
}

/// A segmented control over a fixed set of variants. True when it moved.
fn choose<T: PartialEq + Copy>(
    ui: &mut Ui,
    palette: &Palette,
    value: &mut T,
    options: &[T],
    label: impl Fn(T) -> &'static str,
) -> bool {
    let labels: Vec<&str> = options.iter().map(|option| label(*option)).collect();
    let current = options
        .iter()
        .position(|option| option == value)
        .unwrap_or(0);
    match widgets::segmented(ui, current, &labels, palette) {
        Some(index) if options[index] != *value => {
            *value = options[index];
            true
        },
        _ => false,
    }
}

/// A labelled slider with its reading in the corner.
///
/// The reading is painted after the slider has run rather than before it: on a
/// drag the two are otherwise a frame apart, and a number trailing the handle
/// it belongs to is the kind of small wrongness nobody can name and everybody
/// sees. Same reserve-and-backfill the section cards use.
fn tuning(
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
            .layout_no_wrap(reading(*value), FontId::monospace(11.0), palette.accent);
    ui.painter().set(
        slot,
        Shape::galley(
            pos2(
                row.max.x - galley.size().x,
                row.center().y - galley.size().y * 0.5,
            ),
            galley,
            palette.accent,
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
    let filter = ui
        .ctx()
        .data(|data| data.get_temp::<CardSearch>(settings_search_id()));
    let visible = match filter {
        None => true,
        Some(mut filter) => {
            let title = title.to_lowercase();
            // A word can name the card, its category, or anything written in
            // it: an option, a choice, or a note. Words the heading and the
            // category already cover never need the card drawn to look.
            let heading = |word: &String| title.contains(word) || filter.category.contains(word);
            let visible = filter.words.iter().all(heading) || {
                let contents = card_text(ui, title.as_str(), &mut add_contents);
                filter
                    .words
                    .iter()
                    .all(|word| heading(word) || contents.contains(word.as_str()))
            };
            if visible {
                filter.matches += 1;
                ui.ctx()
                    .data_mut(|data| data.insert_temp(settings_search_id(), filter));
            }
            visible
        },
    };
    if !visible {
        return;
    }

    // A heading above a grouped card: the card holds the controls, the
    // heading names the group, large enough to find the group by.
    ui.add_space(2.0);
    ui.horizontal(|ui| {
        ui.add_space(2.0);
        if danger {
            let (dot, _) = ui.allocate_exact_size(vec2(10.0, 18.0), Sense::hover());
            ui.painter()
                .circle_filled(dot.center(), 4.0, palette.danger);
            ui.add_space(2.0);
        }
        ui.label(RichText::new(title).size(16.5).strong().color(palette.text));
    });
    ui.add_space(8.0);
    let mut card = builtin_card(palette);
    if danger {
        card = card
            .fill(theme::mix(card.fill, palette.danger, 0.06))
            .stroke(Stroke::new(1.0, palette.danger.gamma_multiply(0.35)));
    }
    card.show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.spacing_mut().item_spacing.y = 6.0;
        ui.push_id(title, add_contents);
    });
    ui.add_space(22.0);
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
    add_contents(&mut probe);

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
