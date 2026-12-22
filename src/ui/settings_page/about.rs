//! Settings › About, the build and its engine, and Settings › Updates.

use super::*;
use crate::widgets::Controls as _;

pub(super) fn settings_about(ui: &mut Ui, palette: &Palette, actions: &mut Vec<UiAction>) {
    settings_section(ui, palette, tr("settings-build-and-engine"), |ui| {
        let icon = application_icon(ui, palette.dark);
        ui.horizontal(|ui| {
            if let Some(icon) = icon.as_ref() {
                ui.image((icon.id(), vec2(50.0, 50.0)));
            }
            ui.vertical(|ui| {
                ui.label(RichText::new(heion_core::APP_NAME).size(20.0).strong());
                ui.label(
                    RichText::new(crate::l10n::message(
                        "settings-version",
                        [("version", crate::updates::installed_version().into())],
                    ))
                    .color(palette.text_muted),
                );
            });
        });
        ui.add_space(8.0);
        about_detail(
            ui,
            palette,
            tr("settings-rendering-engine"),
            concat!("Servo ", env!("HEION_SERVO_VERSION"), " · WebRender"),
        );
        let toolkit = concat!(
            "egui ",
            env!("HEION_EGUI_VERSION"),
            " · winit ",
            env!("HEION_WINIT_VERSION")
        );
        let toolkit = if cfg!(target_os = "macos") {
            format!("{toolkit} · AppKit")
        } else {
            toolkit.to_owned()
        };
        about_detail(ui, palette, tr("settings-ui-toolkit"), &toolkit);
        ui.add_space(8.0);
        if ui.press(tr("settings-open-updates")).clicked() {
            actions.push(UiAction::OpenSettingsSection(
                crate::state::SettingsSection::Updates,
            ));
        }
    });

    settings_section(ui, palette, tr("settings-graphics"), |ui| {
        let adapter = crate::gpu::adapter();
        if !adapter.renderer.is_empty() {
            about_detail(
                ui,
                palette,
                tr("settings-graphics-adapter"),
                &adapter.renderer,
            );
            let driver = if adapter.vendor.is_empty() {
                adapter.version.clone()
            } else {
                format!("{} · {}", adapter.version, adapter.vendor)
            };
            about_detail(ui, palette, tr("settings-graphics-driver"), &driver);
        }
        about_detail(ui, palette, "WebGPU", crate::gpu::webgpu_backend_name());
    });
}

/// Settings › Updates: where the updater stands, checking and installing,
/// and how often and how quietly it does so.
pub(super) fn settings_updates(
    ui: &mut Ui,
    palette: &Palette,
    updates: &crate::updates::Snapshot,
    actions: &mut Vec<UiAction>,
) {
    settings_section(ui, palette, tr("settings-updates-status"), |ui| {
        about_detail(
            ui,
            palette,
            tr("settings-updates-installed"),
            &crate::updates::installed_version(),
        );
        if !updates.version.is_empty()
            && matches!(
                updates.status,
                crate::updates::Status::Available
                    | crate::updates::Status::Downloading
                    | crate::updates::Status::Staging
                    | crate::updates::Status::Ready
                    | crate::updates::Status::Installing
                    | crate::updates::Status::Installed
            )
        {
            about_detail(ui, palette, tr("settings-updates-latest"), &updates.version);
        }
        ui.add_space(6.0);
        note(ui, palette, updates.label());
        ui.add_space(10.0);
        ui.horizontal_wrapped(|ui| {
            if ui
                .press_if(updates.can_check, egui::Button::new(tr("updates-check")))
                .clicked()
            {
                actions.push(UiAction::CheckForUpdates);
            }
            if ui.press(tr("updates-release-notes")).clicked() {
                actions.push(UiAction::OpenUpdates);
            }
        });
        super::updates_page::update_buttons(ui, updates, actions);
    });
    if updates.enabled() {
        settings_section(ui, palette, tr("settings-updates-preferences"), |ui| {
            update_preferences(ui, palette, updates, actions);
        });
    }
}

pub(super) fn update_preferences(
    ui: &mut Ui,
    palette: &Palette,
    updates: &crate::updates::Snapshot,
    actions: &mut Vec<UiAction>,
) {
    use crate::updates::{CHECK_INTERVALS, Preference, check_interval_label};

    ui.add_space(10.0);
    let mut checks = updates.automatic_checks;
    if switch(
        ui,
        &mut checks,
        tr("updates-automatic-checks"),
        None,
        palette,
    ) {
        actions.push(UiAction::ConfigureUpdates(Preference::AutomaticChecks(
            checks,
        )));
    }
    ui.add_enabled_ui(checks, |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.label(tr("updates-check-frequency"));
            let mut interval = updates.check_interval;
            egui::ComboBox::from_id_salt("update_check_interval")
                .selected_text(tr(check_interval_label(interval)))
                .show_glass(ui, |ui| {
                    for (seconds, label) in CHECK_INTERVALS {
                        if ui
                            .selectable_value(&mut interval, seconds, tr(label))
                            .changed()
                        {
                            actions.push(UiAction::ConfigureUpdates(Preference::CheckInterval(
                                seconds,
                            )));
                        }
                    }
                });
        });
    });
    // A .deb or .rpm install asks for a password, so only an AppImage on
    // Linux can install by itself.
    if updates.automatic_install_available {
        ui.add_space(8.0);
        ui.add_enabled_ui(checks, |ui| {
            let mut automatic = updates.automatic_install;
            if switch(ui, &mut automatic, tr("updates-automatic"), None, palette) {
                actions.push(UiAction::ConfigureUpdates(Preference::AutomaticInstall(
                    automatic,
                )));
            }
        });
        note(
            ui,
            palette,
            tr(if cfg!(target_os = "macos") {
                "updates-automatic-hint"
            } else {
                "updates-automatic-hint-linux"
            }),
        );
    }
    ui.add_space(8.0);
    let mut notifications = updates.system_notifications;
    if switch(
        ui,
        &mut notifications,
        tr(if cfg!(target_os = "macos") {
            "updates-system-notifications"
        } else {
            "updates-desktop-notifications"
        }),
        None,
        palette,
    ) {
        actions.push(UiAction::ConfigureUpdates(Preference::SystemNotifications(
            notifications,
        )));
    }
    if updates.notifications_blocked {
        note(ui, palette, tr("updates-notifications-blocked"));
    }
}

pub(super) fn about_detail(ui: &mut Ui, palette: &Palette, label: &str, value: &str) {
    setting_row(ui, palette, label, Some(value), |_| {});
}
