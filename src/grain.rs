//! The textures of the bases: graphite, paper and sand, and frosted glass.
//!
//! Each is a picture that repeats, holding only how much lighter or darker
//! than the base a place is. It is laid over whatever colour the base has, at
//! the strength the reader chose, and always from the window's own corner, so
//! two surfaces side by side are one sheet. A tile is made the first time it
//! is wanted.

use egui::epaint::RectShape;
use egui::{Color32, ColorImage, Context, CornerRadius, Id, Mesh, Painter, Rect, TextureHandle};

use crate::glass;
use crate::theme::{Palette, Texture};

/// How many texels a tile is each way, and how many points.
const SIDE: usize = 512;
const POINTS: f32 = 256.0;
/// How long one base takes to give way to the next.
const FADE: f64 = 0.35;

/// Lay the texture of the palette's base over `rect`, `there` of it.
pub(crate) fn paint(
    painter: &Painter,
    rect: Rect,
    corners: CornerRadius,
    palette: &Palette,
    there: f32,
) {
    for (texture, amount) in shown(painter.ctx(), palette).into_iter().flatten() {
        lay(
            painter,
            rect,
            corners,
            texture,
            palette.dark,
            palette.appearance.base.dye(palette.accent),
            amount * there,
        );
    }
}

/// The same over a mesh that has just been filled with the base.
pub(crate) fn paint_mesh(painter: &Painter, mesh: &Mesh, palette: &Palette, there: f32) {
    for (texture, amount) in shown(painter.ctx(), palette).into_iter().flatten() {
        let dye = palette.appearance.base.dye(palette.accent);
        let ink = dye.gamma_multiply(amount * there);
        let tile = tile(painter.ctx(), texture, palette.dark);
        let mut over = Mesh::with_texture(tile.id());
        over.indices.clone_from(&mesh.indices);
        over.vertices
            .extend(mesh.vertices.iter().map(|vertex| egui::epaint::Vertex {
                pos: vertex.pos,
                uv: vertex.pos / POINTS,
                color: ink,
            }));
        painter.add(over);
    }
}

/// Lay one texture over `rect`, `dye` its colour, which is white for its own.
pub(crate) fn lay(
    painter: &Painter,
    rect: Rect,
    corners: CornerRadius,
    texture: Texture,
    dark: bool,
    dye: Color32,
    amount: f32,
) {
    if amount <= 0.0 || !rect.is_positive() {
        return;
    }
    let tile = tile(painter.ctx(), texture, dark);
    let uv = Rect::from_min_max(rect.min / POINTS, rect.max / POINTS);
    painter.add(
        RectShape::filled(rect, corners, dye.gamma_multiply(amount.min(1.0)))
            .with_texture(tile.id(), uv),
    );
}

/// The textures there are this frame and how much of each: one, or for a
/// moment after the base has changed the last one as well.
fn shown(ctx: &Context, palette: &Palette) -> [Option<(Texture, f32)>; 2] {
    #[derive(Clone, Copy)]
    struct Shown {
        now: Option<Texture>,
        before: Option<Texture>,
        since: f64,
    }
    let base = palette.appearance.base;
    let wanted = base.texture();
    let time = ctx.input(|input| input.time);
    let id = Id::unique("heion_base_texture");
    let shown = ctx.data_mut(|data| {
        let shown = data.get_temp_mut_or_insert_with(id, || Shown {
            now: wanted,
            before: None,
            since: f64::NEG_INFINITY,
        });
        if shown.now != wanted {
            *shown = Shown {
                now: wanted,
                before: shown.now,
                since: time,
            };
        }
        *shown
    });
    let part = if palette.material.animation > 0.0 {
        glass::ease_out(((time - shown.since) / FADE).clamp(0.0, 1.0) as f32)
    } else {
        1.0
    };
    if part < 1.0 {
        ctx.request_repaint();
    }
    [
        shown.now.map(|texture| (texture, base.texture * part)),
        shown
            .before
            .filter(|_| part < 1.0)
            .map(|texture| (texture, base.texture * (1.0 - part))),
    ]
}

/// The fine grain of frosted glass.
pub(crate) fn frost(painter: &Painter, rect: Rect, corners: CornerRadius, dark: bool) {
    let amount = if dark { 0.14 } else { 0.16 };
    lay(
        painter,
        rect,
        corners,
        Texture::Matte,
        dark,
        Color32::WHITE,
        amount,
    );
}

