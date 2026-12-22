//! Settings › Sidebar & Window: gestures, the sidebar, Space colours, bookmarks, the page frame and the trackpad.

use super::*;
use crate::widgets::Controls as _;

/// One swipe direction and what it does.
pub(crate) fn gesture_row(
    ui: &mut Ui,
    label: &str,
    hint: &str,
    slot: &mut crate::gestures::GestureAction,
    palette: &Palette,
) -> bool {
    let mut changed = false;
    ui.horizontal(|ui| {
        ui.label(RichText::new(label).size(13.0).color(palette.text));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            egui::ComboBox::from_id_salt(("gesture", label))
                .selected_text(slot.label())
                .show_glass(ui, |ui| {
                    for option in crate::gestures::GestureAction::ALL {
                        if ui
                            .selectable_label(*slot == option, option.label())
                            .clicked()
                        {
                            *slot = option;
                            changed = true;
                        }
                    }
                });
        });
    });
    if !hint.is_empty() {
        ui.label(RichText::new(hint).size(11.0).color(palette.text_muted));
    }
    ui.add_space(6.0);
    changed
}

pub(crate) fn settings_sidebar(
    ui: &mut Ui,
    chrome: &mut ChromeContext,
    palette: &Palette,
    actions: &mut Vec<UiAction>,
) {
    super::layout_editor::draw(ui, chrome.settings, palette, actions);
    // On Windows only once the window has a system backdrop to choose.
    #[cfg(any(target_os = "macos", target_os = "windows"))]
    if chrome.settings.layout.is_sidebar()
        && (cfg!(target_os = "macos") || chrome.native_glass.vibrancy_available)
    {
        use crate::settings::SidebarMaterial;

        // Whether the Mac's window has Liquid Glass behind it.
        let liquid = chrome.native_glass.window_backdrop;

        settings_section(ui, palette, tr("settings-sidebar-material"), |ui| {
            if choose(
                ui,
                palette,
                &mut chrome.settings.sidebar_material,
                &SidebarMaterial::ALL,
                |material| material.label(liquid),
            ) {
                actions.push(UiAction::SettingsChanged);
            }
            note(ui, palette, chrome.settings.sidebar_material.note(liquid));
        });
    }

    settings_section(ui, palette, tr("common-sidebar"), |ui| {
        for (value, label) in [
            (
                &mut chrome.settings.show_tab_counts,
                tr("settings-show-workspace-tab-counts"),
            ),
            (
                &mut chrome.settings.show_tab_favicons,
                tr("layout-show-site-icons"),
            ),
            (
                &mut chrome.settings.always_show_tab_close,
                tr("settings-always-show-tab-close-buttons"),
            ),
            (
                &mut chrome.settings.tab_previews,
                tr("settings-tab-previews"),
            ),
            (
                &mut chrome.settings.compact_sidebar,
                tr("settings-compact-rows"),
            ),
        ] {
            if switch(ui, value, label, None, palette) {
                actions.push(UiAction::SettingsChanged);
            }
        }
    });
    settings_section(ui, palette, tr("tabs-title"), |ui| {
        setting_row(
            ui,
            palette,
            tr("tabs-sleep-title"),
            Some(tr("tabs-sleep-description")),
            |ui| super::tabs_page::sleep_after_choice(ui, chrome, actions),
        );
        setting_row(ui, palette, tr("tabs-open-page"), None, |ui| {
            if ui.press(tr("tabs-open-button")).clicked() {
                actions.push(UiAction::OpenTabManager);
            }
        });
    });
    space_colour_settings(ui, chrome, palette, actions);
    bookmark_settings(ui, chrome, palette, actions);
    settings_section(ui, palette, tr("settings-toolbar"), |ui| {
        for (value, label) in [
            (
                &mut chrome.settings.show_forward_button,
                tr("settings-show-forward-button"),
            ),
            (
                &mut chrome.settings.show_reload_button,
                tr("settings-show-reload-button"),
            ),
        ] {
            if switch(ui, value, label, None, palette) {
                actions.push(UiAction::SettingsChanged);
            }
        }
        // Wherever the window's buttons sit in the sidebar: the Mac's traffic
        // lights, or the buttons Heion draws on Linux.
        if chrome.window_controls.is_some() {
            ui.add_space(6.0);
            if switch(
                ui,
                &mut chrome.settings.appearance.align_nav,
                tr("settings-centre-the-nav-row-on-the-window"),
                Some(tr("settings-native-window-control-alignment")),
                palette,
            ) {
                actions.push(UiAction::SettingsChanged);
            }
        }
    });
    if !chrome.settings.layout.is_sidebar() {
        settings_section(
            ui,
            palette,
            tr("settings-what-a-hidden-sidebar-leaves-at-the"),
            |ui| {
                if choose(
                    ui,
                    palette,
                    &mut chrome.settings.appearance.spine,
                    &theme::Spine::ALL,
                    theme::Spine::label,
                ) {
                    actions.push(UiAction::SettingsChanged);
                }
                note(ui, palette, chrome.settings.appearance.spine.note());
            },
        );
    }
    page_frame_settings(ui, chrome, palette, actions);
    settings_section(ui, palette, tr("settings-arrangement"), |ui| {
        ui.label(
            RichText::new(tr("settings-reset-sidebar-layout"))
                .size(11.5)
                .color(palette.text_muted),
        );
        ui.add_space(8.0);
        if ui.press(tr("settings-reset-to-defaults")).clicked() {
            actions.push(UiAction::ResetLayout);
        }
    });
}

