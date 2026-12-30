//! The ways to choose in Settings: a row with its options in view, a picture
//! of each, and a list with a way to take a thing off it.

use super::*;
use crate::settings::Layout;
use crate::site_permissions::{Decision, Kind};
use crate::widgets::Controls as _;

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

/// The options side by side, as wide as the longest of them asks for, so
/// that none wraps while there is room. True when it moved.
fn options_in_view<T: PartialEq + Copy>(
    ui: &mut Ui,
    palette: &Palette,
    value: &mut T,
    options: &[T],
    label: impl Fn(T) -> &'static str,
) -> bool {
    let widest = options
        .iter()
        .map(|&option| {
            ui.painter()
                .layout_no_wrap(
                    label(option).to_owned(),
                    FontId::proportional(12.5),
                    palette.text,
                )
                .size()
                .x
        })
        .fold(0.0, f32::max);
    let natural = (widest + 30.0) * options.len() as f32;
    // What is left on this line, also where the row may take another.
    let room = ui.available_size_before_wrap().x.floor();
    let size = vec2(natural.min(room), 34.0);
    let down = egui::Layout::top_down(egui::Align::Min);
    ui.allocate_ui_with_layout(size, down, |ui| choose(ui, palette, value, options, label))
        .inner
}

/// A row with a few options, all of them in view. True when it moved.
pub(super) fn choice_row<T: PartialEq + Copy>(
    ui: &mut Ui,
    palette: &Palette,
    title: &str,
    description: Option<&str>,
    value: &mut T,
    options: &[T],
    label: impl Fn(T) -> &'static str,
) -> bool {
    let mut moved = false;
    setting_row(ui, palette, title, description, |ui| {
        moved = options_in_view(ui, palette, value, options, label);
    });
    moved
}

/// A row with a slider and its reading. True once there is a value to keep.
///
/// The reading is painted after the slider has run: on a drag the two are
/// otherwise a frame apart, and a number trails the handle it belongs to.
pub(super) fn slider_row(
    ui: &mut Ui,
    palette: &Palette,
    title: &str,
    value: &mut f32,
    range: std::ops::RangeInclusive<f32>,
    reading: impl Fn(f32) -> String,
) -> bool {
    let mut settled = false;
    setting_row(ui, palette, title, None, |ui| {
        let size = vec2(220.0_f32.min(ui.available_width() - 90.0), 30.0);
        let down = egui::Layout::top_down(egui::Align::Min);
        ui.allocate_ui_with_layout(size, down, |ui| {
            settled = widgets::slider(ui, value, range, palette).settled;
        });
        ui.label(
            RichText::new(reading(*value))
                .size(12.5)
                .color(palette.text_muted),
        );
    });
    settled
}

