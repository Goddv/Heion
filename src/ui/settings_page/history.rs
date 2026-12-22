//! Settings › History.

use super::*;

/// History in Settings: the same overview and list as the History page,
/// searched from here. Left out of a search across Settings, which looks for
/// options rather than pages visited.
pub(super) fn settings_history(
    ui: &mut Ui,
    chrome: &mut ChromeContext,
    palette: &Palette,
    actions: &mut Vec<UiAction>,
) {
    if ui
        .ctx()
        .data(|data| data.get_temp::<CardSearch>(settings_search_id()))
        .is_some()
    {
        return;
    }
    builtin_search(
        ui,
        palette,
        "settings_history_search",
        &mut chrome.browser.history_query,
        tr("chrome-search-history"),
    );
    ui.add_space(16.0);
    super::history_overview(ui, chrome);
    super::history_list(ui, chrome, actions);
    if !chrome.library.history.is_empty() {
        ui.add_space(8.0);
        danger_section(ui, palette, tr("chrome-clear-all-history"), |ui| {
            setting_row(ui, palette, tr("history-clear-note"), None, |ui| {
                let clear = egui::Button::new(
                    RichText::new(tr("history-clear-button")).color(danger_ink(palette)),
                )
                .fill(palette.danger);
                if crate::widgets::Controls::press_if(ui, true, clear).clicked() {
                    actions.push(UiAction::ClearHistory);
                }
            });
        });
    }
}

/// Ink that reads on a button filled with the danger colour, which is a
/// pale red under the dark theme and a deep one under the light.
pub(in crate::ui) fn danger_ink(palette: &Palette) -> egui::Color32 {
    if super::color_is_light(palette.danger) {
        egui::Color32::from_rgb(40, 12, 16)
    } else {
        egui::Color32::WHITE
    }
}
