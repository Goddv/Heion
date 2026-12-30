//! Settings and the address bar share the same site protection rules.
//! Defer writes to UiAction so painting a frame never changes the profile.

use super::*;
use crate::blocking::Blocker;
use crate::l10n::message;
use crate::widgets::action_button;

fn count_label(count: u64) -> String {
    message("blocking-count", [("count", count.into())])
}

pub(in crate::ui) fn site_controls(
    ui: &mut Ui,
    palette: &Palette,
    blocker: &Blocker,
    host: &str,
    private: bool,
    actions: &mut Vec<UiAction>,
) {
    let state = if private {
        SiteState::Private(blocker.enabled())
    } else if blocker.enabled() {
        SiteState::Site {
            host,
            excepted: blocker.excepted(host),
            blocked: blocker.blocked_for(host),
        }
    } else {
        SiteState::Off
    };
    site_row(ui, palette, state, actions);
}

/// In a private Space the control has no address to save and no counter to show.
#[derive(Clone, Copy)]
enum SiteState<'a> {
    Private(bool),
    Off,
    Site {
        host: &'a str,
        excepted: bool,
        blocked: u64,
    },
}

fn site_row(ui: &mut Ui, palette: &Palette, state: SiteState, actions: &mut Vec<UiAction>) {
    ui.add_space(6.);
    ui.separator();
    let (mut enabled, hint) = match state {
        SiteState::Private(enabled) => (enabled, tr("blocking-private").to_owned()),
        SiteState::Off => (false, tr("blocking-global-off").to_owned()),
        SiteState::Site {
            excepted, blocked, ..
        } => (!excepted, count_label(blocked)),
    };
    let editable = matches!(state, SiteState::Site { .. });
    ui.add_enabled_ui(editable, |ui| {
        if widgets::toggle_row(ui, &mut enabled, tr("blocking-for-site"), None, palette)
            && let SiteState::Site { host, .. } = state
        {
            actions.push(UiAction::SetBlockingException {
                host: host.to_owned(),
                excepted: !enabled,
            });
        }
    });
    ui.add(egui::Label::new(RichText::new(hint).size(12.).color(palette.text_muted)).wrap());
    if editable {
        if action_button(ui, palette, Icon::Reload, tr("chrome-reload"), false).clicked() {
            actions.push(UiAction::Reload);
            ui.close();
        }
    } else if action_button(ui, palette, Icon::Gear, tr("blocking-title"), false).clicked() {
        actions.push(UiAction::OpenSetting("blocking-title"));
        ui.close();
    }
}

pub(super) fn protection_settings(
    ui: &mut Ui,
    chrome: &ChromeContext,
    palette: &Palette,
    actions: &mut Vec<UiAction>,
) {
    let blocker = chrome.blocking;
    settings_section(ui, palette, "blocking-title", |ui| {
        let mut enabled = blocker.enabled();
        if switch(
            ui,
            &mut enabled,
            tr("blocking-enabled"),
            Some(tr("blocking-detail")),
            palette,
        ) {
            actions.push(UiAction::SetBlockingEnabled(enabled));
        }
        let private = chrome.browser.workspaces[chrome.browser.active_workspace].private;
        if !private {
            note(ui, palette, count_label(blocker.blocked_count()));
        }
        note(ui, palette, tr("blocking-private"));
        let exceptions = blocker.exceptions();
        if private || exceptions.is_empty() {
            return;
        }
        ui.add_space(6.);
        ui.label(weighted(tr("blocking-exceptions"), 14., 600., palette.text));
        let records = exceptions
            .iter()
            .map(|host| Kept {
                name: host.clone(),
                detail: tr("blocking-excepted").into(),
                remove: message(
                    "blocking-remove-exception",
                    [("host", host.as_str().into())],
                ),
            })
            .collect::<Vec<_>>();
        if let Some(index) = kept_list(ui, palette, chrome.browser.active_tab, &records) {
            actions.push(UiAction::SetBlockingException {
                host: exceptions[index].clone(),
                excepted: false,
            });
        }
        if action_button(ui, palette, Icon::Reset, tr("blocking-reset"), false).clicked() {
            actions.push(UiAction::ResetBlockingExceptions);
        }
    });
}

pub(super) fn extension_settings(
    ui: &mut Ui,
    chrome: &ChromeContext,
    palette: &Palette,
    actions: &mut Vec<UiAction>,
) {
    settings_section(ui, palette, "extensions-title", |ui| {
        if chrome.browser.workspaces[chrome.browser.active_workspace].private {
            note(ui, palette, tr("blocking-private"));
            return;
        }
        extension_list(
            ui,
            palette,
            chrome.extensions.all(),
            chrome.browser.extension_error.as_deref(),
            actions,
        );
    });
}

