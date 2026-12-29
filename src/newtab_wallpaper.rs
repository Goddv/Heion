//! The New Tab gradients, which are entirely procedural, and how a picture
//! from the reader's own library is laid out.

use std::time::Duration;

use egui::epaint::RectShape;
use egui::{Color32, Context, CornerRadius, Id, Painter, Rect, TextureHandle, Ui, pos2, vec2};

use crate::pictures::Photo;
use crate::settings::NewTabBackground;
use crate::theme::{self, Palette};

/// Tick only while a wallpaper is visible and the window is active. Keep the
/// current phase while paused so the image does not jump when motion resumes.
pub(crate) fn phase(ui: &Ui, animate: bool) -> f32 {
    let (time, focused) = ui.input(|input| (input.time, input.focused));
    let id = Id::unique("new_tab_wallpaper_phase");
    if animate && focused {
        ui.ctx().request_repaint_after(Duration::from_millis(33));
    }
    ui.ctx().data_mut(|data| {
        let clock = data.get_temp_mut_or_insert_with(id, || (time, 0.0_f32));
        if animate && focused {
            clock.1 += (time - clock.0).clamp(0.0, 0.05) as f32 * 0.17;
        }
        clock.0 = time;
        clock.1
    })
}

pub(crate) fn paint(
    painter: &Painter,
    rect: Rect,
    corners: CornerRadius,
    background: NewTabBackground,
    palette: &Palette,
    photo: Option<&Photo>,
    animation: Option<f32>,
) {
    if !rect.is_positive() {
        return;
    }
    match background {
        NewTabBackground::CustomImage => {
            if let Some(photo) = photo {
                let uv = in_view(photo.texture.resolution_vec2(), rect.size(), photo.focus);
                painter.add(
                    RectShape::filled(rect, corners, Color32::WHITE)
                        .with_texture(photo.texture.id(), uv),
                );
                if photo.dim > 0.0 {
                    painter.rect_filled(rect, corners, Color32::BLACK.gamma_multiply(photo.dim));
                }
            }
        },
        background if background.animated() => {
            // Let the same antialiased rounded path that draws the frame
            // clip the wallpaper. Moving the corner of a coarse gradient
            // mesh leaves a diagonal notch when the viewport grows.
            let texture = gradient_texture(painter.ctx(), background, palette, animation);
            painter.add(
                RectShape::filled(rect, corners, Color32::WHITE).with_texture(
                    texture.id(),
                    Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                ),
            );
        },
        _ => {},
    }
}

/// The part of a picture of size `picture` that fills `page`, as a share of
/// it. `focus` is which end of it to keep where some has to be left out.
pub(crate) fn in_view(picture: egui::Vec2, page: egui::Vec2, focus: [f32; 2]) -> Rect {
    let scale = (page / picture).max_elem();
    let part = (page / (picture * scale)).min(vec2(1.0, 1.0));
    let from =
        (vec2(1.0, 1.0) - part) * vec2(focus[0], focus[1]).clamp(vec2(0.0, 0.0), vec2(1.0, 1.0));
    Rect::from_min_size(pos2(from.x, from.y), part)
}

