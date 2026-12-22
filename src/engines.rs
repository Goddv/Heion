//! The search engines' own icons.
//!
//! They ship with Heion, so that showing one never asks its engine for
//! anything.

use egui::load::SizedTexture;
use egui::{
    Atoms, Color32, Context, Id, Image, IntoAtoms as _, Painter, Rect, RichText, TextureHandle,
};

use crate::icons::{self, Icon};
use crate::settings::SearchEngine;

/// What stands in front of something that may be a search: the engine it goes
/// to, or an ordinary icon.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Mark {
    Icon(Icon),
    Engine(SearchEngine),
}

impl From<Icon> for Mark {
    fn from(icon: Icon) -> Self {
        Mark::Icon(icon)
    }
}

impl Mark {
    /// Paint it over `rect`. `ink` is for an ordinary icon: an engine keeps
    /// its own colours.
    pub fn paint(self, painter: &Painter, rect: Rect, ink: Color32) {
        match self {
            Mark::Icon(icon) => icons::draw_icon(painter, rect, icon, ink),
            Mark::Engine(engine) => paint(painter, rect, engine, 1.0),
        }
    }

    /// The same as part of a control's text, `size` points high.
    pub fn atoms(self, ctx: &Context, size: f32, ink: Color32) -> Atoms<'static> {
        match self {
            Mark::Icon(icon) => RichText::new(icon.glyph())
                .font(icons::phosphor_font(size))
                .color(ink)
                .into_atoms(),
            Mark::Engine(engine) => sized(ctx, engine, size).into_atoms(),
        }
    }
}

pub(crate) fn paint(painter: &Painter, rect: Rect, engine: SearchEngine, opacity: f32) {
    painter.image(
        texture(painter.ctx(), engine).id(),
        rect,
        Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0)),
        Color32::WHITE.gamma_multiply(opacity),
    );
}

/// The engine's icon and its name, for a menu.
pub(crate) fn named(ctx: &Context, engine: SearchEngine) -> Atoms<'static> {
    (sized(ctx, engine, 16.0), engine.label()).into_atoms()
}

fn sized(ctx: &Context, engine: SearchEngine, size: f32) -> Image<'static> {
    let side = egui::Vec2::splat(size);
    Image::from_texture(SizedTexture::new(texture(ctx, engine).id(), side))
        .fit_to_exact_size(side)
        .alt_text(engine.label())
}

fn texture(ctx: &Context, engine: SearchEngine) -> TextureHandle {
    let id = Id::unique("heion_search_engine").with(engine.label());
    if let Some(texture) = ctx.data(|data| data.get_temp::<TextureHandle>(id)) {
        return texture;
    }
    let texture = ctx.load_texture(
        engine.label(),
        picture(engine).unwrap_or_default(),
        // Mipmaps keep the artwork smooth beside a line of text.
        egui::TextureOptions::LINEAR.with_mipmap_mode(Some(egui::TextureFilter::Linear)),
    );
    ctx.data_mut(|data| data.insert_temp(id, texture.clone()));
    texture
}

fn picture(engine: SearchEngine) -> Option<egui::ColorImage> {
    let png = match engine {
        SearchEngine::DuckDuckGo => include_bytes!("../assets/engines/duckduckgo.png").as_slice(),
        SearchEngine::Google => include_bytes!("../assets/engines/google.png").as_slice(),
        SearchEngine::Bing => include_bytes!("../assets/engines/bing.png").as_slice(),
        SearchEngine::Startpage => include_bytes!("../assets/engines/startpage.png").as_slice(),
    };
    let pixels = image::load_from_memory(png).ok()?.into_rgba8();
    let size = [pixels.width() as usize, pixels.height() as usize];
    Some(egui::ColorImage::from_rgba_unmultiplied(
        size,
        pixels.as_raw(),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_engine_has_a_square_icon_with_nothing_behind_it() {
        for engine in SearchEngine::ALL {
            let icon = picture(engine).unwrap_or_else(|| panic!("no icon for {engine:?}"));
            let [width, height] = icon.resolution();
            assert_eq!(width, height, "{engine:?}");
            assert!(width >= 64, "{engine:?} is too small to be sharp");
            for corner in [0, width - 1, width * (height - 1), width * height - 1] {
                assert_eq!(icon.pixels()[corner].a(), 0, "{engine:?}");
            }
        }
    }
}
