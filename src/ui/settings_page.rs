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

/// "Save as a preset…", and the field it opens.
///
/// The five presets are constants and stay constants — they are the ones the
/// study argues for. This is the other half of the answer to "a theme is a
/// Rust constant": not only is every value settable, an arrangement somebody
/// tuned can be put somewhere and come back.
#[cfg(windows)]
fn save_as_preset(
    ui: &mut Ui,
    chrome: &mut ChromeContext,
    palette: &Palette,
    actions: &mut Vec<UiAction>,
) {
    let open_id = Id::unique("heion_preset_naming");
    let draft_id = Id::unique("heion_preset_name");
    if ghost_button(ui, palette, Icon::Plus, tr("settings-save-as-a-preset")).clicked() {
        let open = ui.ctx().data(|data| data.get_temp::<bool>(open_id)) == Some(true);
        ui.ctx().data_mut(|data| data.insert_temp(open_id, !open));
    }
    if ui.ctx().data(|data| data.get_temp::<bool>(open_id)) != Some(true) {
        return;
    }
    let existing = ui.ctx().data(|data| data.get_temp::<String>(draft_id));
    // Only on the frame it opens. Asking every frame would mean the field
    // snatching focus back the moment anybody clicked away from it, which is a
    // text box holding the page hostage over a name it does not need.
    let opening = existing.is_none();
    let mut name = existing.unwrap_or_default();
    let field = crate::overlay_glass::text_field(
        ui,
        TextEdit::singleline(&mut name)
            .font(FontId::proportional(12.5))
            .hint_text(RichText::new(tr("settings-name-it")).color(palette.text_muted))
            .desired_width(150.0),
    )
    .response;
    if opening {
        field.request_focus();
    }
    let entered = field.lost_focus() && ui.input(|input| input.key_pressed(Key::Enter));
    if entered && !name.trim().is_empty() {
        let mut appearance = chrome.settings.appearance;
        // A saved arrangement is the reader's own by definition. Carrying a
        // preset tag into one would have it claim to be a preset it is only
        // descended from.
        appearance.customised();
        chrome.settings.saved.push(crate::settings::Saved {
            name: name.trim().to_owned(),
            appearance,
        });
        actions.push(UiAction::SettingsChanged);
        ui.ctx().data_mut(|data| {
            data.insert_temp(open_id, false);
            // Removed rather than blanked, so reopening the field is an
            // opening again and takes focus.
            data.remove_temp::<String>(draft_id);
        });
    } else {
        ui.ctx().data_mut(|data| data.insert_temp(draft_id, name));
    }
}