fn extension_list(
    ui: &mut Ui,
    palette: &Palette,
    entries: &[crate::extensions::Entry],
    error: Option<&str>,
    actions: &mut Vec<UiAction>,
) {
    note(ui, palette, tr("extensions-trust"));
    if action_button(ui, palette, Icon::FolderOpen, tr("extensions-load"), true).clicked() {
        actions.push(UiAction::ChooseExtensionFolder);
    }
    if let Some(error) = error {
        let ink = theme::contrasting_ink(palette.surface, palette.danger, 4.5);
        let detail = message("extensions-error", [("reason", error.into())]);
        ui.add(egui::Label::new(RichText::new(detail).color(ink)).wrap());
    }
    for entry in entries {
        ui.push_id(entry.id, |ui| {
            let mut enabled = entry.enabled;
            let info = message(
                "extensions-details",
                [
                    ("version", entry.version.as_str().into()),
                    ("manifest", entry.manifest_version.into()),
                    ("styles", entry.styles.into()),
                    ("rules", entry.rules.into()),
                ],
            );
            if switch(ui, &mut enabled, &entry.name, Some(&info), palette) {
                actions.push(UiAction::SetExtensionEnabled {
                    id: entry.id,
                    enabled,
                });
            }
            if !entry.hosts.is_empty() {
                ui.label(weighted(tr("extensions-sites"), 12.5, 600., palette.text));
                egui::ScrollArea::vertical()
                    .max_height(100.)
                    .show(ui, |ui| {
                        for host in &entry.hosts {
                            ui.add(
                                egui::Label::new(
                                    RichText::new(host).size(12.5).color(palette.text_muted),
                                )
                                .wrap(),
                            );
                        }
                    });
            }
            let remove = action_button(ui, palette, Icon::Trash, tr("common-remove"), false);
            remove.widget_info(|| {
                egui::WidgetInfo::labeled(
                    egui::Role::Button,
                    true,
                    format!("{} · {}", tr("common-remove"), entry.name),
                )
            });
            if remove.clicked() {
                actions.push(UiAction::RemoveExtension(entry.id));
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Event, Modifiers, PointerButton, RawInput, Shape};

    fn click(
        label: &str,
        mut draw: impl FnMut(&mut Ui, &Palette, &mut Vec<UiAction>),
    ) -> Vec<UiAction> {
        let ctx = egui::Context::default();
        crate::redraw::install_fonts(&ctx);
        let palette = theme::resolve(
            theme::ThemeMode::Light,
            false,
            theme::AccentColor::Sky,
            &theme::Appearance::default(),
        );
        let mut actions = Vec::new();
        let mut frame = |events| {
            let input = RawInput {
                events,
                ..Default::default()
            };
            let mut output = ctx.run_ui(input, |ui| {
                ui.set_width(228.);
                draw(ui, &palette, &mut actions);
            });
            output.textures_delta.clear();
            output.shapes
        };
        let pos = frame(vec![])
            .iter()
            .find_map(|s| match &s.shape {
                Shape::Text(t) if t.galley.text() == label => Some(t.pos + t.galley.size() * 0.5),
                _ => None,
            })
            .expect("visible control");
        let press = |pressed| Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        frame(vec![Event::PointerMoved(pos), press(true)]);
        frame(vec![press(false)]);
        actions
    }

    #[test]
    fn only_a_regular_site_can_change_its_exception() {
        let toggle = |state| {
            click(tr("blocking-for-site"), |ui, palette, actions| {
                site_row(ui, palette, state, actions);
            })
        };
        for excepted in [false, true] {
            let site = SiteState::Site {
                host: "www.example.org",
                excepted,
                blocked: 3,
            };
            assert!(matches!(toggle(site).as_slice(),
                [UiAction::SetBlockingException { host, excepted: next }]
                    if host == "www.example.org" && *next != excepted));
            assert!(toggle(SiteState::Private(!excepted)).is_empty());
        }
        assert!(toggle(SiteState::Off).is_empty());
    }

    #[test]
    fn imported_styles_need_an_explicit_action_to_enable() {
        let root = tempfile::tempdir().unwrap();
        let mut extensions =
            crate::extensions::Extensions::from_path(Some(root.path().join("extensions.json")));
        std::fs::write(
            root.path().join("manifest.json"),
            r#"{
            "name":"Reader", "version":"1.0", "manifest_version":3,
            "content_scripts":[{"matches":["https://example.org/*"],"css":["read.css"]}]
        }"#,
        )
        .unwrap();
        std::fs::write(root.path().join("read.css"), "p { line-height: 1.6; }").unwrap();
        extensions.install(root.path()).unwrap();
        let entry = &extensions.all()[0];
        let activate = |label| {
            click(label, |ui, palette, actions| {
                extension_list(ui, palette, extensions.all(), None, actions);
            })
        };
        assert!(matches!(
            activate(tr("extensions-load"))[..],
            [UiAction::ChooseExtensionFolder]
        ));
        assert!(
            matches!(activate(&entry.name)[..], [UiAction::SetExtensionEnabled { id, enabled: true }] if id == entry.id)
        );
        assert!(
            matches!(activate(tr("common-remove"))[..], [UiAction::RemoveExtension(id)] if id == entry.id)
        );
        assert!(!entry.enabled);
    }
}
