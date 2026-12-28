//! Settings › About, the build and its engine, and Settings › Updates.

use super::*;
use crate::widgets::Controls as _;

pub(super) fn settings_about(ui: &mut Ui, palette: &Palette, actions: &mut Vec<UiAction>) {
    settings_section(ui, palette, tr("settings-build-and-engine"), |ui| {
        let icon = application_icon(ui, palette.dark);
        let size = Vec2::splat(56.0);
        let picture = |ui: &mut Ui| {
            if let Some(icon) = icon.as_ref() {
                ui.image((icon.id(), size));
            } else {
                ui.allocate_exact_size(size, Sense::hover());
            }
        };
        let version = crate::l10n::message(
            "settings-version",
            [("version", crate::updates::installed_version().into())],
        );
        headline_row(
            ui,
            palette,
            (size, picture),
            heion_core::APP_NAME,
            Some(&version),
            |ui| {
                if ui.press(tr("settings-open-updates")).clicked() {
                    actions.push(UiAction::OpenSettingsSection(SettingsSection::Updates));
                }
            },
        );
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

/// Settings › Updates: where the updater stands and the one step it waits
/// for, then how often and how quietly it does the rest.
pub(super) fn settings_updates(
    ui: &mut Ui,
    palette: &Palette,
    updates: &crate::updates::Snapshot,
    actions: &mut Vec<UiAction>,
) {
    use crate::updates::Status;

    settings_section(ui, palette, tr("settings-updates-status"), |ui| {
        let icon = match updates.status {
            Status::Current | Status::Store => Icon::CheckCircle,
            Status::Failed | Status::NoCompatible => Icon::Warning,
            Status::Available
            | Status::Downloading
            | Status::Staging
            | Status::Ready
            | Status::Installing
            | Status::Installed => Icon::Download,
            _ => Icon::Sync,
        };
        let size = Vec2::splat(48.0);
        let picture = |ui: &mut Ui| {
            let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
            icon_tile(ui.painter(), rect, icon, palette);
        };
        let mut about = format!(
            "{} {}",
            tr("settings-updates-installed"),
            crate::updates::installed_version()
        );
        if icon == Icon::Download && !updates.version.is_empty() {
            about = format!(
                "{about} · {} {}",
                tr("settings-updates-latest"),
                updates.version
            );
        }
        headline_row(
            ui,
            palette,
            (size, picture),
            updates.label().trim_end_matches('.'),
            Some(&about),
            |ui| {
                let mut step = |ui: &mut Ui, key: &'static str, main: bool, action: UiAction| {
                    if widgets::label_button(ui, palette, tr(key), 32.0, 28.0, main)
                        .on_hover_cursor(CursorIcon::PointingHand)
                        .clicked()
                    {
                        actions.push(action);
                    }
                };
                // Where the updater leaves installing and restarting to the
                // window, that is the step to take: Linux and Windows.
                let waiting = updates.can_restart || updates.can_install;
                if updates.can_restart {
                    step(ui, "updates-restart-now", true, UiAction::RestartToUpdate);
                }
                if updates.can_install {
                    step(ui, "updates-install-now", true, UiAction::InstallUpdate);
                }
                if updates.can_check {
                    step(ui, "updates-check", !waiting, UiAction::CheckForUpdates);
                }
                step(ui, "updates-release-notes", false, UiAction::OpenUpdates);
            },
        );
    });
    if updates.enabled() {
        settings_section(ui, palette, tr("settings-updates-preferences"), |ui| {
            update_preferences(ui, palette, updates, actions);
        });
    }
}

fn update_preferences(
    ui: &mut Ui,
    palette: &Palette,
    updates: &crate::updates::Snapshot,
    actions: &mut Vec<UiAction>,
) {
    use crate::updates::{CHECK_INTERVALS, Preference, check_interval_label};

    let mut checks = updates.automatic_checks;
    let label = tr("updates-automatic-checks");
    if switch(ui, &mut checks, label, None, palette) {
        actions.push(UiAction::ConfigureUpdates(Preference::AutomaticChecks(
            checks,
        )));
    }
    // What follows from the checks waits for them to be on.
    row_divider(ui, palette);
    ui.add_enabled_ui(checks, |ui| {
        setting_row(ui, palette, tr("updates-check-frequency"), None, |ui| {
            let mut interval = updates.check_interval;
            egui::ComboBox::from_id_salt("update_check_interval")
                .selected_text(tr(check_interval_label(interval)))
                .width(170.0)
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
        // A .deb or .rpm install asks for a password, so only an AppImage on
        // Linux can install by itself.
        if updates.automatic_install_available {
            let mut automatic = updates.automatic_install;
            let hint = tr(if cfg!(target_os = "macos") {
                "updates-automatic-hint"
            } else {
                "updates-automatic-hint-linux"
            });
            let label = tr("updates-automatic");
            if switch(ui, &mut automatic, label, Some(hint), palette) {
                actions.push(UiAction::ConfigureUpdates(Preference::AutomaticInstall(
                    automatic,
                )));
            }
        }
    });
    let mut notifications = updates.system_notifications;
    let blocked = updates
        .notifications_blocked
        .then(|| tr("updates-notifications-blocked"));
    if switch(
        ui,
        &mut notifications,
        tr(if cfg!(target_os = "macos") {
            "updates-system-notifications"
        } else {
            "updates-desktop-notifications"
        }),
        blocked,
        palette,
    ) {
        actions.push(UiAction::ConfigureUpdates(Preference::SystemNotifications(
            notifications,
        )));
    }
}

fn about_detail(ui: &mut Ui, palette: &Palette, label: &str, value: &str) {
    setting_row(ui, palette, label, Some(value), |_| {});
}
