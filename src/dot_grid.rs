//! The dot grid behind the new tab page and the setup screen.
//!
//! Dots sit on a fixed pitch and light up around the pointer, with a short
//! trail behind it. A click sends a ring of light out across the grid. All of
//! it is off when motion is: the dots are then drawn once, still.

use std::time::Duration;

use egui::{Color32, Pos2, Rect, Ui, pos2};

use crate::theme::{self, Palette};

const TRAIL_SECONDS: f64 = 0.38;
/// How long a click's ring takes to fade, and how fast it travels.
const RIPPLE_SECONDS: f64 = 1.25;
const RIPPLE_SPEED: f32 = 760.0;
const RIPPLE_BAND: f32 = 70.0;

#[derive(Clone, Copy, Default)]
pub(crate) struct Glow {
    cursor: Option<Pos2>,
    trail: [Option<(Pos2, f64)>; 8],
    ripples: [Option<(Pos2, f64)>; 4],
    time: f64,
}

impl Glow {
    /// Follow the pointer over `area`. Kept under `id` between frames.
    pub(crate) fn sample(ui: &Ui, id: egui::Id, area: Rect, enabled: bool) -> Self {
        let (cursor, time, focused) =
            ui.input(|input| (input.pointer.hover_pos(), input.time, input.focused));
        if !enabled || !focused {
            ui.ctx().data_mut(|data| data.remove::<Self>(id));
            return Self::default();
        }

        let cursor = cursor.filter(|point| area.contains(*point));
        let glow = ui.ctx().data_mut(|data| {
            let glow = data.get_temp_mut_or_default::<Self>(id);
            glow.update(cursor, time);
            *glow
        });
        // Pointer events move the glow; the trail and rings need timed frames.
        if glow.trail[0].is_some() || glow.ripples.iter().any(Option::is_some) {
            ui.ctx().request_repaint_after(Duration::from_millis(16));
        }
        glow
    }

    /// Send a ring out from `at`. Does nothing while the glow is off.
    pub(crate) fn ripple(ui: &Ui, id: egui::Id, at: Pos2) {
        let time = ui.input(|input| input.time);
        ui.ctx().data_mut(|data| {
            if let Some(mut glow) = data.get_temp::<Self>(id) {
                glow.ripples.rotate_right(1);
                glow.ripples[0] = Some((at, time));
                data.insert_temp(id, glow);
            }
        });
        ui.ctx().request_repaint();
    }

    fn update(&mut self, cursor: Option<Pos2>, time: f64) {
        self.time = time;
        for sample in &mut self.trail {
            if sample.is_some_and(|(_, at)| time - at >= TRAIL_SECONDS) {
                *sample = None;
            }
        }
        for ripple in &mut self.ripples {
            if ripple.is_some_and(|(_, at)| time - at >= RIPPLE_SECONDS) {
                *ripple = None;
            }
        }
        if let Some(previous) = self.cursor
            && cursor != self.cursor
            && (cursor.is_none()
                || self.trail[0]
                    .is_none_or(|(last, _)| last.distance_sq(previous) > 16.0_f32.powi(2)))
        {
            self.trail.rotate_right(1);
            self.trail[0] = Some((previous, time));
        }
        self.cursor = cursor;
    }

    fn active(&self) -> bool {
        self.cursor.is_some() || self.trail[0].is_some() || self.ripples.iter().any(Option::is_some)
    }

    fn brightness(&self, point: Pos2) -> f32 {
        let falloff = |center: Pos2, radius: f32| {
            (1.0 - point.distance_sq(center) / (radius * radius))
                .max(0.0)
                .powi(2)
        };
        let head = self.cursor.map_or(0.0, |cursor| falloff(cursor, 112.0));
        let trail = self
            .trail
            .iter()
            .flatten()
            .fold(head, |light, &(center, at)| {
                let life = (1.0 - (self.time - at) / TRAIL_SECONDS) as f32;
                light.max(falloff(center, 80.0) * life * life * 0.65)
            });
        self.ripples
            .iter()
            .flatten()
            .fold(trail, |light, &(center, at)| {
                let age = (self.time - at) as f32;
                let radius = age * RIPPLE_SPEED;
                let band = (1.0 - (point.distance(center) - radius).abs() / RIPPLE_BAND).max(0.0);
                let life = 1.0 - age / RIPPLE_SECONDS as f32;
                light.max(band * band * life * life)
            })
    }
}

/// Paint the grid over `page` in `colour`, lit by `glow`.
pub(crate) fn paint(
    painter: &egui::Painter,
    page: Rect,
    corners: egui::CornerRadius,
    palette: &Palette,
    colour: Color32,
    glow: &Glow,
) {
    const SPACING: f32 = 29.0;
    const DOT: f32 = 1.15;
    // On a pale page the same dot is much fainter.
    let opacity = if palette.dark { 0.55 } else { 0.70 };
    let tint = colour.gamma_multiply(opacity);
    let highlight = if palette.dark {
        theme::mix(colour, Color32::WHITE, 0.36)
    } else {
        colour
    };
    let active = glow.active();
    let mut y = page.top() + SPACING;
    while y < page.bottom() - DOT {
        // Leave room for the entire dot at the corners, even with large
        // custom corner radii. The rest of the grid keeps its spacing.
        let inset = |top: u8, bottom: u8| {
            let top = f32::from(top) + DOT;
            let bottom = f32::from(bottom) + DOT;
            if y < page.top() + top {
                top
            } else if y > page.bottom() - bottom {
                bottom
            } else {
                DOT
            }
        };
        let left = page.left() + inset(corners.nw, corners.sw);
        let right = page.right() - inset(corners.ne, corners.se);
        let mut x = page.left() + SPACING;
        while x < right {
            if x > left {
                let dot = pos2(x, y);
                let light = if active { glow.brightness(dot) } else { 0.0 };
                if light > 0.0 {
                    let room = (x - left)
                        .min(right - x)
                        .min(page.bottom() - y - DOT)
                        .max(DOT);
                    painter.circle_filled(
                        dot,
                        (3.0 + 4.0 * light).min(room),
                        highlight.gamma_multiply(light * 0.18),
                    );
                    painter.circle_filled(
                        dot,
                        (DOT + 1.45 * light).min(room),
                        theme::mix(colour, highlight, light)
                            .gamma_multiply(opacity + (1.0 - opacity) * light),
                    );
                } else {
                    painter.circle_filled(dot, DOT, tint);
                }
            }
            x += SPACING;
        }
        y += SPACING;
    }
}
