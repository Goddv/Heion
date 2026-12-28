//! The way around Settings: a rail down the left, or a row of icons where
//! the window is too narrow for one.

use super::*;
use crate::state::SettingsSection;

/// How many of its cards a search found in each section.
pub(super) type Found = [usize; SettingsSection::ALL.len()];

/// How wide the rail is, and how far the cards stand from it.
pub(super) const WIDTH: f32 = 216.0;
pub(super) const GAP: f32 = 36.0;

/// The least height it needs, for search and the sections close together.
pub(super) const LEAST: f32 = 326.0;

/// The sections that open a group: how Heion looks and works, what it keeps,
/// and Heion itself.
const GROUPS: [SettingsSection; 2] = [SettingsSection::Privacy, SettingsSection::Updates];

pub(super) fn icon_of(section: SettingsSection) -> Icon {
    match section {
        SettingsSection::General => Icon::Gear,
        SettingsSection::Appearance => Icon::Palette,
        SettingsSection::Sidebar => Icon::Sidebar,
        SettingsSection::NewTab => Icon::Apps,
        SettingsSection::Privacy => Icon::Lock,
        SettingsSection::History => Icon::History,
        SettingsSection::Downloads => Icon::Download,
        SettingsSection::Updates => Icon::Reload,
        SettingsSection::About => Icon::Info,
    }
}

/// The rail, in `rect`: search, who is using Heion, the sections and the
/// version. True when a section was chosen.
pub(super) fn draw(
    area: &mut Ui,
    rect: Rect,
    chrome: &mut ChromeContext,
    palette: &Palette,
    found: Option<Found>,
    actions: &mut Vec<UiAction>,
) -> bool {
    let mut ui = area.new_child(egui::UiBuilder::new().max_rect(rect));
    // Search heads the rail, as it does in System Settings: it looks through
    // every section, so it belongs above them, not inside one.
    builtin_search(
        &mut ui,
        palette,
        "settings_search",
        &mut chrome.browser.settings_query,
        tr("settings-find"),
    );
    ui.add_space(10.0);
    let mut chosen = None;
    if rect.height() > 560.0 {
        if who(&mut ui, palette, chrome.profiles) {
            chosen = Some(SettingsSection::General);
        }
        ui.add_space(8.0);
    }
    // The rows take the room there is, up to what reads well, and the version
    // gives way before they get close.
    const FOOT: f32 = 74.0;
    let apart = if rect.height() > 460.0 { 13.0 } else { 7.0 };
    let room = rect.bottom() - ui.cursor().top() - apart * GROUPS.len() as f32;
    let each = |room: f32| (room / SettingsSection::ALL.len() as f32 - 1.0).floor();
    let foot = each(room - FOOT) >= 31.0;
    let high = each(if foot { room - FOOT } else { room }).clamp(27.0, 37.0);
    let now = chrome.browser.settings_section;
    let shown = found.is_none().then_some(now);
    let mut top = ui.cursor().top();
    let rows = SettingsSection::ALL.map(|section| {
        if GROUPS.contains(&section) {
            top += apart;
        }
        let row = Rect::from_min_size(pos2(rect.left(), top), vec2(rect.width(), high));
        top = row.bottom() + 1.0;
        row
    });
    // One plate moves to the section that is chosen, under all of them.
    let at = SettingsSection::ALL
        .iter()
        .position(|&section| section == now)
        .unwrap_or_default();
    let duration = palette.material.animation;
    let id = ui.scope_id().with("plate");
    let offset = glide(ui.ctx(), id, rows[at].top() - rect.top(), duration * 1.5);
    let there = glass::ease_out(ui.ctx().animate_bool_with_time(
        id.with("there"),
        shown.is_some(),
        duration,
    ));
    let plate = Rect::from_min_size(pos2(rect.left(), rect.top() + offset), rows[at].size());
    afterglow::selection(&ui, plate, palette, there);
    for ((index, section), row) in SettingsSection::ALL.into_iter().enumerate().zip(rows) {
        let look = Look {
            selected: shown == Some(section),
            named: 1.0,
            found: found.map(|found| found[index]),
        };
        if let Some(go) = item(&ui, palette, section, row, look) {
            chosen = Some(go);
        }
    }
    if foot {
        let foot = rect.with_min_y(rect.bottom() - 60.0);
        if version(&ui, palette, foot, chrome.updates, actions) {
            chosen = Some(SettingsSection::Updates);
        }
    }
    choose_section(chrome, chosen)
}