/// The see-through backgrounds as a small picture: what is behind the window,
/// out of focus under frost and only a little under clear glass.
pub(crate) fn paint_glass(
    painter: &Painter,
    rect: Rect,
    corners: CornerRadius,
    background: NewTabBackground,
    palette: &Palette,
) {
    const SIZE: [usize; 2] = [96, 60];
    let clear = background == NewTabBackground::LiquidGlass;
    let id = Id::unique(("new_tab_glass_picture", clear));
    let key = (palette.surface, palette.accent, palette.dark);
    let kept = painter
        .ctx()
        .data(|data| data.get_temp::<((Color32, Color32, bool), TextureHandle)>(id));
    let texture = match kept {
        Some((made, texture)) if made == key => texture,
        _ => {
            let pools = [
                (0.18, 0.24, 0.30, palette.accent),
                (0.78, 0.80, 0.34, Color32::from_rgb(0x35, 0xd0, 0xba)),
                (0.88, 0.10, 0.24, Color32::from_rgb(0xc8, 0x6b, 0xd8)),
            ];
            let (soft, strength) = if clear { (0.55, 0.85) } else { (1.15, 0.42) };
            let mut pixels = Vec::with_capacity(SIZE[0] * SIZE[1]);
            for row in 0..SIZE[1] {
                for column in 0..SIZE[0] {
                    let x = (column as f32 + 0.5) / SIZE[0] as f32;
                    let y = (row as f32 + 0.5) / SIZE[1] as f32;
                    let mut colour = palette.surface;
                    for (left, top, size, tint) in pools {
                        let away = vec2(x - left, (y - top) * 0.62).length() / (size * soft);
                        colour =
                            crate::theme::mix(colour, tint, (-away * away * 2.0).exp() * strength);
                    }
                    if clear {
                        // Light caught along the glass.
                        let streak = (x + y * 0.5 - 0.62) / 0.16;
                        let light = (-streak * streak).exp() * 0.09;
                        colour = crate::theme::mix(colour, Color32::WHITE, light);
                    }
                    pixels.push(colour.to_opaque());
                }
            }
            let texture = painter.ctx().load_texture(
                "Heion glass picture",
                egui::ColorImage::new(SIZE, pixels),
                egui::TextureOptions::LINEAR,
            );
            painter
                .ctx()
                .data_mut(|data| data.insert_temp(id, (key, texture.clone())));
            texture
        },
    };
    painter.add(
        RectShape::filled(rect, corners, Color32::WHITE).with_texture(
            texture.id(),
            Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
        ),
    );
}

fn gradient_texture(
    ctx: &Context,
    background: NewTabBackground,
    palette: &Palette,
    animation: Option<f32>,
) -> TextureHandle {
    // The static swatches keep their own texture and never re-upload as the
    // full-size wallpaper animates. Both use a small, linearly filtered map.
    let id = Id::unique(("wallpaper-gradient", background as u8, animation.is_some()));
    let phase = animation.unwrap_or(0.5);
    let stops = stops(background, palette);
    let cached = ctx.data(|data| data.get_temp::<((f32, [Color32; 3]), TextureHandle)>(id));
    if let Some((last, texture)) = &cached
        && *last == (phase, stops)
    {
        return texture.clone();
    }
    let image = picture(background, stops, palette.dark, phase);
    let texture = if let Some((_, mut texture)) = cached {
        texture.set(image, egui::TextureOptions::LINEAR);
        texture
    } else {
        ctx.load_texture("New Tab gradient", image, egui::TextureOptions::LINEAR)
    };
    ctx.data_mut(|data| data.insert_temp(id, ((phase, stops), texture.clone())));
    texture
}

/// The gradient keeps its own ground. In daylight the accent follows
/// the moving ribbon, leaving a quiet background behind the clock.
fn stops(background: NewTabBackground, palette: &Palette) -> [Color32; 3] {
    let rgb = Color32::from_rgb;
    if palette.dark {
        return match background {
            NewTabBackground::Aurora => [rgb(13, 25, 54), rgb(50, 159, 142), rgb(133, 99, 209)],
            NewTabBackground::Tidelight => [rgb(11, 35, 68), rgb(34, 136, 206), rgb(100, 205, 225)],
            _ => [rgb(50, 20, 58), rgb(191, 76, 110), rgb(253, 160, 115)],
        };
    }
    let accent = crate::rim::vivid(palette.accent);
    let [ground, haze, ribbon] = match background {
        NewTabBackground::Aurora => [rgb(223, 237, 243), rgb(104, 206, 184), rgb(170, 142, 236)],
        NewTabBackground::Tidelight => [rgb(220, 233, 247), rgb(92, 168, 236), rgb(108, 214, 230)],
        _ => [rgb(251, 232, 228), rgb(242, 134, 152), rgb(255, 182, 112)],
    };
    // Keep the low sun warm even when the Space is green or blue.
    let tint = if background == NewTabBackground::Afterglow {
        0.12
    } else {
        0.25
    };
    [
        theme::mix(ground, Color32::WHITE, 0.52),
        theme::mix(haze, ground, 0.36),
        theme::mix(ribbon, accent, tint),
    ]
}

fn picture(
    background: NewTabBackground,
    stops: [Color32; 3],
    dark: bool,
    phase: f32,
) -> egui::ColorImage {
    match background {
        NewTabBackground::Aurora => gradient(stops, dark, |x| aurora(x, phase)),
        NewTabBackground::Tidelight => gradient(stops, dark, |x| tidelight(x, phase)),
        _ => gradient(stops, dark, |x| afterglow(x, phase)),
    }
}

