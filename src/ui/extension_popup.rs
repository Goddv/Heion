//! Draw only the reviewed, static popup model in Heion controls.
use super::*;
use crate::extensions::{Entry, action::Item};
use crate::widgets;

pub(super) fn icon(ui: &Ui, entry: &Entry) -> Option<TextureHandle> {
    let (key, image) = entry.action.as_ref()?.icon.as_ref()?;
    let key = *key;
    let cached = ui.ctx().data(|d| d.get_temp::<TextureHandle>(key));
    Some(cached.unwrap_or_else(|| {
        let handle =
            ui.ctx()
                .load_texture("Toolbar icon", image.clone(), egui::TextureOptions::LINEAR);
        ui.ctx().data_mut(|d| d.insert_temp(key, handle.clone()));
        handle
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
    if !action.popup.is_empty() {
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