/// A pill button in the preset row.
///
/// Not `widgets::segmented`: five names of unequal length in equal slots reads
/// as a table of contents rather than as five things to press, and the row has
/// to wrap on a narrow window.
#[cfg(windows)]
fn preset_button(ui: &mut Ui, palette: &Palette, label: &str, selected: bool) -> egui::Response {
    widgets::label_button(ui, palette, label, 30.0, 26.0, selected)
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

/// A ghost button in the "This arrangement" row.
#[cfg(windows)]
fn ghost_button(ui: &mut Ui, palette: &Palette, icon: Icon, label: &str) -> egui::Response {
    let text =
        ui.painter()
            .layout_no_wrap(label.to_owned(), FontId::proportional(12.0), palette.text);
    let (rect, response) = ui.allocate_exact_size(vec2(text.size().x + 44.0, 30.0), Sense::click());
    let hover = glass::ease_out(ui.ctx().animate_bool_with_time(
        response.id,
        response.hovered(),
        0.12,
    ));
    ui.painter().rect_stroke(
        rect,
        CornerRadius::same(palette.radius(Tier::Row)),
        Stroke::new(1.0_f32, palette.border),
        egui::StrokeKind::Inside,
    );
    if hover > 0.0 {
        ui.painter().rect_filled(
            rect,
            CornerRadius::same(palette.radius(Tier::Row)),
            palette.surface_hover.gamma_multiply(hover * 0.7),
        );
    }
    icons::draw_icon(
        ui.painter(),
        Rect::from_center_size(pos2(rect.min.x + 17.0, rect.center().y), vec2(13.0, 13.0)),
        icon,
        palette.text_muted,
    );
    ui.painter().galley(
        pos2(rect.min.x + 30.0, rect.center().y - text.size().y * 0.5),
        text,
        palette.text,
    );
    response.on_hover_cursor(CursorIcon::PointingHand)
}

/// The specimen that sits pinned under the Appearance title.
///
/// Blur, fill, sheen and the edge are invisible on a page made of settings
/// rows — you need a card, a menu and something to type into, side by side, to
/// judge any of them. It is the real material rather than a picture of one:
/// every surface below goes through `glass::shapes` with the palette the
/// chrome itself is being drawn with, so it is wrong exactly when the chrome
/// is wrong.
pub(crate) fn appearance_specimen(ui: &Ui, palette: &Palette, rect: Rect) {
    let painter = ui.painter().with_clip_rect(rect);
    // The specimen is a picture of a *window*, so its outer corner is the
    // window's — the platform's, where the platform has one. It is therefore
    // the one corner on this page that does not move with the corner scale,
    // which is exactly true of the real window as well.
    //
    // It is drawn against the arrangement rather than the layout: a reader
    // looking at this while in full-page mode is being shown what the seam
    // setting does, not where their window happens to be.
    let framed = palette.filling_window(false);
    let palette = &framed;
    let radius = theme::window_radius(palette) as u8;
    // A stand-in for a wallpaper: the accent going one way and the chrome the
    // other, so there is something behind the glass worth seeing through it.
    //
    // Twenty-four vertical bands, and only the two on the ends have corners.
    // They used to be square to a band, painted over a rounded ground and
    // followed by `rect_filled(rect, corner, Color32::TRANSPARENT)` — which
    // draws nothing at all, transparent fill being no pixels. So the specimen
    // was a rectangle with rounded furniture inside it, and every inner
    // surface's corner had the ground's square one showing beside it.
    const BANDS: usize = 24;
    for step in 0..BANDS {
        // The band's own span, and separately how far through the gradient it
        // is. Running one number for both is what left the right-hand corners
        // square: at `t = step / (BANDS - 1)` the last band starts exactly at
        // the right edge and is drawn entirely outside the specimen, so the
        // band that actually paints that edge — the one before it — carried no
        // corners at all.
        let from = step as f32 / BANDS as f32;
        let to = (step + 1) as f32 / BANDS as f32;
        let band = Rect::from_min_max(
            pos2(rect.min.x + rect.width() * from, rect.min.y),
            pos2(rect.min.x + rect.width() * to, rect.max.y),
        );
        let last = step + 1 == BANDS;
        let ends = CornerRadius {
            nw: if step == 0 { radius } else { 0 },
            sw: if step == 0 { radius } else { 0 },
            ne: if last { radius } else { 0 },
            se: if last { radius } else { 0 },
        };
        let shade = step as f32 / (BANDS - 1) as f32;
        painter.rect_filled(
            band,
            ends,
            theme::mix(
                theme::mix(palette.bg, palette.accent, 0.55),
                theme::mix(palette.bg, theme::workspace_color(2), 0.45),
                shade,
            )
            .gamma_multiply(0.9),
        );
    }

    let seam = palette.appearance.seam;
    let gap = theme::content_margin(palette) * 0.6;
    let chrome_width = 104.0;
    let chrome = Rect::from_min_max(rect.min, pos2(rect.min.x + chrome_width, rect.max.y));
    // The chrome's own tint, laid on the same ground the page is on — which is
    // the whole of what the seam setting decides.
    painter.rect_filled(
        chrome,
        CornerRadius {
            nw: radius,
            sw: radius,
            ne: 0,
            se: 0,
        },
        palette.bg.gamma_multiply(if seam.chrome_floats() {
            palette.chrome_tint().max(0.42)
        } else {
            1.0
        }),
    );

    let page = Rect::from_min_max(
        pos2(
            chrome.max.x + if seam.closes_gap() { 0.0 } else { gap },
            rect.min.y + gap,
        ),
        pos2(rect.max.x - gap, rect.max.y - gap),
    );
    if seam.page_paints_base() {
        // The same rule `theme::content_corners` states for the real page: an
        // inset card rounds on all four at the panel's radius; one flush with
        // the window rounds only where it touches the window, and squares off
        // against the chrome beside it.
        let page_corner = if seam.closes_gap() {
            CornerRadius {
                nw: 0,
                sw: 0,
                ne: radius,
                se: radius,
            }
        } else {
            CornerRadius::same(palette.radius(Tier::Panel))
        };
        painter.rect_filled(page, page_corner, theme::page_base(palette));
    }

    // Left: the chrome. Mini traffic lights, a pill, a lit tab, two rows.
    let mut y = rect.min.y + 10.0;
    for (index, colour) in [
        Color32::from_rgb(255, 95, 87),
        Color32::from_rgb(254, 188, 46),
        Color32::from_rgb(40, 200, 64),
    ]
    .into_iter()
    .enumerate()
    {
        painter.circle_filled(
            pos2(chrome.min.x + 12.0 + index as f32 * 11.0, y + 3.5),
            3.5,
            colour,
        );
    }
    y += 18.0;
    let inset = |top: f32, height: f32| {
        Rect::from_min_max(
            pos2(chrome.min.x + 7.0, top),
            pos2(chrome.max.x - 7.0, top + height),
        )
    };
    glass::paint(
        &painter,
        inset(y, 19.0),
        palette,
        Glass::of(Surface::Input).no_shadow(),
    );
    painter.text(
        pos2(chrome.min.x + 13.0, y + 9.5),
        Align2::LEFT_CENTER,
        "heion://newtab",
        FontId::proportional(8.0),
        palette.text_muted,
    );
    y += 24.0;
    glass::paint(
        &painter,
        inset(y, 19.0),
        palette,
        Glass::tier(Tier::Row)
            .tint(palette.active)
            .glow(palette.appearance.glow)
            .no_shadow(),
    );
    painter.text(
        pos2(chrome.min.x + 13.0, y + 9.5),
        Align2::LEFT_CENTER,
        tr("settings-servo-aims-to"),
        FontId::proportional(8.0),
        palette.text,
    );
    for label in [tr("common-settings"), tr("common-new-tab")] {
        y += 21.0;
        painter.text(
            pos2(chrome.min.x + 13.0, y + 8.5),
            Align2::LEFT_CENTER,
            label,
            FontId::proportional(8.0),
            palette.text_muted,
        );
    }

    // Right: the page. A card and something to type into, which between them
    // show every value the sliders move.
    let ink = palette.over(page);
    let card = Rect::from_min_max(
        pos2(page.min.x + 16.0, page.center().y - 34.0),
        pos2(page.max.x - 16.0, page.center().y + 4.0),
    );
    glass::paint(&painter, card, &ink, Glass::of(Surface::Card));
    painter.text(
        pos2(card.min.x + 11.0, card.center().y),
        Align2::LEFT_CENTER,
        tr("common-most-visited"),
        FontId::proportional(9.0),
        ink.text_muted,
    );
    let field = Rect::from_min_max(
        pos2(page.min.x + 16.0, page.center().y + 14.0),
        pos2(page.max.x - 16.0, page.center().y + 40.0),
    );
    glass::paint(&painter, field, &ink, Glass::of(Surface::Input));
    painter.text(
        pos2(field.min.x + 11.0, field.center().y),
        Align2::LEFT_CENTER,
        tr("common-search-hint"),
        FontId::proportional(9.0),
        ink.text_muted,
    );

    painter.text(
        pos2(rect.max.x - 9.0, rect.max.y - 8.0),
        Align2::RIGHT_BOTTOM,
        palette.appearance.preset_label().to_uppercase(),
        FontId::monospace(9.0),
        ink.text_muted,
    );
}

pub(crate) fn settings_appearance(
    ui: &mut Ui,
    chrome: &mut ChromeContext,
    palette: &Palette,
    actions: &mut Vec<UiAction>,
) {
    // Every control below writes one field of the arrangement, and the moment
    // any of them moves, the row of presets at the top is naming something
    // that is no longer true. Rather than have twenty call sites remember to
    // say so, the page is compared against what it started the frame as.
    #[cfg(windows)]
    let (opened_as, mut chose_preset) = (chrome.settings.appearance, false);

    #[cfg(windows)]
    settings_section(ui, palette, tr("settings-preset"), |ui| {
        ui.horizontal_wrapped(|ui| {
            for preset in theme::Preset::ALL {
                let selected = chrome.settings.appearance.preset == Some(preset);
                if preset_button(ui, palette, preset.label(), selected).clicked() && !selected {
                    chrome.settings.appearance = preset.appearance();
                    chose_preset = true;
                    actions.push(UiAction::SettingsChanged);
                }
            }
        });
        // The reader's own, after the five. Each carries its own way of being
        // thrown away, because a list that can only grow is a list that stops
        // being used.
        if !chrome.settings.saved.is_empty() {
            ui.add_space(8.0);
            let mut remove = None;
            let mut apply = None;
            ui.horizontal_wrapped(|ui| {
                for (index, saved) in chrome.settings.saved.iter().enumerate() {
                    let selected = chrome.settings.appearance.same_look(&saved.appearance);
                    let response = preset_button(ui, palette, &saved.name, selected);
                    if response.clicked() && !selected {
                        apply = Some(saved.appearance);
                    }
                    if response.secondary_clicked() {
                        remove = Some(index);
                    }
                    response.on_hover_text(tr("settings-right-click-to-forget-this-one"));
                }
            });
            if let Some(appearance) = apply {
                chrome.settings.appearance = appearance;
                chose_preset = true;
                actions.push(UiAction::SettingsChanged);
            }
            if let Some(index) = remove {
                chrome.settings.saved.remove(index);
                actions.push(UiAction::SettingsChanged);
            }
        }
        note(
            ui,
            palette,
            match chrome.settings.appearance.preset {
                Some(preset) => preset.note(),
                None => tr("settings-custom-every-value-below-is-yours-pick"),
            },
        );
    });

    settings_section(ui, palette, tr("common-theme"), |ui| {
        if choose(
            ui,
            palette,
            &mut chrome.settings.theme,
            &ThemeMode::ALL,
            |mode| mode.label(),
        ) {
            actions.push(UiAction::SettingsChanged);
        }
        note(
            ui,
            palette,
            tr("settings-auto-follows-the-system-appearance-and-day"),
        );
        ui.add_space(12.0);
        subhead(ui, palette, tr("settings-base-colour"));
        ui.add_space(4.0);
        let families = ground_families(palette, chrome.settings.appearance.ground);
        let card = ground_card_width(ui.available_width(), families.len(), 10.0);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(10.0, 10.0);
            for family in &families {
                let selected = family.holds(chrome.settings.appearance.ground);
                let response = ground_card(
                    ui,
                    palette,
                    &chrome.settings.appearance,
                    family.shown,
                    family.label,
                    selected,
                    card,
                );
                if response.clicked() && !selected {
                    chrome.settings.appearance.ground = family.shown;
                    actions.push(UiAction::SettingsChanged);
                }
            }
        });
        if let Some(ground) = ground_variants(
            ui,
            palette,
            &families,
            chrome.settings.appearance.ground,
            false,
        ) {
            chrome.settings.appearance.ground = ground;
            actions.push(UiAction::SettingsChanged);
        }
        note(ui, palette, tr("settings-base-colour-note"));
        #[cfg(target_os = "macos")]
        {
            ui.add_space(12.0);
            subhead(ui, palette, tr("common-liquid-glass"));
            note(ui, palette, tr("settings-liquid-glass-native"));
            ui.add_space(6.0);
            if ui.button(tr("settings-open-macos-appearance")).clicked() {
                actions.push(UiAction::OpenSystemAppearance);
            }
        }
    });

    settings_section(ui, palette, tr("settings-accent-colour"), |ui| {
        accent_swatches(ui, chrome, palette, actions);

        // The desktop's own accent, where the desktop has one: GNOME and
        // Plasma both publish it through the portal.
        if theme::system_accent().is_some() && !chrome.settings.appearance.workspace_accent {
            ui.add_space(10.0);
            let mut follow = chrome.settings.accent == AccentColor::System;
            if switch(ui, &mut follow, tr("theme-system-accent"), None, palette) {
                chrome.settings.accent = if follow {
                    AccentColor::System
                } else {
                    let [r, g, b] = AccentColor::System.rgb(palette.dark);
                    AccentColor::Custom(r, g, b)
                };
                actions.push(UiAction::SettingsChanged);
            }
        }

        ui.add_space(10.0);
        if switch(
            ui,
            &mut chrome.settings.appearance.workspace_accent,
            tr("settings-take-the-accent-from-the-active-workspace"),
            Some(tr("settings-the-workspace-s-own-colour-instead-of")),
            palette,
        ) {
            actions.push(UiAction::SettingsChanged);
        }

        ui.add_space(10.0);
        let candy = &mut chrome.settings.appearance.candy;
        if tuning(
            ui,
            palette,
            tr("settings-accent-strength-in-the-chrome"),
            candy,
            0.0..=MAX_ACCENT_STRENGTH,
            |value| format!("{:.0}%", value * 100.0),
        )
        .settled
        {
            actions.push(UiAction::SettingsChanged);
        }
        note(ui, palette, tr("settings-accent-strength-help"));
    });

    #[cfg(windows)]
    settings_section(ui, palette, tr("settings-material"), |ui| {
        if choose(
            ui,
            palette,
            &mut chrome.settings.appearance.translucency,
            &theme::Translucency::ALL,
            heion_core::theme::Translucency::label,
        ) {
            actions.push(UiAction::SettingsChanged);
        }
        // On Windows every material is Heion's own, and the notes say so.
        let material_note = chrome.settings.appearance.translucency.note();
        note(ui, palette, material_note);
        if chrome.settings.appearance.frost_is_capped() {
            note(
                ui,
                palette,
                tr("settings-this-arrangement-s-fill-is-opaque-so"),
            );
        }

        ui.add_space(10.0);
        if tuning(
            ui,
            palette,
            tr("settings-blur"),
            &mut chrome.settings.appearance.blur,
            0.0..=30.0,
            |value| format!("{value:.1}px"),
        )
        .settled
        {
            actions.push(UiAction::SettingsChanged);
        }
        note(
            ui,
            palette,
            tr("settings-controls-the-blur-of-heion-s-frosted"),
        );

        ui.add_space(10.0);
        if tuning(
            ui,
            palette,
            tr("settings-fill"),
            &mut chrome.settings.appearance.fill,
            0.2..=1.0,
            |value| format!("{value:.2}"),
        )
        .settled
        {
            actions.push(UiAction::SettingsChanged);
        }
        note(ui, palette, tr("settings-a-card-s-own-alpha-a-menu"));

        ui.add_space(10.0);
        if tuning(
            ui,
            palette,
            tr("settings-sheen"),
            &mut chrome.settings.appearance.sheen,
            0.0..=60.0,
            |value| format!("{value:.0}/255"),
        )
        .settled
        {
            actions.push(UiAction::SettingsChanged);
        }
        note(ui, palette, tr("settings-white-laid-over-the-fill-out-of"));

        ui.add_space(12.0);
        subhead(ui, palette, tr("settings-edge"));
        if choose(
            ui,
            palette,
            &mut chrome.settings.appearance.edge,
            &theme::Edge::ALL,
            heion_core::theme::Edge::label,
        ) {
            actions.push(UiAction::SettingsChanged);
        }
        note(ui, palette, chrome.settings.appearance.edge.note());

        ui.add_space(10.0);
        if tuning(
            ui,
            palette,
            tr("settings-corner-scale"),
            &mut chrome.settings.appearance.corners,
            0.0..=2.0,
            |value| {
                if value <= 0.02 {
                    "square".to_owned()
                } else {
                    format!("×{value:.2}")
                }
            },
        )
        .settled
        {
            actions.push(UiAction::SettingsChanged);
        }
        note(
            ui,
            palette,
            tr("settings-multiplies-the-whole-ladder-at-once-2"),
        );

        ui.add_space(10.0);
        if tuning(
            ui,
            palette,
            tr("settings-glow-on-the-focused-surface"),
            &mut chrome.settings.appearance.glow,
            0.0..=1.0,
            |value| format!("{value:.2}"),
        )
        .settled
        {
            actions.push(UiAction::SettingsChanged);
        }
        note(ui, palette, tr("settings-the-accent-as-a-lamp-inside-the"));
    });

    settings_section(ui, palette, tr("settings-motion"), |ui| {
        if tuning(
            ui,
            palette,
            tr("settings-settle-time"),
            &mut chrome.settings.appearance.motion,
            0.0..=0.4,
            |value| format!("{value:.2}s"),
        )
        .settled
        {
            actions.push(UiAction::SettingsChanged);
        }
        let motion = chrome.settings.appearance.motion;
        note(
            ui,
            palette,
            if motion <= 0.001 {
                tr("settings-off-nothing-animates-what-reduce-motion-should")
            } else if motion < 0.1 {
                tr("settings-under-a-tenth-of-a-second-reads")
            } else if motion > 0.3 {
                tr("settings-slow-enough-to-notice-you-are-waiting")
            } else {
                tr("settings-what-shipped-is-0-14-hovers-selections")
            },
        );
    });

    #[cfg(windows)]
    settings_section(ui, palette, tr("settings-this-arrangement"), |ui| {
        ui.horizontal_wrapped(|ui| {
            if ghost_button(ui, palette, Icon::Reset, tr("settings-reset-to-heion")).clicked() {
                chrome.settings.appearance = theme::Appearance::classic();
                chose_preset = true;
                actions.push(UiAction::SettingsChanged);
            }
            if ghost_button(ui, palette, Icon::Copy, tr("settings-copy-as-a-material")).clicked() {
                ui.ctx()
                    .copy_text(chrome.settings.appearance.material().as_rust());
            }
            if ghost_button(
                ui,
                palette,
                Icon::FileArrowDown,
                tr("settings-copy-as-json"),
            )
            .clicked()
            {
                ui.ctx().copy_text(chrome.settings.appearance.as_json());
            }
            save_as_preset(ui, chrome, palette, actions);
        });
        note(ui, palette, tr("settings-a-theme-used-to-be-a-rust"));
    });

    #[cfg(windows)]
    if !chose_preset && chrome.settings.appearance != opened_as {
        chrome.settings.appearance.customised();
    }
}

