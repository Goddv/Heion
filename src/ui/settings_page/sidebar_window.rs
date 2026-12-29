//! Settings › Tabs & Sidebar.

use super::*;

pub(super) fn settings_sidebar(
    ui: &mut Ui,
    chrome: &mut ChromeContext,
    palette: &Palette,
    actions: &mut Vec<UiAction>,
) {
    layout_settings(ui, chrome, palette, actions);
    settings_section(ui, palette, "common-sidebar", |ui| {
        // On Windows only once the window has a system backdrop to choose.
        #[cfg(any(target_os = "macos", target_os = "windows"))]
        if chrome.settings.layout.is_sidebar()
            && (cfg!(target_os = "macos") || chrome.native_glass.vibrancy_available)
        {
            use crate::settings::SidebarMaterial;

            // Whether the Mac's window has Liquid Glass behind it.
            let liquid = chrome.native_glass.window_backdrop;
            let material = &mut chrome.settings.sidebar_material;
            let about = material.note(liquid);
            if choice_row(
                ui,
                palette,
                tr("settings-sidebar-material"),
                Some(about),
                material,
                &SidebarMaterial::ALL,
                |material| material.label(liquid),
            ) {
                actions.push(UiAction::SettingsChanged);
            }
        }
        for (value, label) in [
            (
                &mut chrome.settings.compact_sidebar,
                tr("settings-compact-rows"),
            ),
            (
                &mut chrome.settings.show_tab_favicons,
                tr("layout-show-site-icons"),
            ),
            (
                &mut chrome.settings.tab_previews,
                tr("settings-tab-previews"),
            ),
            (
                &mut chrome.settings.always_show_tab_close,
                tr("settings-always-show-tab-close-buttons"),
            ),
            (
                &mut chrome.settings.show_tab_counts,
                tr("settings-show-workspace-tab-counts"),
            ),
        ] {
            if switch(ui, value, label, None, palette) {
                actions.push(UiAction::SettingsChanged);
            }
        }
    });
    settings_section(ui, palette, "tabs-title", |ui| {
        super::target_row(ui, "tabs-sleep-title", |ui| {
            setting_row(
                ui,
                palette,
                tr("tabs-sleep-title"),
                Some(tr("tabs-sleep-description")),
                |ui| super::tabs_page::sleep_after_choice(ui, chrome, actions),
            );
        });
        setting_row(ui, palette, tr("tabs-open-page"), None, |ui| {
            if widgets::action_button(ui, palette, Icon::Tabs, tr("tabs-open-button"), false)
                .clicked()
            {
                actions.push(UiAction::OpenTabManager);
            }
        });
    });
}