/// A choice shown as a picture with its name under it. The picture lifts
/// under the pointer, and the one in force has a ring of the accent. `paint`
/// is told where it goes and how far to act itself out. True when another one
/// was chosen.
pub(super) fn picture_choice(
    ui: &mut Ui,
    palette: &Palette,
    width: f32,
    selected: bool,
    label: &str,
    paint: impl FnOnce(&egui::Painter, Rect, f32),
) -> bool {
    let picture = vec2(width, (width * 0.6).round());
    let (room, response) = ui.allocate_exact_size(picture + vec2(0.0, 32.0), Sense::click());
    response
        .widget_info(|| egui::WidgetInfo::selected(egui::Role::RadioButton, true, selected, label));
    let motion = palette.material.animation;
    let ease = |name: &str, on: bool, seconds: f32| {
        glass::ease_out(
            ui.ctx()
                .animate_bool_with_time(response.id.with(name), on, seconds),
        )
    };
    let lit = ease("selected", selected, motion);
    let hover = ease("hover", response.hovered(), motion.min(0.16));
    let acting = ease("acting", response.hovered(), motion * 2.0);
    let at = Rect::from_min_size(room.min, picture).translate(vec2(0.0, -3.0 * hover));
    let radius = super::setup::sketch_radius(palette, width);
    let painter = ui.painter();
    let shade = egui::Color32::from_black_alpha(if palette.dark { 90 } else { 38 });
    let under = at.translate(vec2(0.0, 5.0 + 2.0 * hover));
    // The shadow is only what is around it, and some of this one is seen.
    painter.rect_filled(under, radius, shade);
    painter.add(glass::shadow(
        under,
        radius,
        shade,
        14.0,
        glass::Inner::Under,
    ));
    paint(painter, at, acting);
    painter.rect_stroke(
        at,
        radius,
        Stroke::new(1.0, palette.hairline()),
        StrokeKind::Inside,
    );
    let ring = |out: f32, stroke: Stroke| {
        painter.rect_stroke(at.expand(out), radius + out, stroke, StrokeKind::Outside);
    };
    if lit > 0.0 {
        ring(2.0, Stroke::new(2.0, palette.accent.gamma_multiply(lit)));
    }
    if response.has_focus() {
        ring(5.5, Stroke::new(1.5, palette.accent_ink()));
    }
    let ink = theme::mix(palette.text_muted, palette.text, lit.max(hover));
    let weight = if selected { 600.0 } else { 400.0 };
    let name = painter.layout_job(weighted(label, 13.0, weight, ink));
    painter.galley(
        pos2(room.center().x, room.bottom() - 12.0) - name.size() * 0.5,
        name,
        ink,
    );
    response.on_hover_cursor(CursorIcon::PointingHand).clicked() && !selected
}

/// How wide each of `count` pictures is, side by side with `gap` between
/// them, and no wider than `most`.
pub(super) fn picture_width(ui: &Ui, count: usize, gap: f32, most: f32) -> f32 {
    let count = count as f32;
    ((ui.available_width() - gap * (count - 1.0)) / count)
        .floor()
        .clamp(1.0, most)
}

/// A small window of Heion laid out as `layout` in the colours of `shown`,
/// with the start page as it is set now in it.
pub(super) fn window_sketch(
    painter: &egui::Painter,
    chrome: &ChromeContext,
    shown: &Palette,
    at: Rect,
    layout: Layout,
    acting: f32,
) {
    let background = chrome.background();
    let photo = chrome.wallpaper.photo();
    super::setup::layout_sketch(
        painter,
        shown,
        at,
        layout,
        acting,
        crate::newtab_hero::bare_ink(shown, background.pictured(shown.dark)),
        |painter, page, corners| {
            crate::newtab::paint_thumbnail(
                painter,
                page,
                corners,
                shown,
                background,
                photo.as_ref(),
            );
        },
    );
}

/// One thing kept about a site, in the words of its row.
pub(super) struct Kept {
    /// Whose it is.
    pub name: String,
    pub detail: String,
    /// What the button that takes it away says.
    pub remove: String,
}

/// Keep the original index, since removal is applied to the unfiltered list.
fn matching_records(kept: &[Kept], filter: &str) -> Vec<usize> {
    let query = filter.to_lowercase();
    let words: Vec<_> = query.split_whitespace().collect();
    if words.is_empty() {
        return (0..kept.len()).collect();
    }
    kept.iter()
        .enumerate()
        .filter_map(|(index, record)| {
            let name = record.name.to_lowercase();
            let detail = record.detail.to_lowercase();
            words
                .iter()
                .all(|&word| name.contains(word) || detail.contains(word))
                .then_some(index)
        })
        .collect()
}

/// The things kept, each with a button that takes it away: which one was.
pub(super) fn kept_list(
    ui: &mut Ui,
    palette: &Palette,
    tab: Option<TabId>,
    kept: &[Kept],
) -> Option<usize> {
    let mut gone = None;
    kept_rows(ui, palette, tab, kept, |ui, index| {
        if kept_row(ui, palette, &kept[index]) {
            gone = Some(index);
        }
    });
    gone
}