/// The row of accent swatches: the reader's own first, then the presets.
///
/// Lifted out of the section that used to hold it so the Accent section can
/// also carry the workspace switch and the strength slider without becoming a
/// hundred lines of closure.
/// Every ground on offer: one tinted with the accent in force, then the
/// named ones.
pub(super) fn grounds(palette: &Palette) -> Vec<(theme::Ground, &'static str)> {
    std::iter::once((theme::Ground::tinted(palette.accent), tr("ground-tinted")))
        .chain(
            theme::Ground::NAMED
                .into_iter()
                .map(|(ground, message)| (ground, tr(message))),
        )
        .collect()
}

/// One of the five base colours on offer, with the shades it stands for.
pub(super) struct GroundFamily {
    /// What its card shows: the chosen shade when it is one of these,
    /// otherwise the family's own.
    pub shown: theme::Ground,
    /// The name of what is shown.
    pub label: &'static str,
    /// Every shade in the family, its own first.
    pub variants: Vec<(theme::Ground, &'static str)>,
}

impl GroundFamily {
    pub fn holds(&self, ground: theme::Ground) -> bool {
        self.variants.iter().any(|(each, _)| *each == ground)
    }
}

/// The five base colours: tinted with the accent, then four named families
/// whose other shades are offered only once the family is chosen.
pub(super) fn ground_families(palette: &Palette, current: theme::Ground) -> Vec<GroundFamily> {
    std::iter::once(vec![(
        theme::Ground::tinted(palette.accent),
        tr("ground-tinted"),
    )])
    .chain(theme::Ground::FAMILIES.iter().map(|family| {
        family
            .iter()
            .map(|(ground, message)| (*ground, tr(message)))
            .collect()
    }))
    .map(|variants: Vec<(theme::Ground, &'static str)>| {
        let (shown, label) = variants
            .iter()
            .copied()
            .find(|(ground, _)| *ground == current)
            .unwrap_or(variants[0]);
        GroundFamily {
            shown,
            label,
            variants,
        }
    })
    .collect()
}

/// The widest a base colour card is.
const GROUND_CARD: f32 = 124.0;
/// The narrowest, below which a row of five wraps instead.
const GROUND_CARD_MIN: f32 = 92.0;

/// How wide each of `count` base colour cards is to fit in `available`
/// points with `gap` between them.
pub(super) fn ground_card_width(available: f32, count: usize, gap: f32) -> f32 {
    let count = count.max(1) as f32;
    ((available - gap * (count - 1.0)) / count).clamp(GROUND_CARD_MIN, GROUND_CARD)
}

/// The shades of the chosen family, as the same tab slider the theme uses,
/// under the cards. Nothing is drawn for a family of one. `centred` sizes the
/// slider to its options and centres it, for setup; otherwise it spans the
/// card. Returns the shade picked this frame.
pub(super) fn ground_variants(
    ui: &mut Ui,
    palette: &Palette,
    families: &[GroundFamily],
    current: theme::Ground,
    centred: bool,
) -> Option<theme::Ground> {
    let family = families
        .iter()
        .find(|family| family.holds(current) && family.variants.len() > 1)?;
    let labels: Vec<&str> = family.variants.iter().map(|(_, label)| *label).collect();
    let selected = family
        .variants
        .iter()
        .position(|(ground, _)| *ground == current)
        .unwrap_or(0);
    ui.add_space(8.0);
    let width = if centred {
        (labels.len() as f32 * 120.0).min(ui.available_width())
    } else {
        ui.available_width()
    };
    let layout = if centred {
        egui::Layout::top_down(egui::Align::Center)
    } else {
        egui::Layout::top_down(egui::Align::Min)
    };
    let picked = ui
        .allocate_ui_with_layout(vec2(width, 0.0), layout, |ui| {
            ui.label(
                RichText::new(tr("settings-base-colour-shade"))
                    .size(12.0)
                    .color(palette.text_muted),
            );
            ui.add_space(4.0);
            widgets::segmented(ui, selected, &labels, palette)
        })
        .inner?;
    (picked != selected).then(|| family.variants[picked].0)
}

/// A base colour to choose, shown as a small window in it, light half and
/// dark half: the ground, a surface on it and the accent, each resolved the
/// way the browser would resolve them, then its name.
pub(super) fn ground_card(
    ui: &mut Ui,
    palette: &Palette,
    appearance: &theme::Appearance,
    ground: theme::Ground,
    label: &str,
    selected: bool,
    width: f32,
) -> egui::Response {
    let size = vec2(width, 96.0);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    let animation = palette.material.animation;
    let lit = glass::ease_out(ui.ctx().animate_bool_with_time(
        response.id.with("selected"),
        selected,
        animation,
    ));
    let hover = glass::ease_out(ui.ctx().animate_bool_with_time(
        response.id.with("hover"),
        response.hovered(),
        animation.min(0.14),
    ));
    let rect = rect.translate(vec2(0.0, -3.0 * hover.max(lit)));
    let corner = palette.corner(Tier::Card);
    let painter = ui.painter();
    painter.rect_filled(
        rect,
        corner,
        palette.surface_hover.gamma_multiply(0.35 + 0.5 * hover),
    );
    painter.rect_stroke(
        rect,
        corner,
        Stroke::new(1.0 + lit, theme::mix(palette.border, palette.accent, lit)),
        StrokeKind::Inside,
    );

    let accent = AccentColor::Custom(palette.accent.r(), palette.accent.g(), palette.accent.b());
    let with = theme::Appearance {
        ground,
        ..*appearance
    };
    let preview = Rect::from_min_size(rect.min + vec2(8.0, 8.0), vec2(size.x - 16.0, 56.0));
    let clip = painter.with_clip_rect(preview);
    for (half, dark) in [(0.0, false), (1.0, true)] {
        let mode = if dark {
            ThemeMode::Dark
        } else {
            ThemeMode::Light
        };
        let shown = theme::resolve(mode, dark, accent, &with);
        let side = Rect::from_min_size(
            pos2(preview.min.x + half * preview.width() * 0.5, preview.min.y),
            vec2(preview.width() * 0.5, preview.height()),
        );
        let radius = CornerRadius {
            nw: if dark { 0 } else { 6 },
            sw: if dark { 0 } else { 6 },
            ne: if dark { 6 } else { 0 },
            se: if dark { 6 } else { 0 },
        };
        clip.rect_filled(side, radius, shown.bg);
        // A surface on the ground, and the accent marking a row on it.
        let surface =
            Rect::from_min_size(side.min + vec2(6.0, 8.0), vec2(side.width() - 12.0, 40.0));
        clip.rect_filled(surface, CornerRadius::same(4), shown.surface);
        clip.rect_filled(
            Rect::from_min_size(
                surface.min + vec2(5.0, 7.0),
                vec2(surface.width() - 10.0, 7.0),
            ),
            CornerRadius::same(3),
            shown.active,
        );
        for row in 0..2 {
            clip.rect_filled(
                Rect::from_min_size(
                    surface.min + vec2(5.0, 19.0 + row as f32 * 9.0),
                    vec2((surface.width() - 10.0) * (0.8 - 0.25 * row as f32), 4.0),
                ),
                CornerRadius::same(2),
                shown.text_muted.gamma_multiply(0.5),
            );
        }
    }
    painter.rect_stroke(
        preview,
        CornerRadius::same(6),
        Stroke::new(1.0_f32, palette.border),
        StrokeKind::Inside,
    );
    painter.text(
        pos2(rect.center().x, rect.max.y - 16.0),
        Align2::CENTER_CENTER,
        label,
        FontId::proportional(12.0),
        palette.text,
    );
    let response = response.on_hover_cursor(CursorIcon::PointingHand);
    response
        .widget_info(|| egui::WidgetInfo::selected(egui::Role::RadioButton, true, selected, label));
    response
}

/// The accent in force, chosen the way setup chooses it: an intensity —
/// deep, classic or soft — then ten hues in it, with a mixer for anything
/// else.
///
/// While the accent follows the active Space, this is that Space's colour,
/// so what is picked here is what the window turns; otherwise it is the one
/// accent every Space shares.
fn accent_swatches(
    ui: &mut Ui,
    chrome: &mut ChromeContext,
    palette: &Palette,
    actions: &mut Vec<UiAction>,
) {
    // The colour as chosen, not as the palette adjusts it for light or dark,
    // so the picker finds it among its own.
    let current = if chrome.settings.appearance.workspace_accent {
        let active = chrome.browser.active_workspace;
        chrome
            .browser
            .space_colour(active, chrome.settings.space_colour)
    } else {
        let [r, g, b] = chrome.settings.accent.rgb(palette.dark);
        egui::Color32::from_rgb(r, g, b)
    };
    let width = ui.available_width();
    let mut picked = super::setup::tone_picker(
        ui,
        palette,
        current,
        width,
        Id::unique("heion_settings_tone"),
        true,
    );

    ui.add_space(8.0);
    ui.horizontal(|ui| {
        let (rect, response) = ui.allocate_exact_size(vec2(26.0, 26.0), Sense::click());
        let centre = rect.center();
        ui.painter().circle_filled(centre, 11.0, current);
        ui.painter()
            .circle_stroke(centre, 11.0, Stroke::new(1.5_f32, palette.bg));
        icons::draw_icon(
            ui.painter(),
            Rect::from_center_size(centre, vec2(11.0, 11.0)),
            Icon::Pencil,
            if color_is_light(current) {
                egui::Color32::from_black_alpha(150)
            } else {
                egui::Color32::from_white_alpha(200)
            },
        );
        let response = response
            .on_hover_cursor(CursorIcon::PointingHand)
            .on_hover_text(tr("settings-mix-your-own"));
        response.widget_info(|| {
            egui::WidgetInfo::labeled(egui::Role::Button, true, tr("settings-mix-your-own"))
        });
        ui.label(
            RichText::new(tr("settings-mix-your-own"))
                .size(12.0)
                .color(palette.text_muted),
        );
        let popup = egui::Popup::from_toggle_button_response(&response)
            .gap(6.0)
            .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside);
        crate::overlay_glass::popup(popup, ui.ctx(), |ui| {
            ui.spacing_mut().slider_width = 232.0;
            let mut colour = current;
            if egui::color_picker::color_picker_color32(
                ui,
                &mut colour,
                egui::color_picker::Alpha::Opaque,
            ) {
                picked = Some(colour);
            }
            if ui.button(tr("common-done")).clicked() {
                ui.close();
            }
        });
    });