/// Trace the folds once per column. Each point gives the amount of haze,
/// Space-coloured ribbon and reflected light, painted in that order.
fn gradient<F: Fn(f32) -> [f32; 3]>(
    stops: [Color32; 3],
    dark: bool,
    column: impl Fn(f32) -> F,
) -> egui::ColorImage {
    const WIDTH: usize = 160;
    const HEIGHT: usize = 112;
    let [ground, haze, ribbon] = stops.map(|c| [c.r(), c.g(), c.b()].map(f32::from));
    let mut pixels = vec![Color32::TRANSPARENT; WIDTH * HEIGHT];
    for col in 0..WIDTH {
        let sample = column((col as f32 + 0.5) / WIDTH as f32);
        for row in 0..HEIGHT {
            let [mist, dye, shine] = sample((row as f32 + 0.5) / HEIGHT as f32);
            let shine = shine.min(1.0) * if dark { 0.32 } else { 1.0 };
            // Round once, with stationary sub-byte dither so a slow fade
            // doesn't break into contour lines or shimmer when paused.
            let index = row * WIDTH + col;
            let noise = (index as u32).wrapping_mul(0x9e37_79b9) >> 24;
            let [r, g, b] = std::array::from_fn(|i| {
                let sky = ground[i] + (haze[i] - ground[i]) * mist;
                let colour = sky + (ribbon[i] - sky) * dye;
                (colour + (255.0 - colour) * shine + noise as f32 / 256.0) as u8
            });
            pixels[index] = Color32::from_rgb(r, g, b);
        }
    }
    egui::ColorImage::new([WIDTH, HEIGHT], pixels)
}

fn glow(distance: f32, radius: f32) -> f32 {
    (-(distance / radius).powi(2)).exp()
}

