//! The setup steps share one piece of glass. As the selection travels,
//! adjacent steps trade space without moving either end of the control.

use egui::text::{LayoutJob, TextWrapping};
use egui::{
    CursorIcon, FontId, Id, Painter, Rect, Sense, Stroke, StrokeKind, Ui, Vec2, pos2, vec2,
};

use super::{STEPS, Step, View, go};
use crate::icons::{self, Icon};
use crate::overlay_glass::Role;
use crate::theme::{self, Tier};

fn icon(step: Step) -> Icon {
    match step {
        Step::Welcome => Icon::Sparkle,
        Step::Space => Icon::Stack,
        Step::Base => Icon::Palette,
        Step::Backdrop => Icon::Mountains,
        Step::Layout => Icon::Sidebar,
        Step::Search => Icon::Search,
        Step::Limits => Icon::Info,
        Step::Ready => Icon::CheckCircle,
    }
}

/// Keep the label width independent of the current translation. Only the
/// text inside the selection can truncate, never the step's hit target.
fn layout(window: Rect, short: bool, at: f32) -> (Rect, Rect, [Rect; STEPS as usize]) {
    let rail = Rect::from_center_size(
        pos2(
            window.center().x,
            window.bottom() - if short { 28.0 } else { 42.0 },
        ),
        vec2(
            (window.width() - 16.0).clamp(8.0, 400.0),
            if short { 36.0 } else { 40.0 },
        ),
    );
    let inner = rail.shrink(4.0);
    let count = f32::from(STEPS);
    let unit = ((inner.width() - 96.0) / count)
        .max(24.0)
        .min(inner.width() / count);
    let extra = inner.width() - count * unit;
    let left = inner.left() + unit * at;
    let pill = inner.with_min_x(left).with_max_x(left + unit + extra);
    let boundary = |i: f32| inner.left() + unit * i + extra * (i - at).clamp(0.0, 1.0);
    let targets = std::array::from_fn(|i| {
        rail.with_min_x(boundary(i as f32))
            .with_max_x(boundary((i + 1) as f32))
    });
    (rail, pill, targets)
}

/// Show just the two endpoints of a jump, even when crossing several steps.
fn caption(ui: &Ui, at: f32, now: u8) -> (Step, f32) {
    let from = ui.ctx().data_mut(|data| {
        let last = data.get_temp_mut_or_insert_with(Id::unique("heion_setup_last_stop"), || now);
        if (at - f32::from(now)).abs() < 0.001 {
            *last = now;
        }
        *last
    });
    if from == now {
        return (Step::at(now), 1.0);
    }
    let t = (at - f32::from(from)) / (f32::from(now) - f32::from(from));
    let step = Step::at(if t < 0.5 { from } else { now });
    (step, ((t - 0.5).abs() * 4.0).min(1.0))
}

fn selection(painter: &Painter, pill: Rect, view: &View, step: Step, alpha: f32) {
    let p = &view.palette;
    let fill = theme::mix(p.surface, view.colour, if p.dark { 0.32 } else { 0.22 });
    // Contract as the old name fades, then expand around the new one. Lay
    // out both names at their final width so the ellipsis never moves.
    painter.rect(
        pill.shrink2(vec2(5.0 * (1.0 - alpha), 0.0)),
        p.corner(Tier::Pill),
        fill,
        Stroke::new(1.0, view.colour.gamma_multiply(0.64)),
        StrokeKind::Inside,
    );
    let painter = painter.with_clip_rect(pill);
    let text = p.ink_on(fill).0;
    let compact = pill.width() < 100.0;
    let size = if compact { 13.0 } else { 15.0 };
    let gap = if compact { 4.0 } else { 6.0 };
    let available = pill.width() - size - gap - if compact { 14.0 } else { 22.0 };
    let label = (available >= 20.0).then(|| {
        let mut job = LayoutJob::simple_singleline(
            step.label().to_owned(),
            FontId::proportional(if compact { 11.5 } else { 12.5 }),
            text,
        );
        job.wrap = TextWrapping::truncate_at_width(available);
        painter.layout_job(job)
    });
    let width = label.as_ref().map_or(0.0, |name| gap + name.size().x);
    let centre = pill.center() - vec2(width * 0.5, 0.0);
    icons::draw_icon(
        &painter,
        Rect::from_center_size(centre, Vec2::splat(size)),
        icon(step),
        theme::mix(view.colour, text, 0.6).gamma_multiply(alpha),
    );
    if let Some(name) = label {
        painter.galley_with_override_text_color(
            centre + vec2(size * 0.5 + gap, -name.size().y * 0.5),
            name,
            text.gamma_multiply(alpha),
        );
    }
}