    let Some(colour) = picked else {
        return;
    };
    let rgb = [colour.r(), colour.g(), colour.b()];
    // A ground tinted with the old accent keeps up with the new one.
    if chrome.settings.appearance.ground == theme::Ground::tinted(palette.accent) {
        chrome.settings.appearance.ground = theme::Ground::tinted(colour);
    }
    if chrome.settings.appearance.workspace_accent {
        let active = chrome.browser.active_workspace;
        actions.push(UiAction::SetSpaceColour(active, Some(rgb)));
    } else {
        chrome.settings.accent = AccentColor::Custom(rgb[0], rgb[1], rgb[2]);
    }
    actions.push(UiAction::SettingsChanged);
}

pub(crate) fn settings_general(
    ui: &mut Ui,
    chrome: &mut ChromeContext,
    palette: &Palette,
    actions: &mut Vec<UiAction>,
) {
    sync_placeholder(ui, palette);
    profile_settings(ui, palette, chrome.wallpaper.can_generate(), actions);

    settings_section(ui, palette, tr("settings-language"), |ui| {
        language_picker(ui, chrome.settings, actions);
        note(ui, palette, tr("language-fallback"));
    });

    settings_section(ui, palette, tr("settings-startup"), |ui| {
        ui.label(
            RichText::new(tr("settings-homepage"))
                .size(12.0)
                .color(palette.text_muted),
        );
        let response = crate::overlay_glass::text_field(
            ui,
            TextEdit::singleline(&mut chrome.settings.homepage)
                .font(FontId::proportional(13.0))
                .desired_width(f32::INFINITY),
        )
        .response;
        if response.lost_focus() {
            actions.push(UiAction::SettingsChanged);
        }
    });

    settings_section(ui, palette, tr("common-search"), |ui| {
        setting_row(ui, palette, tr("settings-search-engine"), None, |ui| {
            egui::ComboBox::from_id_salt("search_engine")
                .selected_text(chrome.settings.search_engine.label())
                .width(170.0)
                .show_glass(ui, |ui| {
                    for engine in SearchEngine::ALL {
                        if ui
                            .selectable_value(
                                &mut chrome.settings.search_engine,
                                engine,
                                engine.label(),
                            )
                            .changed()
                        {
                            actions.push(UiAction::SettingsChanged);
                        }
                    }
                });
        });
    });

    trackpad_settings(ui, chrome, palette, actions);
    reset_settings(ui, palette, actions);
}

/// The profiles on this Mac: open, rename, remove and add them.
///
/// The list is read from disk once and kept while the page is open, and
/// written back after each change. Opening one reopens Heion on it, because
/// the engine cannot change folders while it runs.
fn profile_settings(
    ui: &mut Ui,
    palette: &Palette,
    can_generate: bool,
    actions: &mut Vec<UiAction>,
) {
    use crate::profiles;

    #[derive(Clone, Default)]
    struct Editing {
        /// The profile being renamed, and its name so far.
        rename: Option<(String, String)>,
        /// The name typed for a new profile.
        new_name: String,
        /// The profile waiting on a yes before it is removed.
        remove: Option<String>,
        /// Put the cursor in the name field on the next frame.
        focus: bool,
    }

    let id = Id::unique("heion_profiles");
    let ctx = ui.ctx().clone();
    let mut registry = ctx
        .data(|data| data.get_temp::<profiles::Registry>(id))
        .unwrap_or_else(profiles::load);
    let mut editing = ctx
        .data(|data| data.get_temp::<Editing>(id.with("editing")))
        .unwrap_or_default();
    let in_use = profiles::active();
    let mut changed = false;

    settings_section(ui, palette, tr("profiles-title"), |ui| {
        // The profile in use leads, larger, as who you are here; the others
        // follow as rows to open.
        let mut listed = registry.profiles.clone();
        listed.sort_by_key(|profile| profile.id != in_use);
        for profile in listed {
            let current = profile.id == in_use;
            row_divider(ui, palette);
            ui.add_space(if current { 2.0 } else { 0.0 });
            ui.horizontal(|ui| {
                profile_badge(
                    ui,
                    palette,
                    &profile,
                    if current { 44.0 } else { 28.0 },
                    can_generate,
                    actions,
                );
                ui.add_space(6.0);
                let renaming = editing
                    .rename
                    .as_ref()
                    .is_some_and(|(which, _)| *which == profile.id);
                if renaming {
                    let (_, name) = editing.rename.as_mut().expect("renaming");
                    let field = crate::overlay_glass::text_field(
                        ui,
                        TextEdit::singleline(name)
                            .char_limit(profiles::MAX_NAME)
                            .font(FontId::proportional(13.0))
                            .desired_width((ui.available_width() - 120.0).clamp(80.0, 260.0)),
                    )
                    .response;
                    if std::mem::take(&mut editing.focus) {
                        field.request_focus();
                    }
                    let enter = ui.input(|input| input.key_pressed(egui::Key::Enter));
                    let escape = ui.input(|input| input.key_pressed(egui::Key::Escape));
                    if ui.button(tr("common-done")).clicked() || (field.lost_focus() && enter) {
                        let name = name.clone();
                        changed |= registry.rename(&profile.id, &name);
                        editing.rename = None;
                    } else if escape {
                        editing.rename = None;
                    }
                    return;
                }
                if current {
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 2.0;
                        ui.add_space(3.0);
                        ui.label(
                            RichText::new(profile.label())
                                .size(16.0)
                                .strong()
                                .color(palette.text),
                        );
                        ui.label(
                            RichText::new(tr("profiles-in-use"))
                                .size(12.0)
                                .color(palette.text_muted),
                        );
                    });
                } else {
                    ui.label(
                        RichText::new(profile.label())
                            .size(13.5)
                            .color(palette.text),
                    );
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if !current {
                        if registry.profiles.len() > 1
                            && ui
                                .button(RichText::new(tr("profiles-remove")).color(palette.danger))
                                .clicked()
                        {
                            editing.remove = Some(profile.id.clone());
                        }
                        if ui.button(tr("profiles-open")).clicked() {
                            actions.push(UiAction::SwitchProfile(profile.id.clone()));
                        }
                    }
                    if ui
                        .button(tr("profiles-rename"))
                        .on_hover_text(tr("profiles-rename"))
                        .clicked()
                    {
                        editing.rename = Some((profile.id.clone(), profile.label()));
                        editing.focus = true;
                    }
                });
            });
            ui.add_space(if current { 4.0 } else { 0.0 });
        }

        row_divider(ui, palette);
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            let field = crate::overlay_glass::text_field(
                ui,
                TextEdit::singleline(&mut editing.new_name)
                    .char_limit(profiles::MAX_NAME)
                    .hint_text(tr("profiles-new-name"))
                    .font(FontId::proportional(13.0))
                    .desired_width((ui.available_width() - 120.0).clamp(120.0, 280.0)),
            )
            .response;
            let enter = field.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter));
            let ready = !editing.new_name.trim().is_empty();
            if (ui
                .add_enabled(ready, egui::Button::new(tr("profiles-add")))
                .clicked()
                || enter)
                && ready
            {
                registry.add(&editing.new_name);
                editing.new_name.clear();
                changed = true;
            }
        });
        note(ui, palette, tr("profiles-note"));
    });

    if let Some(which) = editing.remove.clone() {
        let name = registry
            .get(&which)
            .map(profiles::Profile::label)
            .unwrap_or_default();
        let modal = confirm_modal(id.with("remove"), palette).show(&ctx, |ui| {
            ui.set_max_width(360.0);
            ui.heading(crate::l10n::message(
                "profiles-remove-title",
                [("name", name.clone().into())],
            ));
            ui.add_space(4.0);
            note(
                ui,
                palette,
                tr(crate::l10n::on_this_device(
                    "profiles-remove-confirm",
                    "profiles-remove-confirm-computer",
                )),
            );
            ui.add_space(12.0);
            ui.horizontal(|ui| {
                if ui.button(tr("common-cancel")).clicked() {
                    ui.close();
                }
                if ui
                    .button(RichText::new(tr("profiles-remove")).color(palette.danger))
                    .clicked()
                {
                    if registry.remove(&which, in_use) {
                        profiles::erase(&which);
                        changed = true;
                    }
                    ui.close();
                }
            });
        });
        if modal.should_close() {
            editing.remove = None;
        }
    }

    if changed {
        profiles::save(&registry);
    }
    ctx.data_mut(|data| {
        data.insert_temp(id, registry);
        data.insert_temp(id.with("editing"), editing);
    });
}