fn rise(distance: f32, softness: f32) -> f32 {
    let t = (0.5 + distance / softness).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// A curtain doubles back on the right. The fine rays travel along the
/// hem faster than the curtain moves and trail away into the upper sky.
fn aurora(x: f32, t: f32) -> impl Fn(f32) -> [f32; 3] {
    let drift = (t * 0.64).sin();
    let hem = 0.57
        + 0.18 * (5.2 * x - 0.8 + 0.39 * drift).sin()
        + 0.054 * (11.0 * x + 0.7 * t.cos()).sin()
        + 0.016 * (23.0 * x - 0.5 * drift).sin();
    let fold = 0.84 - 0.48 * x + 0.065 * (9.0 * x + 0.8 * drift).sin();
    let rays = 0.67
        + 0.14 * (39.0 * x - t).sin()
        + 0.09 * (109.0 * x - 1.7 * t).cos()
        + 0.06 * (226.0 * x + 0.8 * t).sin();
    let turn = glow(x - 0.82, 0.25);
    move |y| {
        let d = y - hem;
        let veil = glow(d + 0.07, 0.20) * rise(-d, 0.16);
        let silk = glow(y - fold, 0.12) * (0.8 - 0.6 * x);
        [
            veil * rays * (0.74 + 0.26 * turn),
            0.45 * silk + (0.19 + 0.22 * turn) * glow(d - 0.03, 0.08),
            0.64 * rays * glow(d, 0.013) + 0.45 * glow(y - fold - 0.065, 0.018),
        ]
    }
}

/// Long swells cross a shorter one coming in from the left. Only parts
/// of the crests face the light, so their reflections break up as they roll.
fn tidelight(x: f32, t: f32) -> impl Fn(f32) -> [f32; 3] {
    let far = 0.57 + 0.032 * (6.0 * x + 0.6 * t).sin();
    let swell = 0.70 + 0.087 * (5.1 * x - t).sin() + 0.035 * (9.0 * x + 0.7 * t).cos();
    let near = 0.88 - 0.11 * (3.8 * x + 0.8 * t).cos() - 0.11 * x;
    let glint = 0.50 + 0.30 * (17.0 * x - t).sin() + 0.19 * (36.0 * x + 1.3 * t).cos();
    let light = glow(x - 0.29, 0.20);
    let ripple = 0.01 * (52.0 * x + 0.71 * t).sin();
    let first = light * (0.24 + 0.18 * (71.0 * x + t).sin());
    let second = light * (0.21 + 0.15 * (57.0 * x - t).cos());
    move |y| {
        let wave = y - swell;
        let shore = y - near;
        [
            0.38 * rise(y - far, 0.34) + 0.38 * glow(wave - 0.07, 0.14),
            0.12 * glow(y + 0.30 * x, 0.29)
                + 0.23 * glow(y - far, 0.07)
                + 0.49 * glow(shore - 0.06, 0.13),
            first * glow(y - far + 0.022 - ripple, 0.011)
                + second * glow(y - far - 0.02 + ripple, 0.013)
                + 0.59 * glow(wave, 0.016) * glint
                + 0.40 * glow(shore, 0.024)
                + 0.30 * glow(wave - 0.044, 0.012) * (1.0 - glint),
        ]
    }
}

/// Light spills through the gap between two ridges. Long wisps passing
/// over the gap move independently of the hills below.
fn afterglow(x: f32, t: f32) -> impl Fn(f32) -> [f32; 3] {
    let pass = 0.68 + 0.025 * (0.42 * t).sin();
    let sun = glow(x - pass, 0.27);
    let foothill =
        0.80 - 0.36 * (x - 0.73).abs() + 0.029 * (13.0 * x).sin() + 0.010 * (41.0 * x).cos();
    let ridge =
        0.93 - 0.78 * (x - 0.57).powi(2) + 0.023 * (16.0 * x).cos() + 0.012 * (30.0 * x).sin();
    let wisp = 0.40 + 0.17 * x + 0.045 * (6.0 * x - 0.54 * t).sin();
    move |y| {
        let horizon = glow(y - 0.63, 0.23);
        let mist = rise(y - foothill, 0.037);
        [
            0.34 * horizon + 0.21 * mist + 0.41 * rise(y - ridge, 0.035),
            0.73 * sun * horizon * (1.0 - 0.86 * mist) + 0.15 * glow(y - wisp, 0.037),
            sun * sun * (0.77 * glow(y - 0.66, 0.062) + 0.51 * glow(y - wisp + 0.04, 0.017))
                + 0.28 * glow(y - foothill - 0.027, 0.070) * (1.0 - sun),
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn light_gradients_only_take_the_space_colour_in_the_ribbon() {
        let mut palette = theme::resolve(
            theme::ThemeMode::Light,
            false,
            theme::AccentColor::Blue,
            &theme::Appearance::default(),
        );
        for background in [
            NewTabBackground::Aurora,
            NewTabBackground::Tidelight,
            NewTabBackground::Afterglow,
        ] {
            palette.accent = Color32::from_rgb(0, 181, 144);
            let green = stops(background, &palette);
            palette.accent = Color32::from_rgb(163, 87, 224);
            let violet = stops(background, &palette);
            assert_eq!(green[..2], violet[..2]);
            assert_ne!(green[2], violet[2]);

            let still = picture(background, green, false, 0.5);
            let recoloured = picture(background, violet, false, 0.5);
            let later = picture(background, green, false, 2.0);
            assert_ne!(still.pixels(), later.pixels());
            assert!(
                still
                    .pixels()
                    .iter()
                    .zip(recoloured.pixels())
                    .any(|(a, b)| a.r().abs_diff(b.r()) > 8)
            );
            for image in [&still, &recoloured, &later] {
                for pixel in image.pixels().iter().take(image.pixels().len() / 10) {
                    assert!(
                        pixel.r().min(pixel.g()).min(pixel.b()) > 185,
                        "{background:?} {pixel:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn a_wide_picture_keeps_the_side_that_was_asked_for() {
        let (picture, page) = (vec2(400.0, 100.0), vec2(200.0, 100.0));
        let left = in_view(picture, page, [0.0, 0.5]);
        assert_eq!(left, Rect::from_min_max(pos2(0.0, 0.0), pos2(0.5, 1.0)));
        let right = in_view(picture, page, [1.0, 0.0]);
        assert_eq!(right, Rect::from_min_max(pos2(0.5, 0.0), pos2(1.0, 1.0)));
        // One of the page's own shape is all in view, wherever its focus is.
        let whole = in_view(vec2(800.0, 400.0), page, [0.1, 0.9]);
        assert_eq!(whole, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)));
    }
}
