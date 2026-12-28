//! Consistent, palette-driven form controls. egui's stock checkbox, radio and
//! slider each carry their own visual language; these replace them with one
//! family of controls that matches the rest of the chrome — same radii,
//! same accent, same animation timings.

use egui::{
    Align2, Color32, CornerRadius, CursorIcon, FontId, Rect, Response, Role, Sense, Stroke,
    StrokeKind, Ui, WidgetInfo, pos2, vec2,
};

use crate::glass;
use crate::rim::{self, Light};
use crate::theme::{self, Palette};

/// Row height shared by every control, so stacked settings line up. The
/// material's, so a theme that wants roomier controls says so once.
const ROW_HEIGHT: f32 = crate::theme::Material::HEION.row_height;

/// How round a control of this height is: the field's corner, or a capsule
/// where the control is too low for it.
pub(crate) fn control_radius(rect: Rect) -> f32 {
    f32::from(theme::CORNERS.field).min(rect.height() * 0.5)
}

/// The edge of a control: a gloss along the top of it on dark glass, and the
/// pointer's light. `lit` is how much it shines by itself, for one that has
/// the keyboard.
pub(crate) fn outline(ui: &Ui, rect: Rect, radius: f32, lit: f32) {
    let visuals = ui.visuals();
    let dark = visuals.dark_mode;
    if dark && !visuals.extreme_bg_color.is_opaque() {
        rim::rest(ui.painter(), rect, radius, dark, false);
    }
    let lit = lit * if ui.is_enabled() { 1.0 } else { 0.0 };
    Light::of(ui.painter(), dark)
        .on(if ui.is_enabled() { 1.0 } else { 0.4 })
        .close()
        .over(ui.painter(), rect, radius, lit);
}

/// The edge of a text field, which shines while it has the keyboard.
pub(crate) fn outline_field(ui: &Ui, response: &Response, rect: Rect) {
    let lit = glass::ease_out(ui.ctx().animate_bool_with_time(
        response.id.with("lit"),
        response.has_focus(),
        ui.style().animation_time,
    ));
    outline(ui, rect, control_radius(rect), lit);
}

/// The surface of everything that is pressed: a field's film, or the accent
/// as a piece of coloured glass, `accent` of the way to it. `raised` is how
/// much the pointer has brought it up.
pub(crate) fn paint_control(
    ui: &Ui,
    rect: Rect,
    radius: f32,
    palette: &Palette,
    raised: f32,
    accent: f32,
) {
    let painter = ui.painter();
    if accent < 1.0 {
        let fill = palette
            .field_fill()
            .blend(palette.text.gamma_multiply(0.06 * raised));
        painter.rect(
            rect,
            radius,
            fill,
            Stroke::new(1.0, palette.hairline()),
            StrokeKind::Inside,
        );
    }
    if accent > 0.0 {
        paint_accent(painter, rect, radius, palette, raised, accent);
    }
    outline(ui, rect, radius, 0.0);
}

/// The knob of a switch or a slider.
fn paint_knob(
    painter: &egui::Painter,
    centre: egui::Pos2,
    radius: f32,
    palette: &Palette,
    hover: f32,
) {
    painter.circle_filled(
        centre,
        radius + 1.0 + hover,
        palette.shadow.gamma_multiply(0.5),
    );
    painter.circle(
        centre,
        radius + hover * 0.5,
        Color32::WHITE,
        Stroke::new(1.0, Color32::from_black_alpha(36)),
    );
}

/// The chosen part of a control and the button that goes ahead.
pub(crate) fn paint_accent(
    painter: &egui::Painter,
    rect: Rect,
    radius: f32,
    palette: &Palette,
    raised: f32,
    there: f32,
) {
    let towards = if raised < 0.0 {
        Color32::BLACK
    } else {
        Color32::WHITE
    };
    let fill = theme::mix(palette.accent, towards, 0.10 * raised.abs());
    painter.rect_filled(rect, radius, fill.gamma_multiply(there));
    if there > 0.99 && palette.translucency.is_translucent() {
        rim::rest(painter, rect, radius, palette.dark, palette.dark);
    }
}

/// The ink on [`paint_control`]'s surface.
pub(crate) fn control_ink(palette: &Palette, accent: f32) -> Color32 {
    theme::mix(palette.text, palette.ink_on(palette.accent).0, accent)
}

