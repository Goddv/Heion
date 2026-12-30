//! Consistent, palette-driven form controls. egui's stock checkbox, radio and
//! slider each carry their own visual language; these replace them with one
//! family of controls that matches the rest of the chrome — same radii,
//! same accent, same animation timings.

use egui::{
    Color32, CornerRadius, CursorIcon, FontId, Rect, Response, Role, Sense, Stroke, StrokeKind, Ui,
    WidgetInfo, pos2, vec2,
};

use crate::glass;
use crate::icons::{self, Icon};
use crate::rim::{self, Light};
use crate::theme::{self, Palette};

/// Keep keyboard navigation visible in long forms. Never pull the scroll
/// position back after the user scrolls past an already focused control.
pub(crate) fn reveal_focus(ui: &Ui, response: &Response) {
    if !ui.clip_rect().contains_rect(response.rect)
        && response.gained_focus()
        && !ui.input(|input| input.pointer.any_down())
    {
        response.scroll_to_me_animation(None, egui::style::ScrollAnimation::none());
    }
}

/// Consume plain arrows on a focused drag target. egui has already queued
/// spatial navigation, so keep the focus on the moving handle.
pub(crate) fn arrow_steps(ui: &Ui) -> egui::Vec2 {
    use egui::Key::{ArrowDown, ArrowLeft, ArrowRight, ArrowUp};
    let steps = ui.input_mut(|input| {
        let mut count = |key| input.count_and_consume_key(egui::Modifiers::NONE, key) as f32;
        vec2(
            count(ArrowRight) - count(ArrowLeft),
            count(ArrowDown) - count(ArrowUp),
        )
    });
    if steps != egui::Vec2::ZERO {
        ui.memory_mut(|m| m.move_focus(egui::FocusDirection::None));
    }
    steps
}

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
    let fill = accent_fill(palette, raised);
    painter.rect_filled(rect, radius, fill.gamma_multiply(there));
    if there > 0.99 && palette.translucency.is_translucent() {
        rim::rest(painter, rect, radius, palette.dark, palette.dark);
    }
}

fn accent_fill(palette: &Palette, raised: f32) -> Color32 {
    let towards = if raised < 0.0 {
        Color32::BLACK
    } else {
        Color32::WHITE
    };
    theme::mix(palette.accent, towards, 0.10 * raised.abs())
}

/// The ink on [`paint_control`]'s surface.
pub(crate) fn control_ink(palette: &Palette, raised: f32, accent: f32) -> Color32 {
    if accent == 0. {
        return palette.text;
    }
    let fill = theme::mix(palette.surface, accent_fill(palette, raised), accent);
    let preferred = theme::mix(palette.text, palette.ink_on(palette.accent).0, accent);
    theme::contrasting_ink(fill, preferred, 4.5)
}

/// A dark stroke that reads on a bright button disappears into a dark card.
/// Give each side of the same rounded boundary its own ink when needed.
fn button_focus(ui: &Ui, rect: Rect, radius: f32, palette: &Palette, fill: Color32) {
    let inside = theme::contrasting_ink(fill, palette.ink_on(fill).0, 3.0);
    ui.painter()
        .rect_stroke(rect, radius, Stroke::new(1.5, inside), StrokeKind::Inside);
    if inside != palette.text {
        ui.painter().rect_stroke(
            rect,
            radius,
            Stroke::new(1.5, palette.text),
            StrokeKind::Outside,
        );
    }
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
    let ink = control_ink(palette, raised, accent);
    paint_control(ui, rect, radius, palette, raised, accent);
    if enabled && response.has_focus() {
        let fill = theme::mix(palette.surface, accent_fill(palette, raised), accent);
        button_focus(ui, rect, radius, palette, fill);
    }
    if enabled {
        response.clone().on_hover_cursor(CursorIcon::PointingHand);
        ink
    } else {
        ink.gamma_multiply(0.55)
    }
}

