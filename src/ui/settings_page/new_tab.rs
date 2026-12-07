//! Settings › New Tab.

use super::*;

pub(super) fn settings_new_tab(
    ui: &mut Ui,
    chrome: &mut ChromeContext,
    palette: &Palette,
    actions: &mut Vec<UiAction>,
) {
    settings_section(ui, palette, tr("settings-new-tabs"), |ui| {
        ui.label(
            RichText::new(tr("settings-open-with"))
                .size(12.0)
                .color(palette.text_muted),
        );
        let pages = [NewTabPage::HeionPage, NewTabPage::Homepage];
        let current = pages
            .iter()
            .position(|page| *page == chrome.settings.new_tab_page)
            .unwrap_or(0);
        if let Some(index) = widgets::segmented(
            ui,
            current,
            &[tr("settings-heion-page"), tr("settings-homepage")],
            palette,
        ) {
            chrome.settings.new_tab_page = pages[index];
            actions.push(UiAction::SettingsChanged);
        }
        ui.add_space(12.0);
        ui.label(
            RichText::new(tr("newtab-backdrop"))
                .size(12.0)
                .color(palette.text_muted),
        );
        egui::ComboBox::from_id_salt("layout-new-tab-background")
            .selected_text(chrome.settings.new_tab_background.label())
            .show_glass(ui, |ui| {
                let photo = chrome
                    .wallpaper
                    .texture
                    .is_some()
                    .then_some(NewTabBackground::CustomImage);
                for choice in NewTabBackground::offered().iter().copied().chain(photo) {
                    if ui
                        .selectable_value(
                            &mut chrome.settings.new_tab_background,
                            choice,
                            choice.label(),
                        )
                        .changed()
                    {
                        actions.push(UiAction::PersistSettings);
                    }
                }
            });
    });
}