/// The sections as a row of icons, the chosen one with its name. True when a
/// section was chosen.
pub(super) fn draw_narrow(
    ui: &mut Ui,
    chrome: &mut ChromeContext,
    palette: &Palette,
    found: Option<Found>,
) -> bool {
    const HIGH: f32 = 38.0;
    const ICON: f32 = 36.0;
    let (strip, _) = ui.allocate_exact_size(vec2(ui.available_width(), HIGH), Sense::hover());
    let shown = found.is_none().then_some(chrome.browser.settings_section);
    let sections = SettingsSection::ALL;
    let spare = strip.width() - ICON * sections.len() as f32;
    let duration = palette.material.animation;
    // Each opens as the one before it closes, so the row never changes width.
    let opened = sections.map(|section| {
        glass::ease_out(ui.ctx().animate_bool_with_time(
            ui.scope_id().with(("open", section)),
            shown == Some(section),
            duration * 1.3,
        ))
    });
    let names = sections.map(|section| {
        let name = ui.painter().layout_no_wrap(
            section.label().to_owned(),
            FontId::proportional(13.5),
            palette.text,
        );
        // Without room for the longest name none is shown, and hovering
        // says it.
        name.size().x + 8.0
    });
    let room = names.iter().all(|&name| name <= spare);
    let wide = |index: usize| {
        ICON + if room {
            names[index] * opened[index]
        } else {
            0.0
        }
    };
    let total: f32 = (0..sections.len()).map(wide).sum();
    let gap = ((strip.width() - total) / (sections.len() - 1) as f32).clamp(0.0, 12.0);
    let mut chosen = None;
    let mut left = strip.left();
    for (index, section) in sections.into_iter().enumerate() {
        let rect = Rect::from_min_size(pos2(left, strip.top()), vec2(wide(index), HIGH));
        left = rect.right() + gap;
        afterglow::selection(ui, rect, palette, opened[index]);
        let look = Look {
            selected: shown == Some(section),
            named: if room { opened[index] } else { 0.0 },
            found: found.map(|found| found[index]),
        };
        if let Some(go) = item(ui, palette, section, rect, look) {
            chosen = Some(go);
        }
    }
    choose_section(chrome, chosen)
}

/// Go to a section, which ends a search.
fn choose_section(chrome: &mut ChromeContext, chosen: Option<SettingsSection>) -> bool {
    if let Some(section) = chosen {
        chrome.browser.settings_section = section;
        chrome.browser.settings_query.clear();
    }
    chosen.is_some()
}

/// A value on its way to `target`, quick at first and then settling.
fn glide(ctx: &egui::Context, id: Id, target: f32, seconds: f32) -> f32 {
    let now = ctx.input(|input| input.time);
    let (from, to, since) = ctx.data_mut(|data| {
        *data.get_temp_mut_or_insert_with(id, || (target, target, f64::NEG_INFINITY))
    });
    let t = if seconds > 0.0 {
        ((now - since) / f64::from(seconds)).clamp(0.0, 1.0) as f32
    } else {
        1.0
    };
    let value = egui::lerp(from..=to, glass::ease_out(t));
    if to != target {
        ctx.data_mut(|data| data.insert_temp(id, (value, target, now)));
        ctx.request_repaint();
    } else if t < 1.0 {
        ctx.request_repaint();
    }
    value
}