/// egui's own buttons with the edge every other control of Heion's has.
pub(crate) trait Controls {
    fn press<'a>(&mut self, text: impl egui::IntoAtoms<'a>) -> Response;
    fn press_if(&mut self, enabled: bool, button: egui::Button<'_>) -> Response;
}

impl Controls for Ui {
    fn press<'a>(&mut self, text: impl egui::IntoAtoms<'a>) -> Response {
        self.press_if(true, egui::Button::new(text))
    }

    fn press_if(&mut self, enabled: bool, button: egui::Button<'_>) -> Response {
        let response = self.add_enabled(enabled, button);
        if enabled {
            outline(self, response.rect, control_radius(response.rect), 0.0);
        }
        response.on_hover_cursor(CursorIcon::PointingHand)
    }
}

pub(crate) fn button_ink(
    ui: &Ui,
    response: &Response,
    rect: Rect,
    palette: &Palette,
    selected: bool,
) -> Color32 {
    let enabled = response.enabled() && response.sense.senses_click();
    let time = palette.material.animation.min(0.12);
    let ease = |name: &str, on: bool| {
        glass::ease_out(
            ui.ctx()
                .animate_bool_with_time(response.id.with(name), on, time),
        )
    };
    let pressed = enabled && response.is_pointer_button_down_on();
    let accent = ease("accent", selected || pressed);
    let raised = ease("raised", enabled && response.hovered());
    let radius = control_radius(rect);
    let ink = control_ink(palette, accent);
    paint_control(ui, rect, radius, palette, raised, accent);
    if enabled && response.has_focus() {
        ui.painter().rect_stroke(
            rect.shrink(1.0),
            radius,
            Stroke::new(1.5, ink),
            StrokeKind::Inside,
        );
    }
    if enabled {
        response.clone().on_hover_cursor(CursorIcon::PointingHand);
        ink
    } else {
        ink.gamma_multiply(0.55)
    }
}

pub(crate) fn label_button(
    ui: &mut Ui,
    palette: &Palette,
    label: &str,
    height: f32,
    padding: f32,
    selected: bool,
) -> Response {
    let font = FontId::proportional(13.0);
    let text = ui
        .painter()
        .layout_no_wrap(label.to_owned(), font, Color32::PLACEHOLDER);
    let (rect, response) =
        ui.allocate_exact_size(vec2(text.size().x + padding, height), Sense::click());
    let ink = button_ink(ui, &response, rect, palette, selected);
    ui.painter()
        .galley(rect.center() - text.size() * 0.5, text, ink);
    response.widget_info(|| WidgetInfo::labeled(Role::Button, response.enabled(), label));
    response
}

/// An iOS-style switch with a label. Returns true when toggled.
pub fn toggle(ui: &mut Ui, value: &mut bool, label: &str, palette: &Palette) -> bool {
    toggle_row(ui, value, label, None, palette)
}

/// A switch with its name on the left and, under the name, a muted line
/// saying what it does. The whole row is the click target, as in System
/// Settings, so the description is part of what you can press.
pub fn toggle_row(
    ui: &mut Ui,
    value: &mut bool,
    label: &str,
    description: Option<&str>,
    palette: &Palette,
) -> bool {
    let width = ui.available_width();
    let text_width = (width - 62.0).max(60.0);
    let described = description.filter(|text| !text.is_empty()).map(|text| {
        ui.painter().layout(
            text.to_owned(),
            FontId::proportional(12.0),
            palette.text_muted,
            text_width,
        )
    });
    let height = match &described {
        Some(galley) => (16.0 + 3.0 + galley.size().y + 14.0).max(ROW_HEIGHT),
        None => ROW_HEIGHT,
    };
    let (rect, mut response) = ui.allocate_exact_size(vec2(width, height), Sense::click());
    let changed = response.clicked();
    if changed {
        *value = !*value;
        // Without this `Response::changed()` is false however the value moved,
        // so nothing downstream -- egui's own change plumbing included -- can
        // tell that it did.
        response.mark_changed();
    }
    // What this control *is*, for the accessibility tree. A hand-drawn widget
    // that only paints is an unlabelled generic node to a screen reader; egui
    // fills in the role, label and value from here and nowhere else.
    response.widget_info(|| WidgetInfo::selected(Role::CheckBox, ui.is_enabled(), *value, label));

    let on = glass::ease_out(
        ui.ctx()
            .animate_bool_with_time(response.id.with("on"), *value, 0.16),
    );
    let hover = glass::ease_out(ui.ctx().animate_bool_with_time(
        response.id.with("hover"),
        response.hovered(),
        0.12,
    ));

    let painter = ui.painter();
    match described {
        Some(galley) => {
            let top = rect.center().y - (16.0 + 3.0 + galley.size().y) * 0.5;
            painter.text(
                pos2(rect.min.x, top),
                Align2::LEFT_TOP,
                label,
                FontId::proportional(13.5),
                palette.text,
            );
            painter.galley(pos2(rect.min.x, top + 19.0), galley, palette.text_muted);
        },
        None => {
            painter.text(
                pos2(rect.min.x, rect.center().y),
                Align2::LEFT_CENTER,
                label,
                FontId::proportional(13.0),
                // The switch shows the state. The label stays readable either way.
                palette.text,
            );
        },
    }

    // Track.
    let track = Rect::from_center_size(pos2(rect.max.x - 20.0, rect.center().y), vec2(38.0, 22.0));
    // Half the track's own height, which is what makes a capsule a capsule.
    // It must not follow the material: a switch rounded to a smaller corner is
    // a rectangle with a circle sliding inside it.
    // By day the track is white glass, and its knob would be white on white: it
    // is sunk into the page while it is off.
    let sunk = if palette.dark { 0.0 } else { 1.6 * (1.0 - on) };
    let round = track.height() * 0.5;
    paint_control(ui, track, round, palette, hover + sunk, on);
    // Knob slides across as the value animates.
    let knob_x = track.min.x + 11.0 + on * (track.width() - 22.0);
    paint_knob(painter, pos2(knob_x, track.center().y), 8.0, palette, hover);

    response.on_hover_cursor(CursorIcon::PointingHand);
    changed
}