/// The colour of the Space you are in, which marks it in the sidebar and
/// becomes the accent when the accent follows the active Space. Other Spaces
/// are coloured from their own menu, or when they are made.
pub(super) fn space_colour_settings(
    ui: &mut Ui,
    chrome: &mut ChromeContext,
    palette: &Palette,
    actions: &mut Vec<UiAction>,
) {
    let index = chrome.browser.active_workspace;
    let Some(space) = chrome.browser.workspaces.get(index) else {
        return;
    };
    let name = space.name.clone();
    let chosen = space.colour;
    let shown = chrome
        .browser
        .space_colour(index, chrome.settings.space_colour);
    settings_section(ui, palette, tr("settings-spaces"), |ui| {
        note(ui, palette, tr("settings-spaces-note"));
        ui.add_space(8.0);
        ui.push_id(("space_colour", index), |ui| {
            ui.horizontal(|ui| {
                let (dot, _) = ui.allocate_exact_size(vec2(14.0, 18.0), Sense::hover());
                ui.painter().circle_filled(dot.center(), 5.0, shown);
                ui.label(RichText::new(&name).size(13.0).color(palette.text));
            });
            if let Some(colour) =
                super::spaces::space_colour_swatches(ui, palette, shown, chosen, true)
            {
                actions.push(UiAction::SetSpaceColour(index, colour));
            }
        });
    });
}

/// Bookmark files: the pinned tabs, folders and favourites, in and out.
pub(super) fn bookmark_settings(
    ui: &mut Ui,
    chrome: &mut ChromeContext,
    palette: &Palette,
    actions: &mut Vec<UiAction>,
) {
    settings_section(ui, palette, tr("settings-bookmarks"), |ui| {
        note(ui, palette, tr("settings-bookmarks-note"));
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            if ui.press(tr("settings-import")).clicked() {
                actions.push(UiAction::ImportBookmarks);
            }
            if ui.press(tr("settings-export")).clicked() {
                actions.push(UiAction::ExportBookmarks);
            }
        });
        if !chrome.browser.bookmark_notice.is_empty() {
            note(ui, palette, chrome.browser.bookmark_notice.clone());
        }
    });
}

