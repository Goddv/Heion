//! The grain of frosted glass.
//!
//! A picture that repeats, holding only how much lighter or darker than the
//! glass a place is. It is laid from the window's own corner, so two panes
//! side by side are one sheet, and made the first time it is wanted.

use egui::epaint::RectShape;
use egui::{Color32, ColorImage, Context, CornerRadius, Id, Painter, Rect, TextureHandle};

/// How many texels the tile is each way, and how many points.
const SIDE: usize = 512;
const POINTS: f32 = 256.0;

/// Lay the grain over `rect`.
pub(crate) fn frost(painter: &Painter, rect: Rect, corners: CornerRadius, dark: bool) {
    if !rect.is_positive() {
        return;
    }
    let amount = if dark { 0.14 } else { 0.16 };
    let tile = tile(painter.ctx(), dark);
    let uv = Rect::from_min_max(rect.min / POINTS, rect.max / POINTS);
    painter.add(
        RectShape::filled(rect, corners, Color32::WHITE.gamma_multiply(amount))
            .with_texture(tile.id(), uv),
    );
}

fn tile(ctx: &Context, dark: bool) -> TextureHandle {
    let id = Id::unique(("heion_frost_tile", dark));
    if let Some(tile) = ctx.data(|data| data.get_temp::<TextureHandle>(id)) {
        return tile;
    }
    let tile = ctx.load_texture(
        "Heion frosted glass",
        picture(dark),
        egui::TextureOptions {
            wrap_mode: egui::TextureWrapMode::Repeat,
            // On a screen of one pixel to the point the tile is half its size.
            mipmap_mode: Some(egui::TextureFilter::Linear),
            ..egui::TextureOptions::LINEAR
        },
    );
    ctx.data_mut(|data| data.insert_temp(id, tile.clone()));
    tile
}

fn picture(dark: bool) -> ColorImage {
    const LIGHT: [f32; 3] = [226.0, 232.0, 242.0];
    // Dark glass has room above it and little below, and light glass the
    // other way about.
    let (shade, lighten, darken) = if dark {
        ([0.0; 3], 0.040, 0.16)
    } else {
        ([4.0, 5.0, 8.0], 0.34, 0.066)
    };
    let pixels = field()
        .into_iter()
        .map(|step| {
            let (ink, much) = if step > 0.0 {
                (LIGHT, lighten)
            } else {
                (shade, darken)
            };
            let alpha = (step.abs() * much).min(0.8);
            let part = |value: f32| (value * alpha).round() as u8;
            Color32::from_rgba_premultiplied(
                part(ink[0]),
                part(ink[1]),
                part(ink[2]),
                (alpha * 255.0).round() as u8,
            )
        })
        .collect();
    ColorImage::new([SIDE, SIDE], pixels)
}

/// How far each place is from the glass's own colour, mostly within one step
/// of it either way. It meets itself at the edges.
fn field() -> Vec<f32> {
    let tooth = lit(&even(soften(&noise(1))));
    let dust = even(soften(&noise(2)));
    let glint = noise(3);
    (0..SIDE * SIDE)
        .map(|at| {
            // A flake here and there faces the light.
            let flake = ((glint[at] - 0.994) / 0.006).max(0.0) * 3.2;
            0.50 * tooth[at] + 0.40 * dust[at] + flake
        })
        .collect()
}

/// Numbers from −1 to 1, the same ones for the same `seed`.
fn noise(seed: u32) -> Vec<f32> {
    let mut state = seed.wrapping_mul(0x9e37_79b9) | 1;
    (0..SIDE * SIDE)
        .map(|_| {
            state ^= state << 13;
            state ^= state >> 17;
            state ^= state << 5;
            (state >> 8) as f32 / 8_388_607.5 - 1.0
        })
        .collect()
}

/// `field` softened by a texel on every side, going round the edges.
fn soften(field: &[f32]) -> Vec<f32> {
    let run = |field: &[f32], along: usize, across: usize| {
        let mut out = vec![0.0; SIDE * SIDE];
        for lane in 0..SIDE {
            let at = |step: usize| lane * across + (step % SIDE) * along;
            for step in 0..SIDE {
                let sum = field[at(step + SIDE - 1)] + field[at(step)] + field[at(step + 1)];
                out[at(step)] = sum / 3.0;
            }
        }
        out
    };
    // Twice each way, so that what is left has no corners.
    let across = run(&run(field, 1, SIDE), 1, SIDE);
    run(&run(&across, SIDE, 1), SIDE, 1)
}

/// `field` about nought, with most of it within one either way.
fn even(mut field: Vec<f32>) -> Vec<f32> {
    let count = field.len() as f32;
    let mean = field.iter().sum::<f32>() / count;
    let spread = (field.iter().map(|at| (at - mean).powi(2)).sum::<f32>() / count).sqrt();
    let by = 1.0 / spread.max(f32::EPSILON);
    for at in &mut field {
        *at = (*at - mean) * by;
    }
    field
}

/// `height` as a surface lit from above on the left.
fn lit(height: &[f32]) -> Vec<f32> {
    let at = |x: usize, y: usize| height[(y % SIDE) * SIDE + x % SIDE];
    let slope = (0..SIDE * SIDE)
        .map(|index| {
            let (x, y) = (index % SIDE, index / SIDE);
            at(x + 1, y + 1) - at(x + SIDE - 1, y + SIDE - 1)
        })
        .collect();
    even(slope)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_grain_keeps_the_colour_of_the_glass() {
        let field = field();
        let mean = field.iter().sum::<f32>() / field.len() as f32;
        assert!(mean.abs() < 0.35, "leans by {mean}");
        let spread = (field.iter().map(|at| at * at).sum::<f32>() / field.len() as f32).sqrt();
        assert!((0.3..1.8).contains(&spread), "spreads {spread}");
    }

    #[test]
    fn the_tile_meets_itself_at_the_edges() {
        let field = field();
        // How much one row differs from the next, inside and at the seam.
        let step = |from: usize, to: usize| {
            (0..SIDE)
                .map(|x| (field[from * SIDE + x] - field[to * SIDE + x]).abs())
                .sum::<f32>()
                / SIDE as f32
        };
        let inside = (0..SIDE - 1)
            .map(|y| step(y, y + 1))
            .fold(0.0_f32, f32::max);
        assert!(step(SIDE - 1, 0) <= inside * 1.05);
    }
}