pub(super) fn draw(ui: &Ui, window: Rect, at: f32, now: u8, view: &View) {
    let p = &view.palette;
    let at = if view.motion { at } else { f32::from(now) };
    let (rail, pill, targets) = layout(window, view.short, at);
    let surface = crate::newtab::glass_surface_at(ui, rail, p, Role::DashboardControl, 1.0)
        .fade(ui.opacity());
    let mut painter = ui.painter().clone();
    if surface.is_native() {
        // AppKit fades the whole surface, ink included.
        painter.set_opacity(1.0);
    }
    let radius = Role::DashboardControl.radius();
    painter.rect(
        rail,
        radius,
        p.bg.gamma_multiply(if p.dark { 0.54 } else { 0.62 }),
        Stroke::new(1.0, p.text.gamma_multiply(0.14)),
        StrokeKind::Inside,
    );
    let done = theme::mix(view.colour, p.text, if p.dark { 0.24 } else { 0.36 });
    let settled = (at - f32::from(now)).abs() < 0.02;
    let mut focus = None;
    for (step, target) in Step::ALL.into_iter().zip(targets) {
        let index = step.index();
        let label = step.label();
        let response = ui
            .interact(
                target,
                Id::unique("heion_setup_segment").with(index),
                Sense::click(),
            )
            .on_hover_cursor(CursorIcon::PointingHand);
        response.widget_info(|| {
            egui::WidgetInfo::selected(
                egui::Role::Button,
                true,
                index == now,
                format!("{label} · {}/{STEPS}", index + 1),
            )
        });
        if response.clicked() {
            go(ui.ctx(), index);
        }
        let focused = response.has_focus();
        let hover = ui.ctx().animate_bool_with_time(
            response.id.with("hover"),
            settled && (response.hovered() || focused),
            if view.motion { 0.14 } else { 0.0 },
        );
        if settled {
            if focused {
                focus = Some(if index == now {
                    pill
                } else {
                    target.shrink2(vec2(1.0, 4.0))
                });
            }
            if focused && !ui.rect_contains_pointer(rail) && index != now {
                response.show_tooltip_text(label);
            } else {
                crate::overlay_glass::tooltip(response, p, label);
            }
        }
        let centre = target.center();
        let visible = (pill.distance_to_pos(centre) / 10.0).min(1.0);
        if visible <= 0.0 {
            continue;
        }
        if hover > 0.0 {
            painter.circle_filled(centre, 11.0, p.text.gamma_multiply(0.12 * hover * visible));
        }
        if f32::from(index) < at {
            painter.circle_filled(centre, 6.5 + hover, done.gamma_multiply(visible));
            icons::draw_icon(
                &painter,
                Rect::from_center_size(centre, Vec2::splat(10.0)),
                Icon::Check,
                p.ink_on(done).0.gamma_multiply(visible),
            );
        } else {
            painter.circle_stroke(
                centre,
                3.2 + hover,
                Stroke::new(
                    1.5,
                    theme::mix(p.text_muted, p.text, hover).gamma_multiply(visible),
                ),
            );
        }
    }
    let (step, alpha) = caption(ui, at, now);
    selection(&painter, pill, view, step, alpha);
    if let Some(rect) = focus {
        painter.rect_stroke(
            rect.expand(1.5),
            p.corner(Tier::Pill),
            Stroke::new(1.5, p.text),
            StrokeKind::Inside,
        );
    }
    surface.finish(ui, rail, Role::DashboardControl);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn step_targets_stay_adjacent_and_the_caption_keeps_its_width() {
        for width in [260.0, 320.0, 560.0, 1200.0] {
            let window = Rect::from_min_size(pos2(11.0, 20.0), vec2(width, 600.0));
            for short in [false, true] {
                let expected = layout(window, short, 0.0).1.width();
                for tick in 0..=u32::from(STEPS - 1) * 4 {
                    let at = tick as f32 * 0.25;
                    let (rail, pill, targets) = layout(window, short, at);
                    assert!(window.contains_rect(rail) && rail.contains_rect(pill));
                    assert!(rail.width() <= 410.0 && rail.center().x == window.center().x);
                    assert_eq!(pill.width(), expected);
                    assert!(
                        targets
                            .iter()
                            .all(|r| r.width() >= 24.0 && r.height() >= 36.0)
                    );
                    assert!(
                        targets
                            .windows(2)
                            .all(|pair| pair[0].right() == pair[1].left())
                    );
                    if at.fract() == 0.0 {
                        assert!(targets[at as usize].contains_rect(pill));
                    }
                }
            }
        }
    }
}