/// A profile's photo or initial. Clicking it offers a photo from a file, one
/// made with Image Playground where this Mac has it, or going back to the
/// initial.
fn profile_badge(
    ui: &mut Ui,
    palette: &Palette,
    profile: &crate::profiles::Profile,
    size: f32,
    can_generate: bool,
    actions: &mut Vec<UiAction>,
) {
    let (rect, response) = ui.allocate_exact_size(vec2(size, size), Sense::click());
    super::paint_profile_avatar(ui, rect, &profile.id, &profile.label());
    let hover = ui
        .ctx()
        .animate_bool_with_time(response.id, response.hovered(), 0.12);
    if hover > 0.0 {
        // A camera over the picture says it can be changed.
        ui.painter().circle_filled(
            rect.center(),
            size * 0.5,
            egui::Color32::from_black_alpha((110.0 * hover) as u8),
        );
        icons::draw_icon(
            ui.painter(),
            Rect::from_center_size(rect.center(), vec2(size * 0.42, size * 0.42)),
            Icon::Camera,
            egui::Color32::WHITE.gamma_multiply(hover),
        );
    }
    let label = tr("profiles-photo");
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label));
    let response = response.on_hover_cursor(CursorIcon::PointingHand);
    let popup = egui::Popup::menu(&response)
        .gap(6.0)
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside);
    crate::overlay_glass::popup(popup, ui.ctx(), |ui| {
        ui.set_width(230.0);
        if super::menu_row(ui, palette, Icon::Image, tr("profiles-photo-choose")).clicked() {
            actions.push(UiAction::ChooseProfilePhoto(profile.id.clone()));
            ui.close();
        }
        if can_generate
            && super::menu_row(ui, palette, Icon::Sparkle, tr("profiles-photo-generate")).clicked()
        {
            actions.push(UiAction::GenerateProfilePhoto(profile.id.clone()));
            ui.close();
        }
        let has_photo = crate::profiles::photo_path(&profile.id).is_some_and(|path| path.is_file());
        if has_photo
            && super::menu_row(ui, palette, Icon::Trash, tr("profiles-photo-remove")).clicked()
        {
            crate::profiles::remove_photo(&profile.id);
            ui.close();
        }
    });
}

/// Where Heion Sync will be: an account to keep Spaces, tabs and passwords
/// the same on each Mac. Not built yet, and the card says so plainly rather
/// than offering a sign-in that goes nowhere.
fn sync_placeholder(ui: &mut Ui, palette: &Palette) {
    settings_section(ui, palette, tr("sync-title"), |ui| {
        ui.allocate_ui_with_layout(
            vec2(ui.available_width(), 52.0),
            egui::Layout::right_to_left(egui::Align::Center),
            |ui| {
                ui.add_enabled(false, egui::Button::new(tr("sync-manage-account")));
                ui.add_space(12.0);
                ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    let (rect, _) = ui.allocate_exact_size(vec2(48.0, 48.0), Sense::hover());
                    ui.painter().circle_filled(
                        rect.center(),
                        24.0,
                        palette.accent.gamma_multiply(0.18),
                    );
                    icons::draw_icon(
                        ui.painter(),
                        Rect::from_center_size(rect.center(), vec2(22.0, 22.0)),
                        Icon::Cloud,
                        palette.accent,
                    );
                    ui.add_space(10.0);
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 3.0;
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(tr("sync-account-name"))
                                    .size(16.0)
                                    .strong()
                                    .color(palette.text),
                            );
                            status_pill(ui, palette, tr("sync-work-in-progress"), palette.warning);
                        });
                        ui.label(
                            RichText::new(tr(crate::l10n::on_this_device(
                                "sync-account-detail",
                                "sync-account-detail-computer",
                            )))
                            .size(12.5)
                            .color(palette.text_muted),
                        );
                    });
                });
            },
        );
        note(
            ui,
            palette,
            tr(crate::l10n::on_this_device(
                "sync-placeholder-note",
                "sync-placeholder-note-computer",
            )),
        );
    });
}

/// Restore the default settings, or erase everything and start again. Each
/// asks first, and says what it keeps and what it removes.
fn reset_settings(ui: &mut Ui, palette: &Palette, actions: &mut Vec<UiAction>) {
    #[derive(Clone, Copy, PartialEq)]
    enum Confirm {
        Defaults,
        Erase,
    }
    let confirm_id = Id::unique("reset_heion_confirmation");
    let ctx = ui.ctx().clone();
    let mut confirm = ctx
        .data(|data| data.get_temp::<Option<Confirm>>(confirm_id))
        .flatten();
    danger_section(ui, palette, tr("settings-reset-heion"), |ui| {
        setting_row(
            ui,
            palette,
            tr("settings-restore-defaults").trim_end_matches('…'),
            Some(tr("settings-restore-defaults-note")),
            |ui| {
                if ui.button(tr("settings-restore-defaults-button")).clicked() {
                    confirm = Some(Confirm::Defaults);
                }
            },
        );
        setting_row(
            ui,
            palette,
            tr("settings-erase-everything").trim_end_matches('…'),
            Some(tr("settings-erase-everything-note")),
            |ui| {
                let erase = egui::Button::new(
                    RichText::new(tr("settings-erase-everything-button"))
                        .color(danger_ink(palette)),
                )
                .fill(palette.danger);
                if ui.add(erase).clicked() {
                    confirm = Some(Confirm::Erase);
                }
            },
        );
    });

    if let Some(which) = confirm {
        let (title, body, button) = match which {
            Confirm::Defaults => (
                tr("settings-restore-defaults"),
                tr("settings-restore-defaults-confirm"),
                tr("settings-restore-defaults-button"),
            ),
            Confirm::Erase => (
                tr("settings-erase-everything"),
                tr(crate::l10n::on_this_device(
                    "settings-erase-everything-confirm",
                    "settings-erase-everything-confirm-computer",
                )),
                tr("settings-erase-everything-button"),
            ),
        };
        let modal = confirm_modal(confirm_id.with("modal"), palette).show(&ctx, |ui| {
            ui.set_max_width(360.0);
            ui.heading(title.trim_end_matches('…'));
            ui.add_space(4.0);
            note(ui, palette, body);
            ui.add_space(12.0);
            ui.horizontal(|ui| {
                if ui.button(tr("common-cancel")).clicked() {
                    ui.close();
                }
                let text = RichText::new(button);
                let text = if which == Confirm::Erase {
                    text.color(palette.danger)
                } else {
                    text
                };
                if ui.button(text).clicked() {
                    actions.push(match which {
                        Confirm::Defaults => UiAction::RestoreDefaultSettings,
                        Confirm::Erase => UiAction::EraseEverything,
                    });
                    ui.close();
                }
            });
        });
        if modal.should_close() {
            confirm = None;
        }
    }
    ctx.data_mut(|data| data.insert_temp(confirm_id, confirm));
}

/// A confirmation dialog on a solid card.
///
/// egui's own modal frame takes the window fill, which is the translucent
/// menu tint meant to sit on native glass. A modal has no glass behind it, so
/// that left the page's text showing straight through the dialog.
fn confirm_modal(id: Id, palette: &Palette) -> egui::Modal {
    let fill = egui::Color32::from_rgb(palette.bg.r(), palette.bg.g(), palette.bg.b());
    egui::Modal::new(id)
        .backdrop_color(egui::Color32::from_black_alpha(if palette.dark {
            105
        } else {
            53
        }))
        .frame(
            Frame::NONE
                .fill(fill)
                .stroke(Stroke::new(1.0, palette.border))
                .corner_radius(palette.corner(Tier::Panel))
                .inner_margin(Margin::same(20))
                .shadow(egui::epaint::Shadow {
                    offset: [0, 14],
                    blur: 38,
                    spread: 0,
                    color: egui::Color32::from_black_alpha(95),
                }),
        )
}

