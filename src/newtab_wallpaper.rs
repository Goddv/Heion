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
    const SIDE: usize = 32;
    let pixels = (0..SIDE * SIDE)
        .map(|index| {
            let unit = |value: usize| (value as f32 + 0.5) / SIDE as f32;
            let (x, y) = (unit(index % SIDE), unit(index / SIDE));
            shade(background, stops, x, y, phase)
        })
        .collect();
    let image = egui::ColorImage::new([SIDE, SIDE], pixels);
    let texture = if let Some((_, mut texture)) = cached {
        texture.set(image, egui::TextureOptions::LINEAR);
        texture
    } else {
        ctx.load_texture("New Tab gradient", image, egui::TextureOptions::LINEAR)
    };
    ctx.data_mut(|data| data.insert_temp(id, ((phase, stops), texture.clone())));
    texture
}

/// The ground, the haze and the ribbon of a gradient. At night they are its
/// own; by day it is painted pale, with some of the accent in the ground and
/// the ribbon. More would turn to mud where it crosses the haze.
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
    [
        theme::mix(ground, accent, 0.16),
        haze,
        theme::mix(ribbon, accent, 0.30),
    ]
}

fn shade(
    background: NewTabBackground,
    [ground, haze, ribbon]: [Color32; 3],
    x: f32,
    y: f32,
    t: f32,
) -> Color32 {
    let curve = match background {
        NewTabBackground::Aurora => y - 0.45 - (x * 5.0 + t).sin() * 0.20,
        NewTabBackground::Tidelight => y + (x * 6.3 - t).sin() * 0.14 - 0.64,
        _ => ((x - 0.71).powi(2) * 0.8 + (y + 0.48).powi(2)).sqrt() - 0.98 - t.sin() * 0.08,
    };
    let around = (-curve.powi(2) * 17.0).exp();
    let along = (-(curve - 0.09).powi(2) * 72.0).exp();
    let colour = theme::mix(ground, haze, around * (0.45 + 0.40 * x));
    theme::mix(colour, ribbon, along * (0.36 + 0.28 * (x * 4.0 - t).cos()))
}

#[cfg(test)]
mod tests {
    use super::*;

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
