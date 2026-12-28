//! Settings › Downloads.

use super::*;
use crate::widgets::Controls as _;

/// Downloads in Settings: where files go, and the files themselves.
pub(super) fn settings_downloads(
    ui: &mut Ui,
    chrome: &mut ChromeContext,
    palette: &Palette,
    actions: &mut Vec<UiAction>,
) {
    settings_section(ui, palette, tr("settings-saving-files"), |ui| {
        if switch(
            ui,
            &mut chrome.settings.downloads_auto,
            tr("settings-save-files-without-asking-where"),
            None,
            palette,
        ) {
            actions.push(UiAction::SettingsChanged);
        }
        let location = crate::l10n::message(
            "settings-download-location",
            [(
                "path",
                home_relative(&crate::downloads::downloads_dir()).into(),
            )],
        );
        setting_row(
            ui,
            palette,
            tr("settings-download-folder"),
            Some(&location),
            |ui| {
                if ui.press(tr("settings-download-folder-change")).clicked() {
                    actions.push(UiAction::ChooseDownloadsFolder);
                }
                if chrome.settings.downloads_folder.is_some()
                    && ui.press(tr("settings-download-folder-reset")).clicked()
                {
                    actions.push(UiAction::ResetDownloadsFolder);
                }
                if ui.press(tr("downloads-open-folder")).clicked() {
                    actions.push(UiAction::OpenDownloadsFolder);
                }
            },
        );
    });

    if ui
        .ctx()
        .data(|data| data.get_temp::<CardSearch>(settings_search_id()))
        .is_some()
    {
        return;
    }
    super::downloads_overview(ui, chrome, actions);
    super::downloads_list(ui, chrome, actions);
}
