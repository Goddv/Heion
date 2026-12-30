//! Settings navigation. The rail and the compact menu share one order.

use super::*;
use crate::state::{SettingsNavigation, SettingsSection};

/// The number of search results in each section.
pub(super) type Found = [usize; SettingsSection::ALL.len()];

/// How wide the rail is, and how far the cards stand from it.
pub(super) const WIDTH: f32 = 216.0;
pub(super) const GAP: f32 = 36.0;

/// Leave space for Find, the active profile and eight 32-point rows.
pub(super) const LEAST: f32 = 386.0;

const GROUPS: [SettingsSection; 3] = [
    SettingsSection::General,
    SettingsSection::Privacy,
    SettingsSection::About,
];

pub(super) fn icon_of(section: SettingsSection) -> Icon {
    match section {
        SettingsSection::Profiles => Icon::UserCircle,
        SettingsSection::General => Icon::Gear,
        SettingsSection::NewTab => Icon::Home,
        SettingsSection::Appearance => Icon::Palette,
        SettingsSection::Sidebar => Icon::Sidebar,
        SettingsSection::Privacy => Icon::ShieldCheck,
        SettingsSection::Passwords => Icon::Lock,
        SettingsSection::Websites => Icon::Globe,
        SettingsSection::About => Icon::Info,
    }
}

/// Keep every destination visible. The optional version footer is the
/// first thing to give way when there is less room under the search field.
fn layout(space: Rect) -> ([Rect; SettingsSection::ALL.len()], bool) {
    const PROFILE: f32 = 48.0;
    const FOOT: f32 = 74.0;
    let apart = if space.height() > 432.0 { 13.0 } else { 7.0 };
    let room = space.height() - PROFILE - apart * GROUPS.len() as f32;
    let each = |room: f32| (room / (SettingsSection::ALL.len() - 1) as f32 - 1.0).floor();
    let foot = each(room - FOOT) >= 32.0;
    let high = each(if foot { room - FOOT } else { room }).min(37.0);
    let mut top = space.top();
    let rows = SettingsSection::ALL.map(|section| {
        if GROUPS.contains(&section) {
            top += apart;
        }
        let height = if section == SettingsSection::Profiles {
            PROFILE
        } else {
            high
        };
        let row = Rect::from_min_size(pos2(space.left(), top), vec2(space.width(), height));
        top = row.bottom() + 1.0;
        row
    });
    (rows, foot)
}

/// The glass, border and keyboard focus travel on one path. Only the small
/// light inside the glass leads it, by at most three points.
#[derive(Clone, Copy)]
struct Slide {
    from: Rect,
    to: Rect,
    start: f64,
    lead: f32,
}

impl Slide {
    fn at(self, t: f32) -> (Rect, f32) {
        let eased = t * t * (3.0 - 2.0 * t);
        let rect = Rect::from_min_max(
            self.from.min.lerp(self.to.min, eased),
            self.from.max.lerp(self.to.max, eased),
        );
        let distance = self.to.center().y - self.from.center().y;
        let lead =
            self.lead * (1.0 - eased) + (distance * 0.065).clamp(-3.0, 3.0) * (4.0 * t * (1.0 - t));
        (rect, lead.clamp(-3.0, 3.0))
    }
}