/// How one section is drawn.
struct Look {
    selected: bool,
    /// How far its name is out.
    named: f32,
    /// How many of its cards a search found, while there is one.
    found: Option<usize>,
}

/// One section: its icon, its name and what a search found in it. Returns
/// the section to go to: this one when it is pressed, or its neighbour when
/// an arrow key is.
fn item(
    ui: &Ui,
    palette: &Palette,
    section: SettingsSection,
    row: Rect,
    look: Look,
) -> Option<SettingsSection> {
    let id = ui.scope_id().with(("section", section));
    let response = ui
        .interact(row, id, Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand);
    let label = section.label();
    response
        .widget_info(|| egui::WidgetInfo::selected(egui::Role::Tab, true, look.selected, label));
    let motion = palette.material.animation;
    let ease = |name: &str, on: bool| {
        glass::ease_out(ui.ctx().animate_bool_with_time(id.with(name), on, motion))
    };
    let chosen = ease("selected", look.selected);
    let hover = ease("hovered", response.hovered() && !look.selected);
    let faint = 1.0 - 0.55 * ease("empty", look.found == Some(0));
    let painter = ui.painter();
    if hover > 0.0 {
        painter.rect_filled(
            row,
            palette.corner(Tier::Row),
            palette.surface_hover.gamma_multiply(hover),
        );
    }

    // The icon stands on a small pane, which takes the accent as the plate
    // arrives under it.
    let pane = Rect::from_center_size(
        pos2(row.left() + 18.0 + 4.0 * look.named, row.center().y),
        Vec2::splat((row.height() - 5.0).min(26.0)),
    );
    let radius = palette.rounding(Tier::Control, pane);
    if chosen < 1.0 {
        painter.rect_filled(
            pane,
            radius,
            palette.text.gamma_multiply(0.055 * faint * (1.0 - chosen)),
        );
    }
    if chosen > 0.0 {
        crate::widgets::paint_accent(painter, pane, radius, palette, 0.0, chosen);
    }
    let rest = theme::mix(palette.text_muted, palette.text, hover);
    let (offset, scale, angle) = acting(ui, id, section, &response, look.selected, motion);
    icons::draw_icon_turned(
        painter,
        pane.center() + offset,
        15.0,
        icon_of(section),
        theme::mix(rest, palette.ink_on(palette.accent).0, chosen).gamma_multiply(faint),
        scale,
        angle,
    );

    let mut right = row.right() - 8.0;
    if let Some(found) = look.found.filter(|&found| found > 0 && look.named > 0.5) {
        let count = painter.layout_no_wrap(
            found.to_string(),
            FontId::proportional(12.0),
            palette.accent_ink(),
        );
        right -= count.size().x + 4.0;
        painter.galley(
            pos2(right, row.center().y - count.size().y * 0.5),
            count,
            palette.accent_ink(),
        );
    }
    if look.named > 0.0 {
        crate::overlay_glass::row_label(
            ui,
            Rect::from_min_max(
                pos2(pane.right() + 9.0, row.top()),
                pos2(right, row.bottom()),
            ),
            label,
            FontId::proportional(13.5),
            theme::mix(rest, palette.text, chosen).gamma_multiply(faint * look.named),
        );
    }
    // A pressed section has the keyboard, for the arrow keys to go on from.
    // The ring is for whoever came to it by a key.
    let pressed = Id::unique("heion_rail_pressed");
    if response.clicked_by(egui::PointerButton::Primary) {
        response.request_focus();
        ui.ctx().data_mut(|data| data.insert_temp(pressed, id));
    } else if response.lost_focus() {
        ui.ctx().data_mut(|data| data.remove::<Id>(pressed));
    }
    if response.has_focus() && ui.ctx().data(|data| data.get_temp::<Id>(pressed)) != Some(id) {
        icons::paint_focus(ui, palette, row, Tier::Row);
    }
    let response = if look.named < 0.5 {
        crate::overlay_glass::tooltip(response, palette, label)
    } else {
        response
    };
    if response.clicked() {
        return Some(section);
    }
    let along = arrows(ui, id)?;
    let all = SettingsSection::ALL;
    let here = all.iter().position(|&each| each == section)?;
    let next = all[(here + along) % all.len()];
    ui.memory_mut(|memory| memory.request_focus(ui.scope_id().with(("section", next))));
    Some(next)
}