fn browsing_data_settings(
    ui: &mut Ui,
    chrome: &mut ChromeContext,
    palette: &Palette,
    actions: &mut Vec<UiAction>,
) {
    use crate::browsing_data::Selection;
    let selection_id = Id::unique("browsing_data_selection");
    let confirm_id = Id::unique("browsing_data_confirmation");
    let ctx = ui.ctx().clone();
    let mut selection = ctx
        .data(|data| data.get_temp::<Selection>(selection_id))
        .unwrap_or_default();
    let mut confirm = ctx
        .data(|data| data.get_temp::<bool>(confirm_id))
        .unwrap_or_default();
    settings_section(ui, palette, tr("browsing-data-title"), |ui| {
        note(ui, palette, tr("browsing-data-description"));
        egui::ComboBox::from_id_salt("site_data_type")
            .selected_text(selection.label())
            .show_glass(ui, |ui| {
                for choice in Selection::ALL {
                    if ui
                        .selectable_value(&mut selection, choice, choice.label())
                        .changed()
                    {
                        chrome.browser.browsing_data_cleared = false;
                    }
                }
            });
        if ui.button(tr("browsing-data-clear")).clicked() {
            confirm = true;
            chrome.browser.browsing_data_cleared = false;
        }
        if chrome.browser.browsing_data_cleared {
            note(ui, palette, tr("browsing-data-cleared"));
        }
    });

    if confirm {
        let modal = confirm_modal(confirm_id, palette).show(&ctx, |ui| {
            ui.set_max_width(340.0);
            ui.heading(tr("browsing-data-clear"));
            ui.label(selection.label());
            note(ui, palette, tr("browsing-data-confirm"));
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                if ui.button(tr("common-cancel")).clicked() {
                    ui.close();
                }
                if ui.button(tr("browsing-data-confirm-button")).clicked() {
                    actions.push(UiAction::ClearBrowsingData(selection));
                    ui.close();
                }
            });
        });
        confirm = !modal.should_close();
    }
    ctx.data_mut(|data| {
        data.insert_temp(selection_id, selection);
        data.insert_temp(confirm_id, confirm);
    });
}

/// One swipe direction and what it does.
pub(crate) fn gesture_row(
    ui: &mut Ui,
    label: &str,
    hint: &str,
    slot: &mut crate::gestures::GestureAction,
    palette: &Palette,
) -> bool {
    let mut changed = false;
    ui.horizontal(|ui| {
        ui.label(RichText::new(label).size(13.0).color(palette.text));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            egui::ComboBox::from_id_salt(("gesture", label))
                .selected_text(slot.label())
                .show_glass(ui, |ui| {
                    for option in crate::gestures::GestureAction::ALL {
                        if ui
                            .selectable_label(*slot == option, option.label())
                            .clicked()
                        {
                            *slot = option;
                            changed = true;
                        }
                    }
                });
        });
    });
    if !hint.is_empty() {
        ui.label(RichText::new(hint).size(11.0).color(palette.text_muted));
    }
    ui.add_space(6.0);
    changed
}

pub(crate) fn settings_sidebar(
    ui: &mut Ui,
    chrome: &mut ChromeContext,
    palette: &Palette,
    actions: &mut Vec<UiAction>,
) {
    super::layout_editor::draw(ui, chrome.settings, palette, actions);
    #[cfg(target_os = "macos")]
    if chrome.settings.layout.is_sidebar() {
        use crate::settings::SidebarMaterial;

        settings_section(ui, palette, tr("settings-sidebar-material"), |ui| {
            if choose(
                ui,
                palette,
                &mut chrome.settings.sidebar_material,
                &SidebarMaterial::ALL,
                SidebarMaterial::label,
            ) {
                actions.push(UiAction::SettingsChanged);
            }
            note(ui, palette, chrome.settings.sidebar_material.note());
        });
    }

    settings_section(ui, palette, tr("common-sidebar"), |ui| {
        for (value, label) in [
            (
                &mut chrome.settings.show_tab_counts,
                tr("settings-show-workspace-tab-counts"),
            ),
            (
                &mut chrome.settings.show_tab_favicons,
                tr("layout-show-site-icons"),
            ),
            (
                &mut chrome.settings.always_show_tab_close,
                tr("settings-always-show-tab-close-buttons"),
            ),
            (
                &mut chrome.settings.compact_sidebar,
                tr("settings-compact-rows"),
            ),
        ] {
            if switch(ui, value, label, None, palette) {
                actions.push(UiAction::SettingsChanged);
            }
        }
    });
    settings_section(ui, palette, tr("tabs-title"), |ui| {
        setting_row(
            ui,
            palette,
            tr("tabs-sleep-title"),
            Some(tr("tabs-sleep-description")),
            |ui| super::tabs_page::sleep_after_choice(ui, chrome, actions),
        );
        setting_row(ui, palette, tr("tabs-open-page"), None, |ui| {
            if ui.button(tr("tabs-open-button")).clicked() {
                actions.push(UiAction::OpenTabManager);
            }
        });
    });
    space_colour_settings(ui, chrome, palette, actions);
    bookmark_settings(ui, chrome, palette, actions);
    settings_section(ui, palette, tr("settings-toolbar"), |ui| {
        for (value, label) in [
            (
                &mut chrome.settings.show_forward_button,
                tr("settings-show-forward-button"),
            ),
            (
                &mut chrome.settings.show_reload_button,
                tr("settings-show-reload-button"),
            ),
        ] {
            if switch(ui, value, label, None, palette) {
                actions.push(UiAction::SettingsChanged);
            }
        }
        // Wherever the window's buttons sit in the sidebar: the Mac's traffic
        // lights, or the buttons Heion draws on Linux.
        if chrome.window_controls.is_some() {
            ui.add_space(6.0);
            if switch(
                ui,
                &mut chrome.settings.appearance.align_nav,
                tr("settings-centre-the-nav-row-on-the-window"),
                Some(tr("settings-native-window-control-alignment")),
                palette,
            ) {
                actions.push(UiAction::SettingsChanged);
            }
        }
    });
    if !chrome.settings.layout.is_sidebar() {
        settings_section(
            ui,
            palette,
            tr("settings-what-a-hidden-sidebar-leaves-at-the"),
            |ui| {
                if choose(
                    ui,
                    palette,
                    &mut chrome.settings.appearance.spine,
                    &theme::Spine::ALL,
                    theme::Spine::label,
                ) {
                    actions.push(UiAction::SettingsChanged);
                }
                note(ui, palette, chrome.settings.appearance.spine.note());
            },
        );
    }
    page_frame_settings(ui, chrome, palette, actions);
    settings_section(ui, palette, tr("settings-arrangement"), |ui| {
        ui.label(
            RichText::new(tr("settings-reset-sidebar-widgets-and-new-tab"))
                .size(11.5)
                .color(palette.text_muted),
        );
        ui.add_space(8.0);
        if ui.button(tr("settings-reset-to-defaults")).clicked() {
            actions.push(UiAction::ResetLayout);
        }
    });
}

/// The colour of the Space you are in, which marks it in the sidebar and
/// becomes the accent when the accent follows the active Space. Other Spaces
/// are coloured from their own menu, or when they are made.
fn space_colour_settings(
    ui: &mut Ui,
    chrome: &mut ChromeContext,
    palette: &Palette,
    actions: &mut Vec<UiAction>,
) {
    let index = chrome.browser.active_workspace;
    let Some(space) = chrome.browser.workspaces.get(index) else {
        return;
    };
    let name = space.name.clone();
    let chosen = space.colour;
    let shown = chrome
        .browser
        .space_colour(index, chrome.settings.space_colour);
    settings_section(ui, palette, tr("settings-spaces"), |ui| {
        note(ui, palette, tr("settings-spaces-note"));
        ui.add_space(8.0);
        ui.push_id(("space_colour", index), |ui| {
            ui.horizontal(|ui| {
                let (dot, _) = ui.allocate_exact_size(vec2(14.0, 18.0), Sense::hover());
                ui.painter().circle_filled(dot.center(), 5.0, shown);
                ui.label(RichText::new(&name).size(13.0).color(palette.text));
            });
            if let Some(colour) =
                super::spaces::space_colour_swatches(ui, palette, shown, chosen, true)
            {
                actions.push(UiAction::SetSpaceColour(index, colour));
            }
        });
    });
}

/// Bookmark files: the pinned tabs, folders and favourites, in and out.
fn bookmark_settings(
    ui: &mut Ui,
    chrome: &mut ChromeContext,
    palette: &Palette,
    actions: &mut Vec<UiAction>,
) {
    settings_section(ui, palette, tr("settings-bookmarks"), |ui| {
        note(ui, palette, tr("settings-bookmarks-note"));
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            if ui.button(tr("settings-import")).clicked() {
                actions.push(UiAction::ImportBookmarks);
            }
            if ui.button(tr("settings-export")).clicked() {
                actions.push(UiAction::ExportBookmarks);
            }
        });
        if !chrome.browser.bookmark_notice.is_empty() {
            note(ui, palette, chrome.browser.bookmark_notice.clone());
        }
    });
}

/// How the page sits in the window: the card or edge-to-edge frame, the gap,
/// and the outline and shadow around it.
fn page_frame_settings(
    ui: &mut Ui,
    chrome: &mut ChromeContext,
    palette: &Palette,
    actions: &mut Vec<UiAction>,
) {
    use theme::Seam;

    // The Mac's two frames on Linux too, so Heion looks the same there;
    // Windows keeps the full set its designer page was built around.
    let frame_options: &[Seam] = if !cfg!(windows) {
        &[Seam::Card, Seam::EdgeToEdge]
    } else {
        &Seam::ALL
    };
    let sidebar = chrome.settings.layout.is_sidebar();
    settings_section(ui, palette, tr("settings-page-frame"), |ui| {
        if sidebar {
            if choose(
                ui,
                palette,
                &mut chrome.settings.appearance.seam,
                frame_options,
                Seam::label,
            ) {
                actions.push(UiAction::SettingsChanged);
            }
            let seam = chrome.settings.appearance.seam;
            let detail = match seam {
                Seam::Card => tr("settings-page-frame-card"),
                Seam::EdgeToEdge => tr("settings-page-frame-edge-to-edge"),
                _ => seam.note(),
            };
            note(ui, palette, detail);

            if !seam.closes_gap() {
                ui.add_space(10.0);
                if tuning(
                    ui,
                    palette,
                    tr("settings-gap-around-the-content"),
                    &mut chrome.settings.appearance.gap,
                    0.0..=20.0,
                    |value| format!("{value:.0}pt"),
                )
                .settled
                {
                    actions.push(UiAction::SettingsChanged);
                }
            }
            ui.add_space(12.0);
        }

        if switch(
            ui,
            &mut chrome.settings.content_border,
            tr("settings-outline-around-content"),
            Some(tr("settings-accent-tinted-edge-framing-the-web-page")),
            palette,
        ) {
            actions.push(UiAction::SettingsChanged);
        }
        ui.add_space(10.0);

        if switch(
            ui,
            &mut chrome.settings.content_shadow,
            tr("settings-shadow-around-content"),
            Some(tr("settings-depth-under-the-card-on-a-window")),
            palette,
        ) {
            actions.push(UiAction::SettingsChanged);
        }
        if chrome.settings.content_shadow {
            ui.add_space(6.0);
            if widgets::slider(
                ui,
                &mut chrome.settings.content_shadow_amount,
                0.2..=2.0,
                palette,
            )
            .settled
            {
                actions.push(UiAction::SettingsChanged);
            }
            note(
                ui,
                palette,
                spread_note(chrome.settings.content_shadow_amount),
            );
        }
    });
}

