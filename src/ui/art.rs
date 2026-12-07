//! The application's icon, profile avatars and site icons.

use super::*;

/// Heion's icon, for drawing at `size` points.
pub(crate) fn application_icon(ui: &Ui, dark: bool) -> Option<TextureHandle> {
    let icon_id = Id::unique(("application_icon", dark));
    let icon = ui
        .ctx()
        .data(|data| data.get_temp::<TextureHandle>(icon_id));
    icon.or_else(|| {
        let png = if dark {
            include_bytes!("../../assets/icon/heion-macos-dark-512.png").as_slice()
        } else {
            include_bytes!("../../assets/icon/heion-512.png").as_slice()
        };
        let pixels = image::load_from_memory(png).ok()?.into_rgba8();
        let color = egui::ColorImage::from_rgba_unmultiplied(
            [pixels.width() as usize, pixels.height() as usize],
            pixels.as_raw(),
        );
        let texture = ui.ctx().load_texture(
            "Heion icon",
            color,
            // Mipmaps keep the artwork smooth at badge sizes.
            egui::TextureOptions::LINEAR.with_mipmap_mode(Some(egui::TextureFilter::Linear)),
        );
        ui.ctx()
            .data_mut(|data| data.insert_temp(icon_id, texture.clone()));
        Some(texture)
    })
}

/// A profile's picture: its photo where it has one, otherwise its initial in
/// a circle coloured from its name, so each profile keeps its own colour.
pub(crate) fn paint_profile_avatar(ui: &Ui, rect: Rect, id: &str, name: &str) {
    #[derive(Clone)]
    struct Cached {
        generation: u64,
        texture: Option<TextureHandle>,
    }
    let generation = crate::profiles::PHOTO_GENERATION.load(std::sync::atomic::Ordering::Relaxed);
    let key = Id::unique("heion_profile_photo").with(id);
    let cached = ui
        .ctx()
        .data(|data| data.get_temp::<Cached>(key))
        .filter(|cached| cached.generation == generation);
    let texture = match cached {
        Some(cached) => cached.texture,
        None => {
            let texture = crate::profiles::photo_path(id)
                .and_then(|path| std::fs::read(path).ok())
                .and_then(|bytes| image::load_from_memory(&bytes).ok())
                .map(|picture| {
                    let pixels = picture.into_rgba8();
                    let colour = egui::ColorImage::from_rgba_unmultiplied(
                        [pixels.width() as usize, pixels.height() as usize],
                        pixels.as_raw(),
                    );
                    ui.ctx().load_texture(
                        format!("profile photo {id}"),
                        colour,
                        egui::TextureOptions::LINEAR
                            .with_mipmap_mode(Some(egui::TextureFilter::Linear)),
                    )
                });
            ui.ctx().data_mut(|data| {
                data.insert_temp(
                    key,
                    Cached {
                        generation,
                        texture: texture.clone(),
                    },
                )
            });
            texture
        },
    };
    let radius = rect.width().min(rect.height()) * 0.5;
    if let Some(texture) = texture {
        egui::Image::from_texture((texture.id(), rect.size()))
            .corner_radius(CornerRadius::same(radius.round() as u8))
            .paint_at(ui, rect);
        return;
    }
    let hash = name.bytes().fold(0_usize, |hash, byte| {
        hash.wrapping_mul(31).wrapping_add(byte as usize)
    });
    let colour = crate::theme::workspace_color(hash);
    ui.painter().circle_filled(rect.center(), radius, colour);
    let initial = name
        .chars()
        .next()
        .map(|c| c.to_uppercase().collect::<String>())
        .unwrap_or_default();
    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        initial,
        FontId::proportional(radius * 0.92),
        if color_is_light(colour) {
            Color32::from_black_alpha(190)
        } else {
            Color32::WHITE
        },
    );
}

pub(crate) fn paint_application_icon(ui: &Ui, rect: Rect, dark: bool) {
    if let Some(icon) = application_icon(ui, dark) {
        ui.painter().image(
            icon.id(),
            rect,
            Rect::from_min_max(egui::Pos2::ZERO, pos2(1.0, 1.0)),
            Color32::WHITE,
        );
    }
}

/// Paint a cached icon in a visible row and let the caller choose its fallback.
pub(crate) fn paint_site_icon(
    ui: &Ui,
    cache: &crate::favicons::Store,
    url: &str,
    rect: Rect,
) -> bool {
    if ui.is_rect_visible(rect)
        && let Some(texture) = cache.get(ui.ctx(), url)
    {
        texture.paint(ui.painter(), rect, ui.visuals().dark_mode, 1.0);
        return true;
    }
    false
}