/// Only filter records inside their own card, never in the Settings index.
/// The query and disclosure are transient and scoped to the current tab.
/// `row` draws one of them, by its place in the unfiltered list.
pub(super) fn kept_rows(
    ui: &mut Ui,
    palette: &Palette,
    tab: Option<TabId>,
    kept: &[Kept],
    mut row: impl FnMut(&mut Ui, usize),
) {
    const FEW: usize = 6;
    let ctx = ui.ctx().clone();
    let id = ui.scope_id().with(("kept", tab));
    let mut filter = ctx
        .data(|data| data.get_temp::<String>(id))
        .unwrap_or_default();
    if kept.is_empty() {
        ctx.data_mut(|data| {
            data.remove::<String>(id);
            data.remove::<bool>(id.with("all"));
        });
        return;
    }
    let previous = filter.clone();
    ui.add_space(6.0);
    ui.push_id(id, |ui| {
        builtin_search(
            ui,
            palette,
            "record_filter",
            &mut filter,
            tr("settings-record-filter"),
        );
    });
    ui.add_space(4.0);
    let listed = matching_records(kept, &filter);
    if filter != previous {
        ctx.data_mut(|data| {
            data.insert_temp(id, filter);
            data.remove::<bool>(id.with("all"));
        });
    }
    if listed.is_empty() {
        note(ui, palette, tr("find-no-matches"));
        return;
    }
    let all = ctx
        .data(|data| data.get_temp::<bool>(id.with("all")))
        .unwrap_or_default();
    let long = listed.len() > FEW + 2;
    let shown = if long && !all { FEW } else { listed.len() };
    for &index in &listed[..shown] {
        ui.push_id(index, |ui| row(ui, index));
    }
    if long {
        let label = if all {
            tr("settings-show-fewer").to_owned()
        } else {
            crate::l10n::message("settings-show-all", [("count", listed.len().into())])
        };
        row_divider(ui, palette);
        ui.add_space(4.0);
        if ui.press(label).clicked() {
            ctx.data_mut(|data| data.insert_temp(id.with("all"), !all));
        }
    }
}

/// The button at the end of a row that takes it off its list. True when it
/// was pressed.
fn remove_button(ui: &Ui, palette: &Palette, button: Rect, kept: &Kept) -> bool {
    let id = ui.scope_id().with(("remove", &kept.name));
    let response = ui.interact(button, id, Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &kept.remove));
    icons::paint_icon_button(ui, &response, Icon::Trash, 14.0, palette);
    crate::overlay_glass::tooltip(response, palette, &kept.remove).clicked()
}

/// What a person did to a site's row in the permissions list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum PermissionChange {
    Choose(Decision),
    Forget,
}

/// What one site may do: the three choices, and a way to take the site off
/// the list.
pub(super) fn permission_row(
    ui: &mut Ui,
    palette: &Palette,
    kept: &Kept,
    (kind, mut decision): (Kind, Decision),
) -> Option<PermissionChange> {
    let mut change = None;
    setting_row(ui, palette, &kept.name, Some(kind.label()), |ui| {
        // Placed from the right, but reached with Tab after the choices.
        let (button, _) = ui.allocate_exact_size(vec2(28.0, 28.0), Sense::hover());
        let choices = &Decision::CHOICES;
        if options_in_view(ui, palette, &mut decision, choices, Decision::choice) {
            change = Some(PermissionChange::Choose(decision));
        }
        // In a narrow row the choices can take two lines: stay beside them.
        let beside = pos2(button.center().x, ui.min_rect().center().y);
        let button = Rect::from_center_size(beside, button.size());
        if remove_button(ui, palette, button, kept) {
            change = Some(PermissionChange::Forget);
        }
    });
    change
}

