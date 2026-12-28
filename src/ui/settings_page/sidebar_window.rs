//! Settings › Sidebar & Window: the layout, the sidebar and what is in it,
//! the colour of the Space, the page frame and bookmarks. The trackpad's
//! swipes, which are under General, are here too.

use super::*;
use crate::widgets::Controls as _;

pub(crate) fn settings_sidebar(
    ui: &mut Ui,
    chrome: &mut ChromeContext,
    palette: &Palette,
    actions: &mut Vec<UiAction>,
) {
    layout_settings(ui, chrome, palette, actions);
    settings_section(ui, palette, tr("common-sidebar"), |ui| {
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
    page_frame_settings(ui, chrome, palette, actions);
    bookmark_settings(ui, chrome, palette, actions);
}

/// The colour of the Space you are in, which marks it in the sidebar and
/// becomes the accent when the accent follows the active Space. Other Spaces
/// are coloured from their own menu, or when they are made.
fn space_colour_settings(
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
        ui.push_id(("space_colour", index), |ui| {
            let size = Vec2::splat(32.0);
            let dot = |ui: &mut Ui| {
                let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
                let wash = shown.gamma_multiply(0.18);
                ui.painter().circle_filled(rect.center(), 16.0, wash);
                ui.painter().circle_filled(rect.center(), 8.0, shown);
            };
            let about = Some(tr("settings-spaces-note"));
            led_row(ui, palette, (size, dot), &name, about, |_| {});
            ui.add_space(4.0);
            if let Some(colour) =
                super::spaces::space_colour_swatches(ui, palette, shown, chosen, true)
            {
                actions.push(UiAction::SetSpaceColour(index, colour));
            }
        });
    });
}

/// Bookmark files: the pinned tabs, folders and favourites, in and out.
fn bookmark_settings(
    ui: &mut Ui,
    chrome: &mut ChromeContext,
    palette: &Palette,
    actions: &mut Vec<UiAction>,
) {
    settings_section(ui, palette, tr("settings-bookmarks"), |ui| {
        note(ui, palette, tr("settings-bookmarks-note"));
        ui.add_space(8.0);
        ui.horizontal_wrapped(|ui| {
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
fn page_frame_settings(
    ui: &mut Ui,
    chrome: &mut ChromeContext,
    palette: &Palette,
    actions: &mut Vec<UiAction>,
) {
    use theme::Seam;

    let sidebar = chrome.settings.layout.is_sidebar();
    settings_section(ui, palette, tr("settings-page-frame"), |ui| {
        let mut changed = false;
        if sidebar {
            let seam = &mut chrome.settings.appearance.seam;
            let about = match seam {
                Seam::Card => tr("settings-page-frame-card"),
                Seam::EdgeToEdge => tr("settings-page-frame-edge-to-edge"),
                _ => seam.note(),
            };
            changed |= choice_row(
                ui,
                palette,
                tr("settings-page-frame"),
                Some(about),
                seam,
                // The Mac's two frames, on every platform, so Heion looks the
                // same everywhere.
                &[Seam::Card, Seam::EdgeToEdge],
                Seam::label,
            );
            // Windows sets the card's gap itself: Windows' spacing at the
            // sides, the caption buttons' height at the top.
            if !seam.closes_gap() && !cfg!(target_os = "windows") {
                changed |= slider_row(
                    ui,
                    palette,
                    tr("settings-gap-around-the-content"),
                    &mut chrome.settings.appearance.gap,
                    0.0..=20.0,
                    |value| format!("{value:.0} pt"),
                );
            }
        }
        changed |= switch(
            ui,
            &mut chrome.settings.content_border,
            tr("settings-outline-around-content"),
            Some(tr("settings-accent-tinted-edge-framing-the-web-page")),
            palette,
        );
        changed |= switch(
            ui,
            &mut chrome.settings.content_shadow,
            tr("settings-shadow-around-content"),
            Some(tr("settings-depth-under-the-card-on-a-window")),
            palette,
        );
        if chrome.settings.content_shadow {
            changed |= slider_row(
                ui,
                palette,
                tr("settings-shadow-strength"),
                &mut chrome.settings.content_shadow_amount,
                0.2..=2.0,
                // A reading here, not a sentence.
                |value| spread_note(value).trim_end_matches(['.', '。']).to_owned(),
            );
        }
        if changed {
            actions.push(UiAction::SettingsChanged);
        }
    });
}

/// What a two-finger swipe each way does over a page.
pub(super) fn trackpad_settings(
    ui: &mut Ui,
    chrome: &mut ChromeContext,
    palette: &Palette,
    actions: &mut Vec<UiAction>,
) {
    use crate::gestures::GestureAction;

    settings_section(ui, palette, tr("settings-trackpad"), |ui| {
        let gestures = &mut chrome.settings.gestures;
        let mut changed = switch(
            ui,
            &mut gestures.enabled,
            tr("settings-two-finger-swipes"),
            Some(tr("settings-a-quick-straight-flick-a-slow-or")),
            palette,
        );
        if gestures.enabled {
            let refresh =
                (gestures.down == GestureAction::Reload).then(|| tr("settings-pull-to-refresh"));
            for (label, hint, slot) in [
                (
                    tr("settings-swipe-right"),
                    Some(tr("settings-outside-sidebar")),
                    &mut gestures.right,
                ),
                (tr("settings-swipe-left"), None, &mut gestures.left),
                (tr("settings-swipe-down"), refresh, &mut gestures.down),
                (tr("settings-swipe-up"), None, &mut gestures.up),
            ] {
                setting_row(ui, palette, label, hint, |ui| {
                    egui::ComboBox::from_id_salt(("gesture", label))
                        .selected_text(slot.label())
                        .width(170.0)
                        .show_glass(ui, |ui| {
                            for option in GestureAction::ALL {
                                changed |=
                                    ui.selectable_value(slot, option, option.label()).changed();
                            }
                        });
                });
            }
            note(ui, palette, tr("settings-sidebar-space-swipes"));
        }
        if changed {
            actions.push(UiAction::SettingsChanged);
        }
    });
}