/// An icon and a label on the same surface as the text-only actions.
/// Wrap long names, including the title of a wallpaper before downloading it.
pub(crate) fn action_button(
    ui: &mut Ui,
    palette: &Palette,
    icon: Icon,
    label: &str,
    primary: bool,
) -> Response {
    const LEAD: f32 = 30.0;
    const PADDING: f32 = LEAD + 14.0;
    let available = ui.available_width().max(1.0);
    let text = ui.painter().layout(
        label.to_owned(),
        FontId::proportional(12.5),
        Color32::PLACEHOLDER,
        (available - PADDING).max(1.0),
    );
    let size = vec2(
        (text.size().x + PADDING).min(available),
        (text.size().y + 12.0).max(30.0),
    );
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    reveal_focus(ui, &response);
    let ink = button_ink(ui, &response, rect, palette, primary);
    let painter = ui.painter().with_clip_rect(rect);
    icons::draw_icon(
        &painter,
        Rect::from_center_size(pos2(rect.left() + 17.0, rect.center().y), vec2(14.0, 14.0)),
        icon,
        ink,
    );
    painter.galley(
        pos2(rect.left() + LEAD, rect.center().y - text.size().y * 0.5),
        text,
        ink,
    );
    response.widget_info(|| WidgetInfo::labeled(Role::Button, response.enabled(), label));
    response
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
    // Wrap the title as well as its explanation. Both share the same
    // reserved space for the thumb even in narrow translated layouts.
    let text_width = (width - 57.).max(1.);
    let title = ui.painter().layout(
        label.to_owned(),
        FontId::proportional(14.0),
        palette.text,
        text_width,
    );
    let described = description.filter(|text| !text.is_empty()).map(|text| {
        ui.painter().layout(
            text.to_owned(),
            FontId::proportional(12.5),
            palette.text_muted,
            text_width,
        )
    });
    let text_height = title.size().y + described.as_ref().map_or(0., |text| text.size().y + 3.);
    let height = (text_height + 12.).max(ROW_HEIGHT);
    let (rect, mut response) = ui.allocate_exact_size(vec2(width, height), Sense::click());
    reveal_focus(ui, &response);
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

    let ease = |part, state| {
        glass::ease_out(ui.ctx().animate_bool_with_time(
            response.id.with(part),
            state,
            palette.material.animation.min(0.18),
        ))
    };
    let on = ease("on", *value);
    let hover = ease("hover", response.hovered());
    let press = ease("press", response.is_pointer_button_down_on());
    let painter = ui.painter();
    let top = rect.center().y - text_height * 0.5;
    let below = top + title.size().y + 3.;
    painter.galley(pos2(rect.left(), top), title, palette.text);
    if let Some(text) = described {
        painter.galley(pos2(rect.left(), below), text, palette.text_muted);
    }

    // Grow the thumb towards the other state during a press. It remains
    // inside its track, including on an immediate, reduced-motion toggle.
    let track = Rect::from_center_size(pos2(rect.right() - 21., rect.center().y), vec2(40., 23.));
    let radius = track.height() * 0.5;
    let off = theme::mix(palette.bg, palette.text, 0.26 + 0.07 * hover);
    let tint = theme::mix(off, palette.accent, on);
    painter.rect(
        track,
        radius,
        tint,
        Stroke::new(1., palette.text.gamma_multiply(0.13)),
        StrokeKind::Inside,
    );
    let thumb = switch_thumb(track, on, press);
    painter.rect_filled(
        thumb.translate(vec2(0., 1.0)).expand(0.7),
        radius,
        Color32::from_black_alpha(42),
    );
    painter.rect_filled(thumb, radius, Color32::WHITE);
    // Keep an on-state cue on light accent colours, too.
    if on > 0.0 {
        let inset = Rect::from_center_size(thumb.center(), vec2(12., 12.));
        crate::icons::draw_icon(
            painter,
            inset,
            crate::icons::Icon::Check,
            theme::mix(palette.accent, Color32::BLACK, 0.43).gamma_multiply(on),
        );
    }
    if response.has_focus() {
        painter.rect_stroke(
            track.expand(2.5),
            radius + 2.5,
            Stroke::new(1.5, palette.accent_ink()),
            StrokeKind::Inside,
        );
    }

    response.on_hover_cursor(CursorIcon::PointingHand);
    changed
}

