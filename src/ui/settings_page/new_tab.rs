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
        ui.add_space(6.0);
        crate::ui::backdrops::gallery(ui, chrome, palette, actions);
    });
}