/// How far an arrow key goes from the section with the keyboard, counted
/// forwards round the list.
fn arrows(ui: &Ui, id: Id) -> Option<usize> {
    let mine = egui::EventFilter {
        horizontal_arrows: true,
        vertical_arrows: true,
        ..Default::default()
    };
    ui.memory_mut(|memory| memory.set_focus_lock_filter(id, mine));
    if !ui.memory(|memory| memory.has_focus(id)) {
        return None;
    }
    let none = egui::Modifiers::NONE;
    // Taken, so the section it goes to does not pass it on.
    ui.input_mut(|input| {
        if input.consume_key(none, Key::ArrowDown) || input.consume_key(none, Key::ArrowRight) {
            Some(1)
        } else if input.consume_key(none, Key::ArrowUp) || input.consume_key(none, Key::ArrowLeft) {
            Some(SettingsSection::ALL.len() - 1)
        } else {
            None
        }
    })
}

/// How the icon of `section` moves just now: how far it is from its place,
/// its size and its turn. It acts out its section, looping while the pointer
/// is on it, and once, with a springy pop, as it is chosen.
fn acting(
    ui: &Ui,
    id: Id,
    section: SettingsSection,
    response: &egui::Response,
    selected: bool,
    motion: f32,
) -> (Vec2, f32, f32) {
    let now = ui.input(|input| input.time);
    let (hover_for, chosen_for) = ui.ctx().data_mut(|data| {
        let hover_key = id.with("hover_since");
        let hover_since = if response.hovered() {
            *data.get_temp_mut_or_insert_with(hover_key, || now)
        } else {
            data.remove::<f64>(hover_key);
            now
        };
        let was_key = id.with("was_selected");
        let chosen_key = id.with("chosen_at");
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
    if motion <= 0.0 {
        return (Vec2::ZERO, 1.0, 0.0);
    }
    let (offset, scale, angle, busy) =
        icon_motion(section, response.hovered(), hover_for, chosen_for);
    if busy {
        ui.ctx().request_repaint();
    }
    (offset, scale, angle)
}

/// Who is using Heion here. True when it was pressed, which goes to the
/// profiles.
fn who(ui: &mut Ui, palette: &Palette, shown: &crate::profiles::Shown) -> bool {
    let Some(profile) = shown.registry.get(&shown.active) else {
        return false;
    };
    let name = profile.label();
    let (row, response) = ui.allocate_exact_size(vec2(ui.available_width(), 46.0), Sense::click());
    let label = tr("profiles-manage");
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label));
    let hover = glass::ease_out(ui.ctx().animate_bool_with_time(
        response.id,
        response.hovered(),
        palette.material.animation.min(0.12),
    ));
    if hover > 0.0 {
        ui.painter().rect_filled(
            row,
            palette.corner(Tier::Row),
            palette.surface_hover.gamma_multiply(hover),
        );
    }
    let photo = Rect::from_center_size(pos2(row.left() + 22.0, row.center().y), vec2(32.0, 32.0));
    super::super::paint_profile_avatar(ui, photo, shown, &profile.id, &name);
    let words = row
        .with_min_x(photo.right() + 11.0)
        .with_max_x(row.right() - 8.0);
    crate::overlay_glass::row_label(
        ui,
        words
            .with_max_y(row.center().y + 3.0)
            .translate(vec2(0.0, 1.0)),
        &name,
        FontId::proportional(14.0),
        palette.text,
    );
    crate::overlay_glass::row_label(
        ui,
        words.with_min_y(row.center().y - 1.0),
        tr("profiles-in-use"),
        FontId::proportional(12.0),
        palette.text_muted,
    );
    if response.has_focus() {
        icons::paint_focus(ui, palette, row, Tier::Row);
    }
    response.on_hover_cursor(CursorIcon::PointingHand).clicked()
}