fn trackpad_settings(
    ui: &mut Ui,
    chrome: &mut ChromeContext,
    palette: &Palette,
    actions: &mut Vec<UiAction>,
) {
    settings_section(ui, palette, tr("settings-trackpad"), |ui| {
        if switch(
            ui,
            &mut chrome.settings.gestures.enabled,
            tr("settings-two-finger-swipes"),
            Some(tr("settings-a-quick-straight-flick-a-slow-or")),
            palette,
        ) {
            actions.push(UiAction::SettingsChanged);
        }
        if chrome.settings.gestures.enabled {
            ui.label(
                RichText::new(tr("settings-sidebar-space-swipes"))
                    .size(11.5)
                    .color(palette.text_muted),
            );
            ui.add_space(10.0);
            let mut changed = false;
            changed |= gesture_row(
                ui,
                tr("settings-swipe-right"),
                tr("settings-outside-sidebar"),
                &mut chrome.settings.gestures.right,
                palette,
            );
            changed |= gesture_row(
                ui,
                tr("settings-swipe-left"),
                "",
                &mut chrome.settings.gestures.left,
                palette,
            );
            let refresh_hint =
                if chrome.settings.gestures.down == crate::gestures::GestureAction::Reload {
                    tr("settings-pull-to-refresh")
                } else {
                    ""
                };
            changed |= gesture_row(
                ui,
                tr("settings-swipe-down"),
                refresh_hint,
                &mut chrome.settings.gestures.down,
                palette,
            );
            changed |= gesture_row(
                ui,
                tr("settings-swipe-up"),
                "",
                &mut chrome.settings.gestures.up,
                palette,
            );
            if changed {
                actions.push(UiAction::SettingsChanged);
            }
        }
    });
}

fn settings_new_tab(
    ui: &mut Ui,
    chrome: &mut ChromeContext,
    palette: &Palette,
    actions: &mut Vec<UiAction>,
) {
    settings_section(ui, palette, tr("settings-new-tabs"), |ui| {
        ui.label(
            RichText::new(tr("settings-open-with"))
                .size(12.0)
                .color(palette.text_muted),
        );
        let pages = [NewTabPage::HeionPage, NewTabPage::Homepage];
        let current = pages
            .iter()
            .position(|page| *page == chrome.settings.new_tab_page)
            .unwrap_or(0);
        if let Some(index) = widgets::segmented(
            ui,
            current,
            &[tr("settings-heion-page"), tr("settings-homepage")],
            palette,
        ) {
            chrome.settings.new_tab_page = pages[index];
            actions.push(UiAction::SettingsChanged);
        }
        ui.add_space(12.0);
        ui.label(
            RichText::new(tr("newtab-backdrop"))
                .size(12.0)
                .color(palette.text_muted),
        );
        egui::ComboBox::from_id_salt("layout-new-tab-background")
            .selected_text(chrome.settings.new_tab_background.label())
            .show_glass(ui, |ui| {
                let photo = chrome
                    .wallpaper
                    .texture
                    .is_some()
                    .then_some(NewTabBackground::CustomImage);
                for choice in NewTabBackground::offered().iter().copied().chain(photo) {
                    if ui
                        .selectable_value(
                            &mut chrome.settings.new_tab_background,
                            choice,
                            choice.label(),
                        )
                        .changed()
                    {
                        actions.push(UiAction::PersistSettings);
                    }
                }
            });
    });
}

fn settings_privacy(
    ui: &mut Ui,
    chrome: &mut ChromeContext,
    palette: &Palette,
    actions: &mut Vec<UiAction>,
) {
    browsing_data_settings(ui, chrome, palette, actions);
    site_data_settings(ui, chrome, palette, actions);
    settings_passwords(ui, chrome, actions);
    settings_section(ui, palette, tr("settings-compatibility"), |ui| {
        if switch(
            ui,
            &mut chrome.settings.user_agent_compat,
            tr("settings-present-as-plain-firefox"),
            Some(tr("settings-servo-s-own-user-agent-already-claims")),
            palette,
        ) {
            actions.push(UiAction::SettingsChanged);
        }
    });
}

/// The sites keeping cookies or storage, each with a way to remove it.
fn site_data_settings(
    ui: &mut Ui,
    chrome: &mut ChromeContext,
    palette: &Palette,
    actions: &mut Vec<UiAction>,
) {
    settings_section(ui, palette, tr("site-data-title"), |ui| {
        note(
            ui,
            palette,
            tr(crate::l10n::on_this_device(
                "site-data-description",
                "site-data-description-computer",
            )),
        );
        ui.add_space(8.0);
        let Some(sites) = &chrome.browser.site_data else {
            // Read once when the page is first shown, and again after
            // anything is removed: asking the engine every frame would
            // block the window on it.
            actions.push(UiAction::LoadSiteData);
            return;
        };
        if sites.is_empty() {
            note(ui, palette, tr("site-data-empty"));
        }
        for site in sites {
            let (row, response) =
                ui.allocate_exact_size(vec2(ui.available_width(), 30.0), Sense::hover());
            if response.hovered() {
                ui.painter()
                    .rect_filled(row, palette.corner(Tier::Control), palette.surface_hover);
            }
            ui.painter().text(
                pos2(row.min.x + 6.0, row.center().y),
                Align2::LEFT_CENTER,
                &site.name,
                FontId::proportional(13.0),
                palette.text,
            );
            ui.painter().text(
                pos2(row.min.x + 6.0 + 220.0, row.center().y),
                Align2::LEFT_CENTER,
                site.label(),
                FontId::proportional(12.5),
                palette.text_muted,
            );
            let remove =
                Rect::from_center_size(pos2(row.max.x - 14.0, row.center().y), vec2(18.0, 18.0));
            icons::draw_icon(
                ui.painter(),
                remove.shrink(4.0),
                Icon::Trash,
                palette.text_muted,
            );
            if ui
                .interact(
                    remove,
                    Id::unique("heion_site_data_remove").with(&site.name),
                    Sense::click(),
                )
                .on_hover_text(tr("site-data-remove"))
                .on_hover_cursor(CursorIcon::PointingHand)
                .clicked()
            {
                actions.push(UiAction::ClearSite(site.name.clone()));
            }
        }
    });
}

/// Saved logins.
///
/// Deliberately plain about what this can and cannot do: Servo gives the
/// embedder no way to see a submitted form or write into a page, so there is no
/// autofill to offer and pretending otherwise would be worse than saying so.
pub(crate) fn settings_passwords(
    ui: &mut Ui,
    chrome: &mut ChromeContext,
    actions: &mut Vec<UiAction>,
) {
    let palette = chrome.palette;

    settings_section(ui, &palette, tr("settings-saved-logins"), |ui| {
        ui.label(
            RichText::new(tr("settings-passwords-are-kept-in-your-system-keychain"))
                .size(12.0)
                .color(palette.text_muted),
        );
        ui.add_space(10.0);
        // What the engine cannot do, said where the feature is rather than in
        // the README where nobody using the browser will read it. Somebody who
        // signs in, is never offered a save, and is not told why concludes the
        // password manager is broken; somebody who was told concludes the
        // engine is young. Same fact, opposite conclusion.
        crate::ui::limitation(
            ui,
            &palette,
            Icon::Info,
            tr("settings-the-engine-gives-heion-no-hook-for"),
        );
        ui.add_space(12.0);

        if chrome.vault.is_empty() {
            ui.label(
                RichText::new(tr("settings-nothing-saved-yet"))
                    .size(13.0)
                    .color(palette.text_muted),
            );
        }
        let logins: Vec<(String, String)> = chrome
            .vault
            .logins()
            .iter()
            .map(|login| (login.site.clone(), login.username.clone()))
            .collect();
        for (site, username) in logins {
            let (row, response) =
                ui.allocate_exact_size(vec2(ui.available_width(), 30.0), Sense::hover());
            if response.hovered() {
                ui.painter()
                    .rect_filled(row, palette.corner(Tier::Control), palette.surface_hover);
            }
            ui.painter().text(
                pos2(row.min.x + 6.0, row.center().y),
                Align2::LEFT_CENTER,
                &site,
                FontId::proportional(13.0),
                palette.text,
            );
            ui.painter().text(
                pos2(row.min.x + 6.0 + 170.0, row.center().y),
                Align2::LEFT_CENTER,
                &username,
                FontId::proportional(12.5),
                palette.text_muted,
            );
            let remove =
                Rect::from_center_size(pos2(row.max.x - 14.0, row.center().y), vec2(18.0, 18.0));
            icons::draw_icon(
                ui.painter(),
                remove.shrink(4.0),
                Icon::Trash,
                palette.text_muted,
            );
            if ui
                .interact(
                    remove,
                    Id::unique("heion_pw_remove").with((&site, &username)),
                    Sense::click(),
                )
                .on_hover_text(tr("settings-forget-this-login"))
                .on_hover_cursor(CursorIcon::PointingHand)
                .clicked()
            {
                actions.push(UiAction::RemovePassword(site.clone(), username.clone()));
            }
        }
    });

    settings_section(ui, &palette, tr("settings-add-a-login"), |ui| {
        let field = |ui: &mut Ui, label: &str, value: &mut String, secret: bool| {
            ui.horizontal(|ui| {
                // A fixed label column, so the three fields line up.
                let (rect, _) = ui.allocate_exact_size(vec2(90.0, 26.0), Sense::hover());
                ui.painter().text(
                    rect.left_center(),
                    egui::Align2::LEFT_CENTER,
                    label,
                    FontId::proportional(12.5),
                    palette.text_muted,
                );
                crate::overlay_glass::text_field(
                    ui,
                    TextEdit::singleline(value)
                        .password(secret)
                        .font(FontId::proportional(13.0))
                        .desired_width(ui.available_width().min(260.0)),
                );
            });
        };
        let draft = &mut chrome.browser.password_draft;
        field(ui, tr("settings-site"), &mut draft.0, false);
        field(ui, tr("settings-username"), &mut draft.1, false);
        field(ui, tr("settings-password"), &mut draft.2, true);
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            if ui.button(tr("settings-save-login")).clicked() {
                actions.push(UiAction::SavePassword);
            }
            ui.add_space(6.0);
            if ui.button(tr("settings-import")).clicked() {
                actions.push(UiAction::ImportPasswords);
            }
            if ui
                .button(tr("settings-export"))
                .on_hover_text(tr("settings-writes-every-password-to-a-plain-unencrypted"))
                .clicked()
            {
                actions.push(UiAction::ExportPasswords);
            }
        });
        if !chrome.browser.password_notice.is_empty() {
            ui.add_space(8.0);
            ui.label(
                RichText::new(chrome.browser.password_notice.clone())
                    .size(12.0)
                    .color(palette.text_muted),
            );
        }
    });
}