fn slide(ctx: &egui::Context, id: Id, to: Rect, duration: f32) -> (Rect, f32) {
    let now = ctx_time(ctx);
    let still = Slide {
        from: to,
        to,
        start: now,
        lead: 0.0,
    };
    let mut slide = ctx.data(|d| d.get_temp::<Slide>(id)).unwrap_or(still);
    let t = if duration > 0.0 {
        ((now - slide.start) / f64::from(duration)).clamp(0.0, 1.0) as f32
    } else {
        slide = still;
        1.0
    };
    let (rect, lead) = slide.at(t);
    if slide.to != to {
        // A second click can reverse the slide before it has settled.
        slide = Slide {
            from: rect,
            lead,
            ..still
        };
    }
    if rect != to || lead != 0.0 {
        ctx.request_repaint();
    }
    ctx.data_mut(|d| d.insert_temp(id, slide));
    (rect, lead)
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
    nav: &mut SettingsNavigation,
) -> bool {
    let mut ui = area.new_child(egui::UiBuilder::new().max_rect(rect));
    // Search heads the rail, as it does in System Settings: it looks through
    // every section, so it belongs above them, not inside one.
    builtin_search(
        &mut ui,
        palette,
        "settings_search",
        &mut nav.page.query,
        tr("settings-find"),
    );
    ui.add_space(10.0);
    let (rows, foot) = layout(rect.with_min_y(ui.cursor().top()));
    // Resolve focus and selection before painting any of the rows. Arrow
    // keys must work the same way in both directions.
    let responses = SettingsSection::ALL.map(|section| {
        let id = ui.scope_id().with(("section", section));
        ui.interact(rows[section as usize], id, Sense::click())
            .on_hover_cursor(CursorIcon::PointingHand)
    });
    let mut chosen = navigate(&ui, &responses);
    let now = chosen.unwrap_or(nav.page.section);
    let found = found.filter(|_| chosen.is_none());
    let shown = found.is_none().then_some(now);
    let duration = palette.material.animation;
    let id = ui.scope_id().with("plate");
    let origin = rect.min.to_vec2();
    let (plate, lead) = slide(
        ui.ctx(),
        id,
        rows[now as usize].translate(-origin),
        duration * 1.5,
    );
    let plate = plate.translate(origin);
    let there = glass::ease_out(ui.ctx().animate_bool_with_time(
        id.with("there"),
        shown.is_some(),
        duration,
    ));
    afterglow::sliding_selection(&ui, plate, palette, there, lead);
    for (index, response) in responses.iter().enumerate() {
        let section = SettingsSection::ALL[index];
        let look = Look {
            selected: shown == Some(section),
            found: found.map(|found| found[index]),
            plate,
        };
        item(&ui, palette, section, response, look, chrome.profiles);
    }
    if foot {
        let foot = rect.with_min_y(rect.bottom() - 60.0);
        if version(&ui, palette, foot, chrome.updates, actions) {
            chosen = Some(SettingsSection::About);
        }
    }
    choose_section(nav, chosen)
}

/// In a narrow or short window, keep the full category name in a single
/// control and let its menu scroll within the window.
pub(super) fn draw_narrow(
    ui: &mut Ui,
    nav: &mut SettingsNavigation,
    palette: &Palette,
    found: Option<Found>,
) -> bool {
    let now = nav.page.section;
    let chosen = category_picker(ui, palette, now, found);
    choose_section(nav, chosen)
}

fn category_picker(
    ui: &mut Ui,
    palette: &Palette,
    now: SettingsSection,
    found: Option<Found>,
) -> Option<SettingsSection> {
    let mut chosen = None;
    let height = (ui.available_height() - 54.0).clamp(64.0, 360.0);
    let icon = |glyph| {
        egui::Atom::paint(Vec2::splat(16.0), move |ui, args| {
            icons::draw_icon(ui.painter(), args.rect, glyph, args.fallback_text_color);
        })
    };
    let (glyph, label) = if found.is_some() {
        (Icon::Search, tr("settings-search-results"))
    } else {
        (icon_of(now), now.label())
    };
    let response = egui::ComboBox::from_id_salt("settings_category")
        .selected_text((icon(glyph), label))
        .width(ui.available_width())
        .height(height)
        .wrap()
        .show_glass(ui, |ui| {
            ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Wrap);
            ui.with_layout(egui::Layout::top_down_justified(egui::Align::Min), |ui| {
                for (index, section) in SettingsSection::ALL.into_iter().enumerate() {
                    let name = match found.map(|counts| counts[index]) {
                        Some(n) if n > 0 => format!("{} · {n}", section.label()),
                        _ => section.label().to_owned(),
                    };
                    let selected = found.is_none() && section == now;
                    let row = ui.selectable_label(selected, (icon(icon_of(section)), name));
                    if row.gained_focus() {
                        row.scroll_to_me_animation(None, egui::style::ScrollAnimation::none());
                    }
                    if row.clicked() {
                        chosen = Some(section);
                        ui.close();
                    }
                }
            });
        })
        .response;
    if response.has_focus() {
        icons::paint_focus(ui, palette, response.rect, Tier::Control);
    }
    chosen
}

/// Go to a section, which ends a search.
fn choose_section(nav: &mut SettingsNavigation, chosen: Option<SettingsSection>) -> bool {
    if let Some(section) = chosen {
        nav.open(section, None);
    }
    chosen.is_some()
}