/// How the page sits in the window: the card or edge-to-edge frame, the gap,
/// and the outline and shadow around it.
pub(super) fn page_frame_settings(
    ui: &mut Ui,
    chrome: &mut ChromeContext,
    palette: &Palette,
    actions: &mut Vec<UiAction>,
) {
    use theme::Seam;

    // The Mac's two frames, on every platform, so Heion looks the same
    // everywhere.
    let frame_options: &[Seam] = &[Seam::Card, Seam::EdgeToEdge];
    let sidebar = chrome.settings.layout.is_sidebar();
    settings_section(ui, palette, tr("settings-page-frame"), |ui| {
        if sidebar {
            if choose(
                ui,
                palette,
                &mut chrome.settings.appearance.seam,
                frame_options,
                Seam::label,
            ) {
                actions.push(UiAction::SettingsChanged);
            }
            let seam = chrome.settings.appearance.seam;
            let detail = match seam {
                Seam::Card => tr("settings-page-frame-card"),
                Seam::EdgeToEdge => tr("settings-page-frame-edge-to-edge"),
                _ => seam.note(),
            };
            note(ui, palette, detail);

            // Windows sets the card's gap itself: Windows' spacing at the
            // sides, the caption buttons' height at the top.
            if !seam.closes_gap() && !cfg!(target_os = "windows") {
                ui.add_space(10.0);
                if tuning(
                    ui,
                    palette,
                    tr("settings-gap-around-the-content"),
                    &mut chrome.settings.appearance.gap,
                    0.0..=20.0,
                    |value| format!("{value:.0}pt"),
                )
                .settled
                {
                    actions.push(UiAction::SettingsChanged);
                }
            }
            ui.add_space(12.0);
        }

        if switch(
            ui,
            &mut chrome.settings.content_border,
            tr("settings-outline-around-content"),
            Some(tr("settings-accent-tinted-edge-framing-the-web-page")),
            palette,
        ) {
            actions.push(UiAction::SettingsChanged);
        }
        ui.add_space(10.0);

        if switch(
            ui,
            &mut chrome.settings.content_shadow,
            tr("settings-shadow-around-content"),
            Some(tr("settings-depth-under-the-card-on-a-window")),
            palette,
        ) {
            actions.push(UiAction::SettingsChanged);
        }
        if chrome.settings.content_shadow {
            ui.add_space(6.0);
            if widgets::slider(
                ui,
                &mut chrome.settings.content_shadow_amount,
                0.2..=2.0,
                palette,
            )
            .settled
            {
                actions.push(UiAction::SettingsChanged);
            }
            note(
                ui,
                palette,
                spread_note(chrome.settings.content_shadow_amount),
            );
        }
    });
}

pub(super) fn trackpad_settings(
    ui: &mut Ui,
    chrome: &mut ChromeContext,
    palette: &Palette,
    actions: &mut Vec<UiAction>,
) {
    settings_section(ui, palette, tr("settings-trackpad"), |ui| {
        if switch(
            ui,
            &mut chrome.settings.gestures.enabled,
            tr("settings-two-finger-swipes"),
            Some(tr("settings-a-quick-straight-flick-a-slow-or")),
            palette,
        ) {
            actions.push(UiAction::SettingsChanged);
        }
        if chrome.settings.gestures.enabled {
            ui.label(
                RichText::new(tr("settings-sidebar-space-swipes"))
                    .size(11.5)
                    .color(palette.text_muted),
            );
            ui.add_space(10.0);
            let mut changed = false;
            changed |= gesture_row(
                ui,
                tr("settings-swipe-right"),
                tr("settings-outside-sidebar"),
                &mut chrome.settings.gestures.right,
                palette,
            );
            changed |= gesture_row(
                ui,
                tr("settings-swipe-left"),
                "",
                &mut chrome.settings.gestures.left,
                palette,
            );
            let refresh_hint =
                if chrome.settings.gestures.down == crate::gestures::GestureAction::Reload {
                    tr("settings-pull-to-refresh")
                } else {
                    ""
                };
            changed |= gesture_row(
                ui,
                tr("settings-swipe-down"),
                refresh_hint,
                &mut chrome.settings.gestures.down,
                palette,
            );
            changed |= gesture_row(
                ui,
                tr("settings-swipe-up"),
                "",
                &mut chrome.settings.gestures.up,
                palette,
            );
            if changed {
                actions.push(UiAction::SettingsChanged);
            }
        }
    });
}