/// What a slider did this frame.
///
/// The two are separate because these controls write straight into `Settings`,
/// and `Settings` is a file. A slider held for a second reports a change on
/// every one of sixty frames, and persisting each one is sixty synchronous
/// rewrites of the whole settings file. The chrome reads the value out of
/// `Settings` either way, so the picture follows the drag regardless of what
/// this says; `settled` decides only when the *file* is written.
///
/// `ui.rs` already does this by hand for the sidebar width and the navigation
/// bar's height, each with a comment saying "written once the drag ends, not
/// every frame of it". The sliders were the ones that missed out.
///
/// There is deliberately no `changed` beside it. The value is written straight
/// through the `&mut f32`, and the chrome reads it from there, so every caller
/// so far wants exactly one thing from the return: whether to write the file.
/// A struct rather than a bare `bool` because `.settled` says which question is
/// being answered, and a bare `bool` here once meant the other one.
#[derive(Clone, Copy, Default)]
pub struct SliderOut {
    /// The interaction finished, so this is a value worth keeping.
    pub settled: bool,
}

/// A labelled slider with an accent-filled track.
pub fn slider(
    ui: &mut Ui,
    value: &mut f32,
    range: std::ops::RangeInclusive<f32>,
    palette: &Palette,
) -> SliderOut {
    let (rect, mut response) = ui.allocate_exact_size(
        vec2(ui.available_width(), ROW_HEIGHT),
        Sense::click_and_drag(),
    );

    let (min, max) = (*range.start(), *range.end());
    let track = Rect::from_center_size(rect.center(), vec2(rect.width(), 5.0));

    let mut changed = false;
    // A click lands on its value at once and is over; a drag is only worth
    // keeping when the pointer comes up.
    let mut settled = response.drag_stopped() || response.clicked();
    if let Some(pointer) = response.interact_pointer_pos()
        && (response.dragged() || response.clicked())
    {
        let t = ((pointer.x - track.min.x) / track.width()).clamp(0.0, 1.0);
        let next = min + t * (max - min);
        if (next - *value).abs() > f32::EPSILON {
            *value = next;
            changed = true;
        }
    }

    // Arrow keys, once focused. A slider that answers only to a pointer cannot
    // be set at all without one.
    if response.has_focus() {
        let step = (max - min) / 50.0;
        let nudge = ui.input(|input| {
            let back =
                input.key_pressed(egui::Key::ArrowLeft) || input.key_pressed(egui::Key::ArrowDown);
            let on =
                input.key_pressed(egui::Key::ArrowRight) || input.key_pressed(egui::Key::ArrowUp);
            f32::from(on) - f32::from(back)
        });
        if nudge != 0.0 {
            let next = (*value + nudge * step).clamp(min, max);
            if (next - *value).abs() > f32::EPSILON {
                *value = next;
                changed = true;
                // A keypress is a whole gesture on its own, so it is already
                // settled -- there is no release to wait for.
                settled = true;
            }
        }
    }

    if changed {
        response.mark_changed();
    }
    response.widget_info(|| WidgetInfo::slider(ui.is_enabled(), f64::from(*value), ""));

    let t = ((*value - min) / (max - min)).clamp(0.0, 1.0);
    let hover = glass::ease_out(ui.ctx().animate_bool_with_time(
        response.id.with("hover"),
        response.hovered() || response.dragged(),
        0.12,
    ));

    let empty = palette
        .field_fill()
        .blend(
            palette
                .text
                .gamma_multiply(if palette.dark { 0.10 } else { 0.12 }),
        );
    paint_slider(ui.painter(), track, empty, t, 8.0, palette, hover);

    response.on_hover_cursor(CursorIcon::ResizeHorizontal);
    SliderOut { settled }
}