fn kept_row(ui: &mut Ui, palette: &Palette, kept: &Kept) -> bool {
    let Kept { name, detail, .. } = kept;
    on_row(ui, palette, name, Some(detail), |ui| {
        let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), 34.0), Sense::hover());
        let button =
            Rect::from_center_size(pos2(row.right() - 13.0, row.center().y), vec2(28.0, 28.0));
        let mut job = egui::text::LayoutJob::simple_singleline(
            detail.clone(),
            FontId::proportional(12.5),
            palette.text_muted,
        );
        job.wrap = egui::text::TextWrapping::truncate_at_width(row.width() * 0.5);
        let detail = ui.painter().layout_job(job);
        let from = button.left() - 8.0 - detail.size().x;
        crate::overlay_glass::row_label(
            ui,
            row.with_max_x(from - 12.0),
            name,
            FontId::proportional(13.5),
            palette.text,
        );
        ui.painter().galley(
            pos2(from, row.center().y - detail.size().y * 0.5),
            detail,
            palette.text_muted,
        );
        remove_button(ui, palette, button, kept)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_local_filter_keeps_the_original_record_indices() {
        let records = ["Pia", "Aki", "Amélie"].map(|name| Kept {
            name: "Example.com".into(),
            detail: name.into(),
            remove: "Forget".into(),
        });
        assert_eq!(matching_records(&records, "   "), [0, 1, 2]);
        assert_eq!(matching_records(&records, "example  MÉLIE"), [2]);
        assert_eq!(matching_records(&records, "aki"), [1]);
        assert!(matching_records(&records, "forget").is_empty());
    }

    #[test]
    fn a_site_is_changed_by_pointer_or_keyboard_in_a_wide_or_narrow_row() {
        use egui::{Event, Modifiers, PointerButton, RawInput};
        for width in [640.0, 260.0] {
            let ctx = egui::Context::default();
            crate::redraw::install_fonts(&ctx);
            let palette = theme::resolve(
                ThemeMode::Dark,
                true,
                AccentColor::Sky,
                &theme::Appearance::default(),
            );
            let kept = Kept {
                name: "conference.meet.example".into(),
                detail: String::new(),
                remove: "Forget Camera".into(),
            };
            let draw = |events: Vec<Event>| {
                let (mut change, mut wide) = (None, 0.0);
                let input = RawInput {
                    events,
                    ..Default::default()
                };
                let mut output = ctx.run_ui(input, |ui| {
                    ui.set_width(width);
                    let now = (Kind::Camera, Decision::Ask);
                    change = permission_row(ui, &palette, &kept, now);
                    wide = ui.min_rect().width();
                });
                output.textures_delta.clear();
                (change, output, wide)
            };
            // Where the control goes is settled once it has been drawn.
            draw(vec![]);
            draw(vec![]);
            assert!(draw(vec![]).2 <= width + 1.0, "{width}");
            for (decision, expected) in [
                (Decision::Allow, Some(Decision::Allow)),
                (Decision::Ask, None),
                (Decision::Block, Some(Decision::Block)),
            ] {
                let (_, output, _) = draw(vec![]);
                let pos = output
                    .shapes
                    .iter()
                    .find_map(|shape| match &shape.shape {
                        Shape::Text(text) if text.galley.text() == decision.choice() => {
                            Some(text.pos + text.galley.size() * 0.5)
                        },
                        _ => None,
                    })
                    .expect("every choice is in view");
                let click = |pressed| Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed,
                    modifiers: Modifiers::NONE,
                };
                draw(vec![Event::PointerMoved(pos), click(true)]);
                let (change, ..) = draw(vec![click(false)]);
                assert_eq!(change, expected.map(PermissionChange::Choose), "{width}");
            }
            ctx.memory_mut(|memory| memory.stop_text_input());
            let press = |key| {
                let (change, ..) = draw(vec![Event::Key {
                    key,
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers: Modifiers::NONE,
                }]);
                change
            };
            for expected in [
                Some(PermissionChange::Choose(Decision::Block)),
                None,
                Some(PermissionChange::Choose(Decision::Allow)),
                Some(PermissionChange::Forget),
            ] {
                press(Key::Tab);
                assert_eq!(press(Key::Enter), expected, "{width}");
            }
        }
    }
}