fn switch_thumb(track: Rect, on: f32, press: f32) -> Rect {
    let inner = track.shrink(2.5);
    let width = inner.height() + 3. * press;
    let left = inner.left() + on * (inner.width() - width);
    Rect::from_min_size(pos2(left, inner.top()), vec2(width, inner.height()))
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
    let track = Rect::from_center_size(rect.center(), vec2((rect.width() - 20.).max(1.), 6.));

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
        palette.material.animation.min(0.12),
    ));

    let empty = palette
        .field_fill()
        .blend(
            palette
                .text
                .gamma_multiply(if palette.dark { 0.10 } else { 0.12 }),
        );
    paint_slider(ui.painter(), track, empty, t, 8.0, palette, hover);
    if response.has_focus() {
        let knob = pos2(track.min.x + track.width() * t, track.center().y);
        ui.painter()
            .circle_stroke(knob, 11.5, Stroke::new(1.7, palette.accent_ink()));
    }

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
    // A glow while it is in use, and a dot of the accent in the knob.
    if hover > 0.0 {
        painter.circle_filled(end, knob * 1.6, palette.accent.gamma_multiply(0.18 * hover));
    }
    paint_knob(painter, end, knob, palette, hover);
    painter.circle_filled(
        end,
        knob * 0.3 + hover,
        theme::mix(palette.accent, Color32::BLACK, 0.15),
    );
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
    let width = ui.available_width();
    let slot = width / options.len() as f32;
    let labels: Vec<_> = options
        .iter()
        .map(|text| {
            ui.painter().layout(
                (*text).to_owned(),
                FontId::proportional(12.5),
                Color32::PLACEHOLDER,
                (slot - 12.).max(1.),
            )
        })
        .collect();
    let height = labels
        .iter()
        .map(|label| label.size().y + 14.)
        .fold(34., f32::max);
    let (rect, rail) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
    let radius = control_radius(rect);
    // The choices stand three points inside it, round the same centre.
    let inside = (radius - 3.0).max(2.0);
    paint_control(ui, rect, radius, palette, 0.0, 0.0);

    let slot_at = |index: f32| {
        Rect::from_min_size(
            pos2(rect.min.x + slot * index, rect.min.y),
            vec2(slot, height),
        )
        .shrink(3.0)
    };
    // The thumb slides from one choice to the next.
    let thumb = ui.ctx().animate_value_with_time(
        rail.id.with(("segment_thumb", options.len())),
        selected as f32,
        palette.material.animation.min(0.2),
    );
    paint_accent(ui.painter(), slot_at(thumb), inside, palette, 0.0, 1.0);
    let selected_ink = control_ink(palette, 0., 1.);
    let mut changed = None;
    for (index, option) in options.iter().enumerate() {
        let slot_rect = slot_at(index as f32);
        let response = ui.interact(
            slot_rect.expand(3.0),
            rail.id.with(("segment", index)),
            Sense::click(),
        );
        reveal_focus(ui, &response);
        let on = (1.0 - (thumb - index as f32).abs()).max(0.0);
        let hover = glass::ease_out(ui.ctx().animate_bool_with_time(
            response.id.with("segment_hover"),
            response.hovered() && index != selected,
            palette.material.animation.min(0.12),
        ));
        if hover > 0.0 {
            ui.painter()
                .rect_filled(slot_rect, inside, palette.text.gamma_multiply(0.07 * hover));
        }
        if response.has_focus() {
            let fill = theme::mix(palette.surface, palette.accent, on);
            button_focus(ui, slot_rect, inside, palette, fill);
        }
        let label = labels[index].clone();
        ui.painter().galley(
            slot_rect.center() - label.size() * 0.5,
            label,
            theme::mix(
                theme::mix(palette.text_muted, palette.text, hover),
                selected_ink,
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filled_button_focus_contrasts_on_both_sides_of_the_same_edge() {
        for dark in [true, false] {
            let ctx = egui::Context::default();
            let palette = theme::resolve(
                theme::ThemeMode::Auto,
                dark,
                theme::AccentColor::Sky,
                &theme::Appearance::default(),
            );
            let mut rect = Rect::NOTHING;
            let mut draw = |ui: &mut Ui| {
                let (area, response) = ui.allocate_exact_size(vec2(120., 30.), Sense::click());
                rect = area;
                button_ink(ui, &response, area, &palette, true);
            };
            ctx.run_ui(Default::default(), &mut draw)
                .textures_delta
                .clear();
            let mut input = egui::RawInput::default();
            input.events.push(egui::Event::Key {
                key: egui::Key::Tab,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            });
            let mut output = ctx.run_ui(input, draw);
            output.textures_delta.clear();
            let radius = control_radius(rect);
            let rings = output.shapes.iter().filter_map(|s| match &s.shape {
                egui::Shape::Rect(r) if r.rect == rect => Some(r),
                _ => None,
            });
            for (kind, ink) in [
                (StrokeKind::Inside, palette.ink_on(palette.accent).0),
                (StrokeKind::Outside, palette.text),
            ] {
                assert!(rings.clone().any(|r| r.stroke_kind == kind
                    && r.stroke.color == ink
                    && r.corner_radius == CornerRadius::from(radius)));
            }
        }
    }

    #[test]
    fn named_actions_wrap_and_keep_a_single_pointer_target() {
        let ctx = egui::Context::default();
        crate::redraw::install_fonts(&ctx);
        let palette = theme::resolve(
            theme::ThemeMode::Auto,
            true,
            theme::AccentColor::Sky,
            &theme::Appearance::default(),
        );
        let mut count = 0;
        let mut target = egui::Pos2::ZERO;
        for press in [None, Some(true), Some(false), None] {
            let mut input = egui::RawInput::default();
            if let Some(pressed) = press {
                input.events.push(egui::Event::PointerMoved(target));
                input.events.push(egui::Event::PointerButton {
                    pos: target,
                    button: egui::PointerButton::Primary,
                    pressed,
                    modifiers: egui::Modifiers::NONE,
                });
            }
            let mut output = ctx.run_ui(input, |ui| {
                ui.set_width(180.0);
                let long = action_button(
                    ui,
                    &palette,
                    Icon::Download,
                    "Download and use Golden Gate Bridge at Sunset",
                    true,
                );
                let short = action_button(ui, &palette, Icon::Palette, "Appearance", false);
                assert!(long.rect.width() <= 180.0 && long.rect.height() > short.rect.height());
                assert!(!long.rect.intersects(short.rect));
                assert!(!short.clicked());
                target = long.rect.center_bottom() - vec2(0.0, 8.0);
                count += usize::from(long.clicked());
            });
            output.textures_delta.clear();
        }
        assert_eq!(count, 1);
    }

    #[test]
    fn switch_press_stays_inside_track_and_anchors_at_either_end() {
        let track = Rect::from_min_size(pos2(7., 11.), vec2(40., 23.));
        for press in [0., 0.4, 1.] {
            assert_eq!(switch_thumb(track, 0., press).left(), track.left() + 2.5);
            assert_eq!(switch_thumb(track, 1., press).right(), track.right() - 2.5);
            for on in [0., 0.25, 0.5, 0.75, 1.] {
                assert!(track.contains_rect(switch_thumb(track, on, press)));
            }
        }
    }
}