/// A slider's groove, filled as far as `t`, with a knob of this radius there.
/// The rest of the groove is `empty`, which has to suit what lies below it.
pub(crate) fn paint_slider(
    painter: &egui::Painter,
    track: Rect,
    empty: Color32,
    t: f32,
    knob: f32,
    palette: &Palette,
    hover: f32,
) {
    // Half the track's height again: a slider's groove is a capsule.
    let groove = CornerRadius::same((track.height() * 0.5) as u8);
    painter.rect_filled(track, groove, empty);
    let end = pos2(track.min.x + track.width() * t, track.center().y);
    let filled = Rect::from_min_max(track.min, pos2(end.x, track.max.y));
    if filled.width() > 0.0 {
        painter.rect_filled(filled, groove, palette.accent);
    }
    paint_knob(painter, end, knob, palette, hover);
}

/// A segmented control — the consistent replacement for rows of radio
/// buttons. Returns the newly selected index when it changes.
pub fn segmented(
    ui: &mut Ui,
    selected: usize,
    options: &[&str],
    palette: &Palette,
) -> Option<usize> {
    if options.is_empty() {
        return None;
    }
    let height = 32.0;
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
    let radius = control_radius(rect);
    // The choices stand three points inside it, round the same centre.
    let inside = (radius - 3.0).max(2.0);
    paint_control(ui, rect, radius, palette, 0.0, 0.0);

    let slot = rect.width() / options.len() as f32;
    let slot_at = |index: f32| {
        Rect::from_min_size(
            pos2(rect.min.x + slot * index, rect.min.y),
            vec2(slot, height),
        )
        .shrink(3.0)
    };
    // The thumb slides from one choice to the next.
    let thumb = ui.ctx().animate_value_with_time(
        ui.scope_id()
            .with(("segment_thumb", options[0], options.len())),
        selected as f32,
        palette.material.animation.min(0.2),
    );
    paint_accent(ui.painter(), slot_at(thumb), inside, palette, 0.0, 1.0);
    let mut changed = None;
    for (index, option) in options.iter().enumerate() {
        let slot_rect = slot_at(index as f32);
        let response = ui.interact(
            slot_rect.expand(3.0),
            ui.scope_id().with(("segment", index, *option)),
            Sense::click(),
        );
        let on = (1.0 - (thumb - index as f32).abs()).max(0.0);
        let hover = glass::ease_out(ui.ctx().animate_bool_with_time(
            ui.scope_id().with(("segment_hover", index, *option)),
            response.hovered() && index != selected,
            0.12,
        ));
        if hover > 0.0 {
            ui.painter()
                .rect_filled(slot_rect, inside, palette.text.gamma_multiply(0.07 * hover));
        }
        if response.has_focus() {
            ui.painter().rect_stroke(
                slot_rect,
                inside,
                Stroke::new(1.5, palette.text.gamma_multiply(0.7)),
                StrokeKind::Inside,
            );
        }
        ui.painter().text(
            slot_rect.center(),
            Align2::CENTER_CENTER,
            *option,
            FontId::proportional(12.5),
            theme::mix(
                theme::mix(palette.text_muted, palette.text, hover),
                palette.ink_on(palette.accent).0,
                on,
            ),
        );
        let mut response = response.on_hover_cursor(CursorIcon::PointingHand);
        response.widget_info(|| {
            WidgetInfo::selected(
                Role::RadioButton,
                ui.is_enabled(),
                index == selected,
                *option,
            )
        });
        if response.clicked() && index != selected {
            response.mark_changed();
            changed = Some(index);
        }
    }
    changed
}