/// A pointer press keeps arrow navigation available without painting a
/// second, fixed focus ring. A previous row can report lost focus for two
/// frames, so only the current owner can clear the pointer marker.
fn navigate(ui: &Ui, responses: &[egui::Response]) -> Option<SettingsSection> {
    let pressed = ui.scope_id().with("rail_pointer");
    let mut chosen = None;
    for (index, response) in responses.iter().enumerate() {
        if response.clicked_by(egui::PointerButton::Primary) {
            response.request_focus();
            ui.ctx().data_mut(|d| d.insert_temp(pressed, response.id));
        } else if response.lost_focus() {
            ui.ctx().data_mut(|d| {
                if d.get_temp::<Id>(pressed) == Some(response.id) {
                    d.remove::<Id>(pressed);
                }
            });
        }
        if response.clicked() {
            chosen = Some(SettingsSection::ALL[index]);
        } else if let Some(along) = arrows(ui, response.id) {
            let next = (index + along) % responses.len();
            responses[next].request_focus();
            ui.ctx().data_mut(|d| d.remove::<Id>(pressed));
            chosen = Some(SettingsSection::ALL[next]);
        }
    }
    chosen
}

/// How one section is drawn.
struct Look {
    selected: bool,
    found: Option<usize>,
    plate: Rect,
}