fn tile(ctx: &Context, texture: Texture, dark: bool) -> TextureHandle {
    let id = Id::unique(("heion_base_tile", texture, dark));
    if let Some(tile) = ctx.data(|data| data.get_temp::<TextureHandle>(id)) {
        return tile;
    }
    let tile = ctx.load_texture(
        "Heion base texture",
        picture(texture, dark),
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

/// What lightens and what darkens a base, and how much of each there is at
/// one step away from its colour.
struct Inks {
    light: [f32; 3],
    dark: [f32; 3],
    lighten: f32,
    darken: f32,
}

fn picture(texture: Texture, dark: bool) -> ColorImage {
    let field = field(texture);
    let (light, shade) = match texture {
        Texture::Matte | Texture::Brushed | Texture::Pencil => {
            ([226.0, 232.0, 242.0], [4.0, 5.0, 8.0])
        },
        Texture::Smooth | Texture::Laid | Texture::Cotton => {
            ([255.0, 253.0, 246.0], [84.0, 64.0, 38.0])
        },
        Texture::FineSand | Texture::MediumSand | Texture::CoarseSand => {
            ([255.0, 240.0, 208.0], [84.0, 56.0, 24.0])
        },
    };
    // A dark base has room above it and little below, and a light one the
    // other way about.
    let inks = Inks {
        light,
        dark: if dark { [0.0; 3] } else { shade },
        lighten: if dark { 0.040 } else { 0.34 },
        darken: if dark { 0.16 } else { 0.066 },
    };
    let pixels = field.iter().map(|&step| inks.at(step)).collect();
    ColorImage::new([SIDE, SIDE], pixels)
}

impl Inks {
    fn at(&self, step: f32) -> Color32 {
        let (ink, much) = if step > 0.0 {
            (self.light, self.lighten)
        } else {
            (self.dark, self.darken)
        };
        let alpha = (step.abs() * much).min(0.8);
        let part = |value: f32| (value * alpha).round() as u8;
        Color32::from_rgba_premultiplied(
            part(ink[0]),
            part(ink[1]),
            part(ink[2]),
            (alpha * 255.0).round() as u8,
        )
    }
}

/// How far each place is from the base's own colour, mostly within one step
/// of it either way. It meets itself at the edges.
fn field(texture: Texture) -> Vec<f32> {
    use std::f32::consts::TAU;
    let place = |index: usize| (index % SIDE, index / SIDE);
    match texture {
        Texture::Matte => {
            let tooth = lit(&even(blur(&noise(1), 1, 1)), 1);
            let dust = even(blur(&noise(2), 1, 1));
            let glint = noise(3);
            (0..SIDE * SIDE)
                .map(|at| {
                    // A flake here and there faces the light.
                    let flake = ((glint[at] - 0.994) / 0.006).max(0.0) * 3.2;
                    0.50 * tooth[at] + 0.40 * dust[at] + flake
                })
                .collect()
        },
        Texture::Brushed => {
            let long = even(blur(&noise(4), 90, 0));
            let short = even(blur(&noise(5), 22, 0));
            let dust = even(blur(&noise(6), 1, 1));
            (0..SIDE * SIDE)
                .map(|at| 0.72 * long[at] + 0.42 * short[at] + 0.16 * dust[at])
                .collect()
        },
        Texture::Pencil => {
            // Strokes laid down at a slant, caught by the tooth of the paper.
            let slanted = even(streak(&noise(7), 46));
            let finer = even(streak(&noise(8), 16));
            let tooth = even(blur(&noise(9), 2, 2));
            (0..SIDE * SIDE)
                .map(|at| {
                    let stroke = 0.85 * slanted[at] + 0.45 * finer[at];
                    0.78 * stroke * (0.72 + 0.42 * tooth[at]).max(0.0) + 0.22 * tooth[at]
                })
                .collect()
        },
        Texture::Smooth => {
            let relief = lit(&even(blur(&noise(10), 3, 3)), 2);
            let dust = even(blur(&noise(11), 1, 1));
            let mut field: Vec<f32> = (0..SIDE * SIDE)
                .map(|at| 0.34 * relief[at] + 0.20 * dust[at])
                .collect();
            fibres(&mut field, 150, 0.9);
            field
        },
        Texture::Laid => {
            let waver = even(blur(&noise(12), 40, 6));
            let relief = lit(&even(blur(&noise(13), 3, 3)), 2);
            (0..SIDE * SIDE)
                .map(|at| {
                    let (x, y) = place(at);
                    // A rib every four points, and a chain across them.
                    let rib = ((y as f32 / 8.0) * TAU + 0.35 * waver[at]).sin();
                    let along = (x % 128) as f32 - 64.0 + 1.2 * waver[at];
                    let chain = (-(along / 2.2).powi(2)).exp();
                    let edge = (-((along - 3.6) / 2.2).powi(2)).exp();
                    0.66 * rib - 1.1 * chain + 0.9 * edge + 0.36 * relief[at]
                })
                .collect()
        },
        Texture::Cotton => {
            let small = even(blur(&noise(14), 2, 2));
            let large = even(blur(&noise(15), 5, 5));
            let height: Vec<f32> = small
                .iter()
                .zip(&large)
                .map(|(small, large)| 0.60 * small + 0.80 * large)
                .collect();
            let relief = lit(&even(height), 2);
            let dust = even(blur(&noise(16), 1, 1));
            (0..SIDE * SIDE)
                .map(|at| 0.62 * relief[at] + 0.24 * dust[at])
                .collect()
        },
        Texture::FineSand => sand(200, 17),
        Texture::MediumSand => sand(120, 18),
        Texture::CoarseSand => sand(74, 19),
    }
}

/// Grains of sand, `across` of them from one side to the other, each lit from
/// above on the left.
fn sand(across: usize, seed: u32) -> Vec<f32> {
    let size = SIDE as f32 / across as f32;
    // Where the grain in each cell is, how light it is and how big.
    let kinds: Vec<Vec<f32>> = (0..4)
        .map(|part| draws(seed * 101 + part, across * across))
        .collect();
    let mut field = Vec::with_capacity(SIDE * SIDE);
    for y in 0..SIDE {
        for x in 0..SIDE {
            let at = (x as f32 / size, y as f32 / size);
            let cell = (at.0.floor() as i32, at.1.floor() as i32);
            let (mut nearest, mut second) = ((f32::MAX, 0, (0.0, 0.0)), f32::MAX);
            for down in -1..=1 {
                for right in -1..=1 {
                    let wrap = |value: i32| value.rem_euclid(across as i32) as usize;
                    let grain = wrap(cell.1 + down) * across + wrap(cell.0 + right);
                    let from = (
                        at.0 - (cell.0 + right) as f32 - 0.5 - 0.38 * kinds[0][grain],
                        at.1 - (cell.1 + down) as f32 - 0.5 - 0.38 * kinds[1][grain],
                    );
                    let big = 1.0 + 0.25 * kinds[2][grain];
                    let far = (from.0 * from.0 + from.1 * from.1).sqrt() / big;
                    if far < nearest.0 {
                        second = nearest.0;
                        nearest = (far, grain, from);
                    } else if far < second {
                        second = far;
                    }
                }
            }
            let (_, grain, from) = nearest;
            // Mostly alike, with a dark grain now and then and a clear one.
            let kind = kinds[3][grain];
            let tone = if kind > 0.90 {
                1.7
            } else if kind < -0.90 {
                -2.6
            } else {
                0.62 * kind
            };
            let light = -(from.0 + from.1) * 1.05;
            let between = (1.0 - (second - nearest.0) * 3.4).max(0.0);
            field.push(tone + light - 0.95 * between + 0.12);
        }
    }
    field
}

/// Short threads, scattered.
fn fibres(field: &mut [f32], count: usize, strength: f32) {
    let draw = draws(77, count * 4);
    for fibre in draw.as_chunks::<4>().0 {
        let (mut x, mut y) = (fibre[0] * SIDE as f32, fibre[1] * SIDE as f32);
        let mut heading = fibre[2] * std::f32::consts::PI;
        let long = 26.0 + 16.0 * fibre[3];
        for step in 0..long as usize {
            heading += fibre[3] * 0.05;
            x += heading.cos();
            y += heading.sin();
            let ends = (step as f32 / long * std::f32::consts::PI).sin();
            let wrap = |value: f32| (value.round() as i32).rem_euclid(SIDE as i32) as usize;
            let (column, row) = (wrap(x), wrap(y));
            field[row * SIDE + column] -= strength * ends;
            field[((row + 1) % SIDE) * SIDE + column] += 0.6 * strength * ends;
        }
    }
}

/// `count` numbers from −1 to 1, the same ones for the same `seed`.
fn draws(seed: u32, count: usize) -> Vec<f32> {
    let mut state = seed.wrapping_mul(0x9e37_79b9) | 1;
    (0..count)
        .map(|_| {
            state ^= state << 13;
            state ^= state >> 17;
            state ^= state << 5;
            (state >> 8) as f32 / 8_388_607.5 - 1.0
        })
        .collect()
}

fn noise(seed: u32) -> Vec<f32> {
    draws(seed, SIDE * SIDE)
}

/// `field` softened by `right` texels to either side and `down` above and
/// below, going round the edges.
fn blur(field: &[f32], right: usize, down: usize) -> Vec<f32> {
    let run = |field: &[f32], reach: usize, along: usize, across: usize| {
        if reach == 0 {
            return field.to_vec();
        }
        let mut out = vec![0.0; SIDE * SIDE];
        let span = 1.0 / (2 * reach + 1) as f32;
        for lane in 0..SIDE {
            let at = |step: usize| lane * across + (step % SIDE) * along;
            let mut sum: f32 = (0..=2 * reach)
                .map(|step| field[at(step + SIDE - reach)])
                .sum();
            for step in 0..SIDE {
                out[at(step)] = sum * span;
                sum += field[at(step + reach + 1)] - field[at(step + SIDE - reach)];
            }
        }
        out
    };
    // Twice, so that what is left has no corners.
    let mut field = run(field, right, 1, SIDE);
    field = run(&field, right, 1, SIDE);
    field = run(&field, down, SIDE, 1);
    run(&field, down, SIDE, 1)
}

/// `field` drawn out along a slant, `long` texels of it.
fn streak(field: &[f32], long: usize) -> Vec<f32> {
    let mut out = vec![0.0; SIDE * SIDE];
    let span = 1.0 / long as f32;
    for from in 0..SIDE {
        let at = |step: usize| {
            let step = step % SIDE;
            ((SIDE - step) % SIDE) * SIDE + (from + step) % SIDE
        };
        let mut sum: f32 = (0..long).map(|step| field[at(step)]).sum();
        for step in 0..SIDE {
            out[at(step + long / 2)] = sum * span;
            sum += field[at(step + long)] - field[at(step)];
        }
    }
    out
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
fn lit(height: &[f32], reach: usize) -> Vec<f32> {
    let at = |x: usize, y: usize| height[(y % SIDE) * SIDE + x % SIDE];
    let slope = (0..SIDE * SIDE)
        .map(|index| {
            let (x, y) = (index % SIDE, index / SIDE);
            at(x + reach, y + reach) - at(x + SIDE - reach, y + SIDE - reach)
        })
        .collect();
    even(slope)
}

#[cfg(test)]
mod tests {
    use super::*;

    const EVERY: [Texture; 9] = [
        Texture::Matte,
        Texture::Brushed,
        Texture::Pencil,
        Texture::Smooth,
        Texture::Laid,
        Texture::Cotton,
        Texture::FineSand,
        Texture::MediumSand,
        Texture::CoarseSand,
    ];

    #[test]
    fn a_texture_keeps_the_colour_of_its_base() {
        for texture in EVERY {
            let field = field(texture);
            assert_eq!(field.len(), SIDE * SIDE);
            let mean = field.iter().sum::<f32>() / field.len() as f32;
            assert!(mean.abs() < 0.35, "{texture:?} leans by {mean}");
            let spread = (field.iter().map(|at| at * at).sum::<f32>() / field.len() as f32).sqrt();
            assert!((0.3..1.8).contains(&spread), "{texture:?} spreads {spread}");
        }
    }

    #[test]
    fn a_tile_meets_itself_at_the_edges() {
        for texture in EVERY {
            let field = field(texture);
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
            assert!(step(SIDE - 1, 0) <= inside * 1.05, "{texture:?}");
        }
    }
}