/// The version of Heion and where its updates stand, at the foot of the
/// rail, with a button to look for one. True when the words were pressed,
/// which goes to Updates.
fn version(
    ui: &Ui,
    palette: &Palette,
    foot: Rect,
    updates: &crate::updates::Snapshot,
    actions: &mut Vec<UiAction>,
) -> bool {
    use crate::updates::Status;
    ui.painter().hline(
        foot.x_range(),
        foot.top(),
        Stroke::new(1.0, palette.border.gamma_multiply(0.75)),
    );
    let button =
        Rect::from_center_size(pos2(foot.right() - 20.0, foot.center().y), vec2(32.0, 32.0));
    let words = foot.shrink2(vec2(0.0, 6.0)).with_max_x(button.left() - 4.0);
    let response = ui
        .interact(words, Id::unique("heion_rail_version"), Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand);
    let name = format!(
        "{} {}",
        heion_core::APP_NAME,
        crate::updates::installed_version()
    );
    let state = update_state(updates.status, palette);
    let below = state.map_or(
        concat!("Servo ", env!("HEION_SERVO_VERSION")),
        |(label, _)| label,
    );
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::Role::Button, true, format!("{name} · {below}"))
    });
    let hover = glass::ease_out(ui.ctx().animate_bool_with_time(
        response.id,
        response.hovered(),
        palette.material.animation.min(0.12),
    ));
    if hover > 0.0 {
        ui.painter().rect_filled(
            words,
            palette.corner(Tier::Row),
            palette.surface_hover.gamma_multiply(hover),
        );
    }
    let text = words.with_min_x(words.left() + 9.0);
    crate::overlay_glass::row_label(
        ui,
        text.with_max_y(words.center().y + 3.0),
        &name,
        FontId::proportional(13.0),
        palette.text,
    );
    let mut line = text.with_min_y(words.center().y - 1.0);
    if let Some((_, colour)) = state {
        ui.painter()
            .circle_filled(pos2(line.left() + 3.5, line.center().y), 3.5, colour);
        line.min.x += 13.0;
    }
    crate::overlay_glass::row_label(
        ui,
        line,
        below,
        FontId::proportional(12.0),
        palette.text_muted,
    );
    if response.has_focus() {
        icons::paint_focus(ui, palette, words, Tier::Row);
    }

    // Check for updates from here. Where this build cannot update itself,
    // the button opens the release notes instead, which say how.
    let check = ui.interact(
        button,
        Id::unique("heion_version_card_update"),
        Sense::click(),
    );
    let checking = matches!(updates.status, Status::Checking);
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
        painter.add(Shape::line(arc, Stroke::new(1.8, palette.accent_ink())));
        ui.ctx().request_repaint();
    } else {
        icons::paint_icon_button(ui, &check, Icon::Sync, 16.0, palette);
    }
    let label = if updates.can_check {
        tr("updates-check")
    } else {
        tr("updates-release-notes")
    };
    check.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label));
    if crate::overlay_glass::tooltip(check, palette, label).clicked() && !checking {
        actions.push(if updates.can_check {
            UiAction::CheckForUpdates
        } else {
            UiAction::OpenUpdates
        });
    }
    response.clicked()
}

/// How a section's icon moves: `hovered_for` seconds into a hover, and
/// `chosen_for` seconds after the section was chosen. Returns how far it is
/// moved, its scale and turn, and whether it is still moving.
fn icon_motion(
    section: SettingsSection,
    hovered: bool,
    hovered_for: f32,
    chosen_for: f32,
) -> (Vec2, f32, f32, bool) {
    use SettingsSection as S;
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
            // Round, as a check for updates goes.
            S::Updates => angle = t * 3.6,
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
            S::Updates => angle += eased * TAU,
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