/// History in Settings: the same overview and list as the History page,
/// searched from here. Left out of a search across Settings, which looks for
/// options rather than pages visited.
fn settings_history(
    ui: &mut Ui,
    chrome: &mut ChromeContext,
    palette: &Palette,
    actions: &mut Vec<UiAction>,
) {
    if ui
        .ctx()
        .data(|data| data.get_temp::<CardSearch>(settings_search_id()))
        .is_some()
    {
        return;
    }
    builtin_search(
        ui,
        palette,
        "settings_history_search",
        &mut chrome.browser.history_query,
        tr("chrome-search-history"),
    );
    ui.add_space(16.0);
    super::history_overview(ui, chrome);
    super::history_list(ui, chrome, actions);
    if !chrome.library.history.is_empty() {
        ui.add_space(8.0);
        danger_section(ui, palette, tr("chrome-clear-all-history"), |ui| {
            setting_row(ui, palette, tr("history-clear-note"), None, |ui| {
                let clear = egui::Button::new(
                    RichText::new(tr("history-clear-button")).color(danger_ink(palette)),
                )
                .fill(palette.danger);
                if ui.add(clear).clicked() {
                    actions.push(UiAction::ClearHistory);
                }
            });
        });
    }
}

/// Ink that reads on a button filled with the danger colour, which is a
/// pale red under the dark theme and a deep one under the light.
fn danger_ink(palette: &Palette) -> egui::Color32 {
    if super::color_is_light(palette.danger) {
        egui::Color32::from_rgb(40, 12, 16)
    } else {
        egui::Color32::WHITE
    }
}

/// Downloads in Settings: where files go, and the files themselves.
fn settings_downloads(
    ui: &mut Ui,
    chrome: &mut ChromeContext,
    palette: &Palette,
    actions: &mut Vec<UiAction>,
) {
    settings_section(ui, palette, tr("common-downloads"), |ui| {
        if switch(
            ui,
            &mut chrome.settings.downloads_auto,
            tr("settings-save-files-without-asking-where"),
            None,
            palette,
        ) {
            actions.push(UiAction::SettingsChanged);
        }
        let location = crate::l10n::message(
            "settings-download-location",
            [(
                "path",
                home_relative(&crate::downloads::downloads_dir()).into(),
            )],
        );
        setting_row(
            ui,
            palette,
            tr("settings-download-folder"),
            Some(&location),
            |ui| {
                if ui.button(tr("settings-download-folder-change")).clicked() {
                    actions.push(UiAction::ChooseDownloadsFolder);
                }
                if chrome.settings.downloads_folder.is_some()
                    && ui.button(tr("settings-download-folder-reset")).clicked()
                {
                    actions.push(UiAction::ResetDownloadsFolder);
                }
                if ui.button(tr("downloads-open-folder")).clicked() {
                    let folder = crate::downloads::downloads_dir();
                    std::thread::spawn(move || crate::downloads::open_folder(&folder));
                }
            },
        );
    });

    if ui
        .ctx()
        .data(|data| data.get_temp::<CardSearch>(settings_search_id()))
        .is_some()
    {
        return;
    }
    super::downloads_overview(ui, chrome, actions);
    super::downloads_list(ui, chrome, actions);
}

fn settings_about(
    ui: &mut Ui,
    palette: &Palette,
    updates: &crate::updates::Snapshot,
    actions: &mut Vec<UiAction>,
) {
    settings_section(ui, palette, tr("settings-build-and-engine"), |ui| {
        let icon = application_icon(ui, palette.dark);
        ui.horizontal(|ui| {
            if let Some(icon) = icon.as_ref() {
                ui.image((icon.id(), vec2(50.0, 50.0)));
            }
            ui.vertical(|ui| {
                ui.label(RichText::new(heion_core::APP_NAME).size(20.0).strong());
                ui.label(
                    RichText::new(crate::l10n::message(
                        "settings-version",
                        [("version", crate::updates::installed_version().into())],
                    ))
                    .color(palette.text_muted),
                );
            });
        });
        ui.add_space(8.0);
        about_detail(
            ui,
            palette,
            tr("settings-rendering-engine"),
            concat!("Servo ", env!("HEION_SERVO_VERSION"), " · WebRender"),
        );
        let toolkit = concat!(
            "egui ",
            env!("HEION_EGUI_VERSION"),
            " · winit ",
            env!("HEION_WINIT_VERSION")
        );
        let toolkit = if cfg!(target_os = "macos") {
            format!("{toolkit} · AppKit")
        } else {
            toolkit.to_owned()
        };
        about_detail(ui, palette, tr("settings-ui-toolkit"), &toolkit);
    });

    settings_section(ui, palette, tr("updates-title"), |ui| {
        note(ui, palette, updates.label());
        ui.add_space(10.0);
        ui.horizontal_wrapped(|ui| {
            if ui
                .add_enabled(updates.can_check, egui::Button::new(tr("updates-check")))
                .clicked()
            {
                actions.push(UiAction::CheckForUpdates);
            }
            if ui.button(tr("updates-release-notes")).clicked() {
                actions.push(UiAction::OpenUpdates);
            }
        });
        super::updates_page::update_buttons(ui, updates, actions);
        if updates.enabled() {
            update_preferences(ui, palette, updates, actions);
        }
    });

    settings_section(ui, palette, tr("settings-graphics"), |ui| {
        let adapter = crate::gpu::adapter();
        if !adapter.renderer.is_empty() {
            about_detail(
                ui,
                palette,
                tr("settings-graphics-adapter"),
                &adapter.renderer,
            );
            let driver = if adapter.vendor.is_empty() {
                adapter.version.clone()
            } else {
                format!("{} · {}", adapter.version, adapter.vendor)
            };
            about_detail(ui, palette, tr("settings-graphics-driver"), &driver);
        }
        about_detail(ui, palette, "WebGPU", crate::gpu::webgpu_backend_name());
    });
}

fn update_preferences(
    ui: &mut Ui,
    palette: &Palette,
    updates: &crate::updates::Snapshot,
    actions: &mut Vec<UiAction>,
) {
    use crate::updates::{CHECK_INTERVALS, Preference, check_interval_label};

    ui.add_space(10.0);
    let mut checks = updates.automatic_checks;
    if switch(
        ui,
        &mut checks,
        tr("updates-automatic-checks"),
        None,
        palette,
    ) {
        actions.push(UiAction::ConfigureUpdates(Preference::AutomaticChecks(
            checks,
        )));
    }
    ui.add_enabled_ui(checks, |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.label(tr("updates-check-frequency"));
            let mut interval = updates.check_interval;
            egui::ComboBox::from_id_salt("update_check_interval")
                .selected_text(tr(check_interval_label(interval)))
                .show_glass(ui, |ui| {
                    for (seconds, label) in CHECK_INTERVALS {
                        if ui
                            .selectable_value(&mut interval, seconds, tr(label))
                            .changed()
                        {
                            actions.push(UiAction::ConfigureUpdates(Preference::CheckInterval(
                                seconds,
                            )));
                        }
                    }
                });
        });
    });
    // A .deb or .rpm install asks for a password, so only an AppImage on
    // Linux can install by itself.
    if updates.automatic_install_available {
        ui.add_space(8.0);
        ui.add_enabled_ui(checks, |ui| {
            let mut automatic = updates.automatic_install;
            if switch(ui, &mut automatic, tr("updates-automatic"), None, palette) {
                actions.push(UiAction::ConfigureUpdates(Preference::AutomaticInstall(
                    automatic,
                )));
            }
        });
        note(
            ui,
            palette,
            tr(if cfg!(target_os = "macos") {
                "updates-automatic-hint"
            } else {
                "updates-automatic-hint-linux"
            }),
        );
    }
    ui.add_space(8.0);
    let mut notifications = updates.system_notifications;
    if switch(
        ui,
        &mut notifications,
        tr(if cfg!(target_os = "macos") {
            "updates-system-notifications"
        } else {
            "updates-desktop-notifications"
        }),
        None,
        palette,
    ) {
        actions.push(UiAction::ConfigureUpdates(Preference::SystemNotifications(
            notifications,
        )));
    }
    if updates.notifications_blocked {
        note(ui, palette, tr("updates-notifications-blocked"));
    }
}

fn about_detail(ui: &mut Ui, palette: &Palette, label: &str, value: &str) {
    setting_row(ui, palette, label, Some(value), |_| {});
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
