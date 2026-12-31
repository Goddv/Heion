//! Render extension output inside the browser-owned panel.
pub(crate) mod controls;
use super::*;
use crate::extensions::{Entry, action::Item};
use crate::widgets;

// A single grey glyph on transparency can disappear against the toolbar.
// Use it as a mask for the current text colour, preserving all other artwork.
fn template(image: &egui::ColorImage) -> bool {
    let (mut low, mut high) = (u8::MAX, 0);
    let mut transparent = false;
    for pixel in image.pixels() {
        transparent |= pixel.a() < 32;
        // Antialiased edges also contain the RGB of transparent neighbours.
        if pixel.a() < 224 {
            continue;
        }
        let [r, g, b, _] = pixel.to_srgba_unmultiplied();
        if r.max(g).max(b) - r.min(g).min(b) > 16 {
            return false;
        }
        low = low.min(g);
        high = high.max(g);
    }
    transparent && high >= low && high - low <= 32
}

pub(super) fn icon(ui: &Ui, entry: &Entry) -> Option<(TextureHandle, bool)> {
    let action = entry.action.as_ref()?;
    let (key, image) = if let Some(host) = entry.host.as_ref().filter(|_| entry.enabled) {
        action.icon_for(&host.view(ui.ctx()).icon)?
    } else {
        action.icon_for("")?
    };
    let key = *key;
    let cached = ui.ctx().data(|d| d.get_temp::<(TextureHandle, bool)>(key));
    Some(cached.unwrap_or_else(|| {
        let mask = template(image);
        let mut pixels = image.clone();
        if mask {
            for pixel in pixels.pixels_mut() {
                *pixel = Color32::from_white_alpha(pixel.a());
            }
        }
        let handle = ui
            .ctx()
            .load_texture("Toolbar icon", pixels, egui::TextureOptions::LINEAR);
        ui.ctx()
            .data_mut(|d| d.insert_temp(key, (handle.clone(), mask)));
        (handle, mask)
    }))
}

pub(super) fn show(ui: &mut Ui, palette: &Palette, entry: &Entry, actions: &mut Vec<UiAction>) {
    let Some(action) = entry.action.as_ref().filter(|_| entry.enabled) else {
        return;
    };
    if let Some(title) = &action.title
        && title != &entry.name
    {
        ui.add(egui::Label::new(RichText::new(title).color(palette.text).strong()).wrap());
    }
    if entry.interactive()
        && let Some(host) = &entry.host
    {
        let session = host.open();
        let view = host.view(ui.ctx());
        if view.close && view.session == session {
            ui.close();
            return;
        }
        let failed = view.failed;
        let controls = view.controls.clone().filter(|_| view.session == session);
        drop(view);
        ui.separator();
        if failed {
            ui.label(RichText::new(tr("extensions-stopped")).color(palette.danger));
        } else if let Some(controls) = controls {
            ui.push_id(("script-popup", entry.id, session), |ui| {
                controls::show(ui, palette, &controls, |index, kind, value| {
                    host.input(index, kind, value);
                });
            });
        } else {
            ui.label(tr("extensions-loading"));
        }
    } else if !action.popup.is_empty() {
        ui.push_id(("extension-popup", entry.id, &entry.name), |ui| {
            items(ui, palette, &action.popup, actions);
        });
    }
}

fn items(ui: &mut Ui, palette: &Palette, list: &[Item], actions: &mut Vec<UiAction>) {
    for (i, item) in list.iter().enumerate() {
        match item {
            Item::Text(line) | Item::Heading(line) => {
                let text = RichText::new(line).color(palette.text);
                let text = if matches!(item, Item::Heading(_)) {
                    text.strong().size(14.)
                } else {
                    text
                };
                ui.add(egui::Label::new(text).wrap());
            },
            Item::Link(label, url) => {
                let response =
                    widgets::action_button(ui, palette, Icon::ExternalLink, label, false);
                ui.add(
                    egui::Label::new(
                        RichText::new(url.origin().ascii_serialization())
                            .small()
                            .color(palette.text_muted),
                    )
                    .wrap(),
                );
                if response.on_hover_text(url.as_str()).clicked() {
                    actions.push(UiAction::OpenAddress(url.to_string()));
                    ui.close();
                }
            },
            Item::Details(label, body) => {
                let key = ui.make_persistent_id((i, label));
                let mut open = ui.data(|d| d.get_temp(key)).unwrap_or(false);
                let icon = if open {
                    Icon::CaretDown
                } else {
                    Icon::CaretRight
                };
                if widgets::action_button(ui, palette, icon, label, false).clicked() {
                    open = !open;
                    ui.data_mut(|d| d.insert_temp(key, open));
                }
                if open {
                    ui.indent(key, |ui| items(ui, palette, body, actions));
                }
            },
            Item::Divider => {
                ui.separator();
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_transparent_monochrome_logos_follow_toolbar_ink() {
        let image = |a, b| egui::ColorImage::new([2, 1], vec![a, b]);
        use egui::Color32 as C;
        assert!(template(&image(C::TRANSPARENT, C::DARK_GRAY)));
        assert!(template(&image(C::WHITE, C::TRANSPARENT)));
        assert!(!template(&image(C::TRANSPARENT, C::RED)));
        assert!(!template(&image(C::WHITE, C::BLACK)));
        assert!(!template(&image(C::BLACK, C::BLACK)));
    }
}