fn item(
    ui: &Ui,
    palette: &Palette,
    section: SettingsSection,
    response: &egui::Response,
    look: Look,
    profiles: &crate::profiles::Shown,
) {
    let id = response.id;
    let row = response.rect;
    let label = section.label();
    let profile = (section == SettingsSection::Profiles)
        .then(|| profiles.registry.get(&profiles.active))
        .flatten()
        .map(crate::profiles::Profile::label);
    response.widget_info(|| {
        let accessible = profile
            .as_ref()
            .map_or_else(|| label.to_owned(), |name| format!("{label} · {name}"));
        egui::WidgetInfo::selected(egui::Role::Tab, true, look.selected, accessible)
    });
    let motion = palette.material.animation;
    let ease = |name: &str, on: bool| {
        glass::ease_out(ui.ctx().animate_bool_with_time(id.with(name), on, motion))
    };
    let mut chosen = ease("selected", look.selected);
    if look.selected {
        // Bring up the accent on the icon as the glass reaches it.
        let distance = (row.center().y - look.plate.center().y).abs();
        chosen *= glass::ease_out((1.0 - distance / row.height()).max(0.0));
    }
    let hover = ease("hovered", response.hovered() && !look.selected);
    let empty = ease(
        "empty",
        look.found == Some(0) && !response.hovered() && !response.has_focus(),
    );
    let painter = ui.painter();
    if hover > 0.0 && !look.selected {
        painter.rect_filled(
            row,
            palette.corner(Tier::Row),
            palette.surface_hover.gamma_multiply(hover),
        );
    }

    let mut right = row.right() - 8.0;
    if let Some(found) = look.found.filter(|&found| found > 0) {
        let fill = theme::mix(palette.bg, palette.active, chosen);
        let count_ink = theme::contrasting_ink(fill, palette.accent_ink(), 4.5);
        let count =
            painter.layout_no_wrap(found.to_string(), FontId::proportional(12.0), count_ink);
        right -= count.size().x + 4.0;
        painter.galley(
            pos2(right, row.center().y - count.size().y * 0.5),
            count,
            count_ink,
        );
    }
    // Empty sections still navigate. Distinguish matches by emphasis
    // without reducing the opacity of a working control.
    let rest = theme::mix(palette.text, palette.text_muted, empty);
    let words = row.with_min_x(row.left() + 44.0).with_max_x(right);
    let ink = theme::mix(rest, palette.text, chosen);
    if let Some(name) = profile {
        let photo =
            Rect::from_center_size(pos2(row.left() + 22.0, row.center().y), Vec2::splat(30.0));
        super::super::paint_profile_avatar(ui, photo, profiles, &profiles.active, &name);
        crate::overlay_glass::row_label(
            ui,
            words.with_max_y(row.center().y + 6.0),
            label,
            FontId::proportional(13.5),
            ink,
        );
        crate::overlay_glass::row_label(
            ui,
            words.with_min_y(row.center().y - 6.0),
            &name,
            FontId::proportional(12.0),
            palette.text_muted,
        );
    } else {
        // The icon stands on a small pane, which takes the accent as the plate
        // arrives under it.
        let pane = Rect::from_center_size(
            pos2(row.left() + 22.0, row.center().y),
            Vec2::splat((row.height() - 5.0).min(26.0)),
        );
        let radius = palette.rounding(Tier::Control, pane);
        if chosen < 1.0 {
            painter.rect_filled(
                pane,
                radius,
                palette.text.gamma_multiply(0.055 * (1.0 - chosen)),
            );
        }
        if chosen > 0.0 {
            crate::widgets::paint_accent(painter, pane, radius, palette, 0.0, chosen);
        }
        let (offset, scale, angle) = acting(ui, id, section, response, look.selected, motion);
        icons::draw_icon_turned(
            painter,
            pane.center() + offset,
            15.0,
            icon_of(section),
            theme::mix(rest, palette.ink_on(palette.accent).0, chosen),
            scale,
            angle,
        );

        crate::overlay_glass::row_label(ui, words, label, FontId::proportional(13.5), ink);
    }
    let pressed = ui.scope_id().with("rail_pointer");
    if response.has_focus() && ui.ctx().data(|d| d.get_temp::<Id>(pressed)) != Some(id) {
        // Tab can focus an unselected item. Its ring stays on the item until activation.
        let focus = if look.selected { look.plate } else { row };
        icons::paint_focus(ui, palette, focus, Tier::Row);
    }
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

/// The version of Heion and where its updates stand, at the foot of the
/// rail, with a button to look for one. True when the words were pressed,
/// which goes to About & Updates.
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
    if checking && palette.material.animation > 0.0 {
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
            S::Passwords => {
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
            S::Websites => angle = (t * 3.2).sin() * 0.22 * grow,
            S::Privacy | S::Profiles => scale += (t * 2.5).sin() * 0.07 * grow,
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
            S::Appearance | S::Websites => angle += spring * 0.6,
            S::Passwords => offset.x += (chosen * 40.0).sin() * 2.5 * (1.0 - chosen),
            S::Sidebar => offset.x += spring * 4.0,
            S::About => offset.y -= spring * 4.0,
            S::NewTab | S::Privacy | S::Profiles => scale += 0.15 * spring,
        }
    }
    (
        offset,
        scale,
        angle,
        grow > 0.0 || (0.0..1.0).contains(&chosen),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rail_keeps_the_profile_and_last_category_clear_of_the_footer() {
        assert_eq!(SettingsSection::ALL[0], SettingsSection::Profiles);
        assert_eq!(SettingsSection::ALL.last(), Some(&SettingsSection::About));
        let mut had_footer = false;
        for height in (LEAST as usize)..=800 {
            // Search field, item spacing and the gap above Profiles.
            let start = 38.0 + 5.0 + 10.0;
            let space = Rect::from_min_max(pos2(0.0, start), pos2(WIDTH, height as f32));
            let (rows, footer) = layout(space);
            assert!(
                rows.iter()
                    .all(|r| r.height() >= 32.0 && space.contains_rect(*r))
            );
            assert!(rows.windows(2).all(|pair| pair[0].bottom() < pair[1].top()));
            assert!(!had_footer || footer);
            if footer {
                assert!(rows.last().unwrap().bottom() < space.bottom() - 60.0);
            }
            had_footer = footer;
        }
        assert!(had_footer);
    }

    #[test]
    fn pointer_focus_stays_with_the_clicked_row_until_keyboard_navigation() {
        use SettingsSection::{About, General, NewTab};
        use egui::{Event, Modifiers, PointerButton, RawInput};

        let ctx = egui::Context::default();
        let screen = Rect::from_min_size(egui::Pos2::ZERO, vec2(320.0, 560.0));
        let (rows, _) = layout(Rect::from_min_size(pos2(20.0, 30.0), vec2(WIDTH, 480.0)));
        let frame = |events| {
            let input = RawInput {
                screen_rect: Some(screen),
                events,
                ..Default::default()
            };
            let mut state = (None, None, None);
            let mut output = ctx.run_ui(input, |ui| {
                let responses = SettingsSection::ALL.map(|section| {
                    let id = ui.scope_id().with(("section", section));
                    ui.interact(rows[section as usize], id, Sense::click())
                });
                let chosen = navigate(ui, &responses);
                let pointer = ctx.data(|d| d.get_temp::<Id>(ui.scope_id().with("rail_pointer")));
                let section_for = |id| {
                    responses
                        .iter()
                        .position(|r| Some(r.id) == id)
                        .map(|index| SettingsSection::ALL[index])
                };
                state = (
                    chosen,
                    section_for(ui.memory(egui::Memory::focused)),
                    section_for(pointer),
                );
            });
            output.textures_delta.clear();
            state
        };

        // Hit testing uses the previous pass. Exercise both orders of the old and
        // new rows, including the two passes where egui still reports lost focus.
        frame(vec![]);
        for section in [General, About, General] {
            let pos = rows[section as usize].center();
            let button = |pressed| Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            };
            assert_eq!(frame(vec![Event::PointerMoved(pos), button(true)]).0, None);
            let here = Some(section);
            assert_eq!(frame(vec![button(false)]), (here, here, here));
            for _ in 0..2 {
                assert_eq!(frame(vec![]), (None, here, here));
            }
        }

        // Arrow keys select once and expose the keyboard ring. Tab moves only
        // the ring, leaving activation to Enter.
        for (key, chosen, focused) in [
            (Key::ArrowDown, Some(NewTab), NewTab),
            (Key::ArrowUp, Some(General), General),
            (Key::Tab, None, NewTab),
            (Key::Enter, Some(NewTab), NewTab),
        ] {
            let event = |pressed| Event::Key {
                key,
                physical_key: None,
                pressed,
                repeat: false,
                modifiers: Modifiers::NONE,
            };
            assert_eq!(frame(vec![event(true)]), (chosen, Some(focused), None));
            assert_eq!(frame(vec![event(false)]), (None, Some(focused), None));
        }
    }

    #[test]
    fn interrupted_slide_keeps_the_plate_and_light_together_until_motion_is_disabled() {
        let ctx = egui::Context::default();
        let id = Id::unique("test_rail_slide");
        let (rows, _) = layout(Rect::from_min_size(egui::Pos2::ZERO, vec2(WIDTH, 480.0)));
        let top = rows[SettingsSection::Profiles as usize];
        let bottom = rows[SettingsSection::About as usize];
        let frame = |time, target, duration| {
            let input = egui::RawInput {
                time: Some(time),
                ..Default::default()
            };
            let mut sample = (Rect::NOTHING, 0.0);
            let mut output = ctx.run_ui(input, |ui| {
                sample = slide(ui.ctx(), id, target, duration);
            });
            output.textures_delta.clear();
            sample
        };

        assert_eq!(frame(0.0, top, 0.25), (top, 0.0));
        assert_eq!(frame(0.25, bottom, 0.25), (top, 0.0));
        let (middle, lead) = frame(0.375, bottom, 0.25);
        assert!(top.bottom() < middle.top() && middle.bottom() < bottom.top());
        assert!(bottom.height() < middle.height() && middle.height() < top.height());
        assert!(lead > 0.0 && lead <= 3.0);

        // A reversal at this same instant must preserve both the moving edges
        // and the small offset of the light, even with unequal row heights.
        assert_eq!(frame(0.375, top, 0.25), (middle, lead));
        let (returning, lead) = frame(0.5, top, 0.25);
        assert!(top.top() < returning.top() && returning.top() < middle.top());
        assert!((-3.0..0.0).contains(&lead));
        assert_eq!(frame(0.625, top, 0.25), (top, 0.0));

        // Reduce Motion during a slide, retarget, then re-enable animation.
        frame(0.75, bottom, 0.25);
        assert_ne!(frame(0.8125, bottom, 0.25).1, 0.0);
        assert_eq!(frame(0.875, bottom, 0.0), (bottom, 0.0));
        assert_eq!(frame(0.9375, top, 0.0), (top, 0.0));
        assert_eq!(frame(1.0, top, 0.25), (top, 0.0));
    }

    #[test]
    fn compact_picker_fits_and_opens_from_the_keyboard() {
        let ctx = egui::Context::default();
        crate::redraw::install_fonts(&ctx);
        let palette = theme::resolve(
            theme::ThemeMode::Dark,
            true,
            theme::AccentColor::Blue,
            &theme::Appearance::default(),
        );
        theme::apply(&ctx, &palette);
        for key in [None, Some(Key::Tab), Some(Key::Enter)] {
            let input = egui::RawInput {
                events: key
                    .into_iter()
                    .map(|key| egui::Event::Key {
                        key,
                        physical_key: None,
                        pressed: true,
                        repeat: false,
                        modifiers: egui::Modifiers::NONE,
                    })
                    .collect(),
                ..Default::default()
            };
            let mut output = ctx.run_ui(input, |ui| {
                ui.set_width(230.0);
                ui.set_max_height(182.0);
                let chosen = category_picker(ui, &palette, SettingsSection::NewTab, None);
                assert!(chosen.is_none());
                assert!(ui.min_rect().width() <= 231.0);
            });
            output.textures_delta.clear();
        }
        assert!(egui::Popup::is_any_open(&ctx));
    }
}
