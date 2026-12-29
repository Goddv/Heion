//! Settings › General › Saving files.

use super::*;
use crate::widgets::Controls as _;

/// Where files go. The list of downloaded files lives in Downloads.
pub(super) fn settings_downloads(
    ui: &mut Ui,
    chrome: &mut ChromeContext,
    palette: &Palette,
    actions: &mut Vec<UiAction>,
) {
    settings_section(ui, palette, "settings-saving-files", |ui| {
        if switch(
            ui,
            &mut chrome.settings.downloads_auto,
            tr("settings-save-files-without-asking-where"),
            None,
            palette,
        ) {
            actions.push(UiAction::SettingsChanged);
        }
        super::target_row(ui, "settings-download-folder", |ui| {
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

        setting_row(
            ui,
            palette,
            tr("common-downloads"),
            Some(tr("downloads-description")),
            |ui| {
                if widgets::action_button(ui, palette, Icon::Download, tr("common-open"), false)
                    .clicked()
                {
                    actions.push(UiAction::OpenDownloads);
                }
            },
        );
    });
}
