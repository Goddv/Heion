//! Settings › Sidebar & Window: where the sidebar is, and what is in it.

use super::*;
use crate::settings::Layout;
use crate::widgets::Controls as _;

pub(super) fn layout_settings(
    ui: &mut Ui,
    chrome: &mut ChromeContext,
    palette: &Palette,
    actions: &mut Vec<UiAction>,
) {
    settings_section(ui, palette, tr("layout-customize"), |ui| {
        layouts(ui, chrome, palette, actions);
        if !chrome.settings.layout.is_sidebar() {
            let spine = &mut chrome.settings.appearance.spine;
            let about = spine.note();
            if choice_row(
                ui,
                palette,
                tr("settings-what-a-hidden-sidebar-leaves-at-the"),
                Some(about),
                spine,
                &theme::Spine::ALL,
                theme::Spine::label,
            ) {
                actions.push(UiAction::SettingsChanged);
            }
        }
        for (shown, label) in [
            (
                &mut chrome.settings.show_forward_button,
                tr("settings-show-forward-button"),
            ),
            (
                &mut chrome.settings.show_reload_button,
                tr("settings-show-reload-button"),
            ),
        ] {
            if switch(ui, shown, label, None, palette) {
                actions.push(UiAction::SettingsChanged);
            }
        }
        // Wherever the window's buttons sit in the sidebar: the Mac's traffic
        // lights, or the buttons Heion draws on Linux.
        if chrome.window_controls.is_some()
            && switch(
                ui,
                &mut chrome.settings.appearance.align_nav,
                tr("settings-centre-the-nav-row-on-the-window"),
                Some(tr("settings-native-window-control-alignment")),
                palette,
            )
        {
            actions.push(UiAction::SettingsChanged);
        }
    });
    settings_section(ui, palette, tr("layout-sidebar-sections"), |ui| {
        let settings = &mut *chrome.settings;
        for (visible, label) in [
            (&mut settings.show_essentials, tr("common-favourites")),
            (&mut settings.show_pinned_section, tr("sidebar-pinned-tabs")),
            (&mut settings.show_open_tabs, tr("sidebar-open-tabs")),
            (&mut settings.show_sidebar_tools, tr("layout-sidebar-tools")),
        ] {
            if switch(ui, visible, label, None, palette) {
                actions.push(UiAction::SettingsChanged);
            }
        }
        setting_row(
            ui,
            palette,
            tr("settings-arrangement"),
            Some(tr("settings-reset-sidebar-layout")),
            |ui| {
                if ui.press(tr("settings-reset-to-defaults")).clicked() {
                    actions.push(UiAction::ResetLayout);
                }
            },
        );
    });
}

/// The two layouts, each as a small window that shows under the pointer how
/// it works.
fn layouts(
    ui: &mut Ui,
    chrome: &mut ChromeContext,
    palette: &Palette,
    actions: &mut Vec<UiAction>,
) {
    const GAP: f32 = 20.0;
    let count = Layout::ALL.len();
    let width = picture_width(ui, count, GAP, 270.0);
    let spare = ui.available_width() - width * count as f32 - GAP * (count - 1) as f32;
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = GAP;
        ui.add_space(spare * 0.5);
        for layout in Layout::ALL {
            let selected = chrome.settings.layout == layout;
            let shown = &*chrome;
            let paint = |painter: &egui::Painter, at: Rect, acting: f32| {
                window_sketch(painter, shown, palette, at, layout, acting);
            };
            let label = layout.label();
            if picture_choice(ui, palette, width, selected, label, paint) {
                chrome.settings.layout = layout;
                actions.push(UiAction::SettingsChanged);
            }
        }
    });
}
