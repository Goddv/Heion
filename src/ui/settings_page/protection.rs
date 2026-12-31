//! Settings and the address bar share the same site protection rules.
//! Defer writes to UiAction so painting a frame never changes the profile.

use super::*;
use crate::blocking::Blocker;
use crate::l10n::message;
use crate::ui::extension_menu::STORES;
use crate::widgets::action_button;

fn count_label(count: u64) -> String {
    message("blocking-count", [("count", count.into())])
}

/// Use the actual host, including `www.`, rather than the shortened
/// address label. A panel must never move its exception to another tab.
pub(in crate::ui) fn protection_button(
    ui: &mut Ui,
    chrome: &ChromeContext,
    actions: &mut Vec<UiAction>,
) {
    let Some(tab) = chrome.browser.active_tab() else {
        return;
    };
    let page = url::Url::parse(&tab.url).ok().filter(crate::blocking::web);
    let host = page.as_ref().and_then(url::Url::host_str);
    let private = chrome.browser.workspaces[chrome.browser.active_workspace].private;
    let state = host.map(|host| SiteState::new(chrome.blocking, host, private));
    let enabled = state.map_or_else(|| chrome.blocking.enabled(), SiteState::enabled);
    let id = ui.scope_id().with(("blocking", tab.id, host, private));
    let (_, rect) = ui.allocate_space(vec2(25., 25.));
    let button = ui.interact(rect, id, Sense::click());
    let palette = &chrome.palette;
    let (icon, status, ink) = if enabled {
        (Icon::ShieldCheck, tr("blocking-on"), palette.accent_ink())
    } else {
        (Icon::ShieldWarning, tr("blocking-off"), palette.text_muted)
    };
    let label = if host.is_some() {
        format!("{} · {status}", tr("blocking-title"))
    } else {
        tr("blocking-settings").to_owned()
    };
    let tint = Palette {
        text_muted: ink,
        ..*palette
    };
    icons::paint_icon_button(ui, &button, icon, 16., &tint);
    button.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, button.enabled(), &label));
    let button = crate::overlay_glass::tooltip(button, palette, label);
    let (Some(host), Some(state)) = (host, state) else {
        // Built-in pages and local files have no per-site blocking policy.
        if button.clicked() {
            actions.push(UiAction::OpenSetting("blocking-title"));
        }
        return;
    };
    let popup = egui::Popup::menu(&button)
        .gap(8.)
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside);
    crate::overlay_glass::popup(popup, ui.ctx(), |ui| {
        ui.set_width((ui.ctx().content_rect().width() - 48.).clamp(180., 290.));
        ui.horizontal(|ui| {
            let (badge, _) = ui.allocate_exact_size(vec2(18., 18.), Sense::hover());
            icons::draw_icon(ui.painter(), badge, icon, ink);
            ui.label(weighted(tr("blocking-title"), 14., 600., palette.text));
        });
        ui.add(egui::Label::new(RichText::new(host).size(12.).color(palette.text_muted)).wrap());
        site_row(ui, palette, state, button.clicked(), actions);
        if ui.input(|input| input.key_pressed(egui::Key::Escape)) {
            button.request_focus();
        }
    });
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

impl<'a> SiteState<'a> {
    fn new(blocker: &Blocker, host: &'a str, private: bool) -> Self {
        if private {
            Self::Private(blocker.enabled())
        } else if blocker.enabled() {
            Self::Site {
                host,
                excepted: blocker.excepted(host),
                blocked: blocker.blocked_for(host),
            }
        } else {
            Self::Off
        }
    }

    fn enabled(self) -> bool {
        matches!(
            self,
            Self::Private(true)
                | Self::Site {
                    excepted: false,
                    ..
                }
        )
    }
}

fn site_row(
    ui: &mut Ui,
    palette: &Palette,
    state: SiteState,
    opening: bool,
    actions: &mut Vec<UiAction>,
) {
    ui.add_space(6.);
    ui.separator();
    let mut enabled = state.enabled();
    let hint = match state {
        SiteState::Private(_) => tr("blocking-private").to_owned(),
        SiteState::Off => tr("blocking-global-off").to_owned(),
        SiteState::Site { blocked, .. } => count_label(blocked),
    };
    let editable = matches!(state, SiteState::Site { .. });
    ui.add_enabled_ui(editable, |ui| {
        let toggle = ui.next_auto_id();
        let changed = widgets::toggle_row(ui, &mut enabled, tr("blocking-for-site"), None, palette);
        // Transfer focus after drawing so the Enter that opened the panel
        // cannot change a site's policy.
        if opening && editable {
            ui.memory_mut(|memory| memory.request_focus(toggle));
        }
        if changed && let SiteState::Site { host, .. } = state {
            actions.push(UiAction::SetBlockingException {
                host: host.to_owned(),
                excepted: !enabled,
            });
        }
    });
    ui.add(egui::Label::new(RichText::new(hint).size(12.).color(palette.text_muted)).wrap());
    if editable {
        ui.add(
            egui::Label::new(
                RichText::new(tr("blocking-reload"))
                    .size(12.)
                    .color(palette.text_muted),
            )
            .wrap(),
        );
    }
    ui.add_space(4.);
    ui.horizontal_wrapped(|ui| {
        if editable
            && action_button(ui, palette, Icon::Reload, tr("chrome-reload"), false).clicked()
        {
            actions.push(UiAction::Reload);
            ui.close();
        }
        let settings = action_button(ui, palette, Icon::Gear, tr("blocking-settings"), false);
        if opening && !editable {
            settings.request_focus();
        }
        if settings.clicked() {
            actions.push(UiAction::OpenSetting("blocking-title"));
            ui.close();
        }
    });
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
            note(ui, palette, tr("extensions-private"));
            return;
        }
        extension_list(
            ui,
            palette,
            chrome.extensions.all(),
            chrome.browser.extension_installing,
            chrome.browser.extension_error.as_deref(),
            actions,
        );
    });
}

const EXAMPLES: [(&str, &str); 4] = [
    (
        "Simple Click Counter · V3",
        "https://chromewebstore.google.com/detail/obmlbfmagbgddcnmhnegnljdmhfnfgmc",
    ),
    (
        "Click Counter · V2",
        "https://addons.mozilla.org/firefox/addon/my-click-counter/",
    ),
    (
        "Promoted Post Hider for Reddit",
        "https://chromewebstore.google.com/detail/mfgbjjpnjmihgfgccpflhgigcffopkin",
    ),
    (
        "Hide X Sidebar",
        "https://addons.mozilla.org/firefox/addon/hide-x-sidebar/",
    ),
];

// Keep long translated actions on their own line in a narrow Settings card.
fn action_pair(ui: &mut Ui, draw: impl FnOnce(&mut Ui)) {
    if ui.available_width() < 380. {
        ui.vertical(draw);
    } else {
        ui.horizontal(draw);
    }
}

fn store_link(
    ui: &mut Ui,
    palette: &Palette,
    key: &'static str,
    url: &str,
    actions: &mut Vec<UiAction>,
) {
    if action_button(ui, palette, Icon::ExternalLink, tr(key), false).clicked() {
        actions.push(UiAction::OpenAddress(url.to_owned()));
    }
}

fn browse_stores(ui: &mut Ui, palette: &Palette, actions: &mut Vec<UiAction>) {
    note(ui, palette, tr("extensions-browse-hint"));
    action_pair(ui, |ui| {
        for (key, url) in STORES {
            store_link(ui, palette, key, url, actions);
        }
    });
    note(ui, palette, tr("extensions-trust"));
}

fn store_example(
    ui: &mut Ui,
    palette: &Palette,
    (name, url): (&str, &str),
    installed: bool,
    installing: bool,
    actions: &mut Vec<UiAction>,
) {
    // The title opens the listing for review. Only Install starts the download.
    let install = |ui: &mut Ui| {
        if installed {
            ui.label(weighted(
                tr("extensions-installed"),
                12.5,
                600.,
                palette.accent_ink(),
            ));
            return false;
        }
        let label = tr("extensions-install");
        let button = ui
            .add_enabled_ui(!installing, |ui| {
                action_button(ui, palette, Icon::Download, label, true)
            })
            .inner;
        button.widget_info(|| {
            egui::WidgetInfo::labeled(
                egui::Role::Button,
                button.enabled(),
                format!("{label} · {name}"),
            )
        });
        button.clicked()
    };
    ui.push_id(url, |ui| {
        action_pair(ui, |ui| {
            let listing = action_button(ui, palette, Icon::ExternalLink, name, false);
            if listing.on_hover_text(url).clicked() {
                actions.push(UiAction::OpenAddress(url.to_owned()));
            }
            let clicked = if ui.layout().is_horizontal() {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), install)
                    .inner
            } else {
                install(ui)
            };
            if clicked {
                actions.push(UiAction::InstallStoreExtension(url.to_owned()));
            }
        });
    });
}

fn extension_import(
    ui: &mut Ui,
    palette: &Palette,
    installing: bool,
    failed: bool,
    actions: &mut Vec<UiAction>,
) {
    let label = tr("extensions-store-url");
    // Keep the draft in this Settings tab only. Visiting a store or pasting
    // an address never starts a download.
    let id = ui.scope_id().with("store-url");
    let submitted = id.with("submitted");
    if !installing && ui.data_mut(|d| d.remove_temp::<bool>(submitted)).is_some() && !failed {
        ui.data_mut(|data| data.remove::<String>(id));
    }
    let mut address = ui
        .data(|data| data.get_temp::<String>(id))
        .unwrap_or_default();
    ui.add_enabled_ui(!installing, |ui| {
        let field = crate::overlay_glass::text_field(
            ui,
            TextEdit::singleline(&mut address)
                .id(id)
                .hint_text("https://…")
                .font(FontId::proportional(13.))
                .desired_width((ui.available_width() - 24.).max(1.)),
        )
        .response;
        field.widget_info(|| {
            egui::WidgetInfo::labeled(egui::Role::TextInput, field.enabled(), label)
        });
        let entered = field.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter));
        let listing = crate::extensions::stores::canonical(&address).ok();
        if listing.is_none() && !address.trim().is_empty() {
            note(ui, palette, tr("extensions-invalid-link"));
        }
        action_pair(ui, |ui| {
            let ready = ui.is_enabled() && listing.is_some();
            let key = if installing {
                "extensions-installing"
            } else {
                "extensions-install"
            };
            let clicked = ui
                .add_enabled_ui(ready, |ui| {
                    action_button(ui, palette, Icon::Download, tr(key), true).clicked()
                })
                .inner;
            if ui.is_enabled()
                && (clicked || entered)
                && let Some(url) = listing
            {
                actions.push(UiAction::InstallStoreExtension(url));
                ui.data_mut(|data| data.insert_temp(submitted, true));
            }
            if field.changed() {
                ui.data_mut(|data| data.insert_temp(id, address));
            }
        });
    });
}

fn extension_list(
    ui: &mut Ui,
    palette: &Palette,
    entries: &[crate::extensions::Entry],
    installing: bool,
    error: Option<&str>,
    actions: &mut Vec<UiAction>,
) {
    browse_stores(ui, palette, actions);
    ui.add_space(4.);
    ui.label(weighted(tr("extensions-examples"), 13., 600., palette.text));
    for example in EXAMPLES {
        let installed = entries
            .iter()
            .any(|e| e.listing.as_deref() == Some(example.1));
        store_example(ui, palette, example, installed, installing, actions);
    }
    ui.add_space(6.);
    let id = ui.scope_id().with("show-store-url");
    let mut expanded = ui
        .data(|data| data.get_temp::<bool>(id))
        .unwrap_or_default();
    action_pair(ui, |ui| {
        let arrow = if expanded {
            Icon::CaretDown
        } else {
            Icon::CaretRight
        };
        if action_button(ui, palette, arrow, tr("extensions-store-url"), false).clicked() {
            expanded = !expanded;
            ui.data_mut(|data| data.insert_temp(id, expanded));
        }
        if action_button(ui, palette, Icon::FolderOpen, tr("extensions-load"), false).clicked() {
            actions.push(UiAction::ChooseExtensionFolder);
        }
    });
    if expanded {
        extension_import(ui, palette, installing, error.is_some(), actions);
    }
    if let Some(error) = error {
        let ink = theme::contrasting_ink(palette.surface, palette.danger, 4.5);
        let detail = message("extensions-error", [("reason", error.into())]);
        ui.add(egui::Label::new(RichText::new(detail).color(ink)).wrap());
    }
    for entry in entries {
        ui.push_id(entry.id, |ui| {
            ui.separator();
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
            let info = if enabled {
                info
            } else {
                format!("{} · {info}", tr("extensions-disabled"))
            };
            if switch(ui, &mut enabled, &entry.name, Some(&info), palette) {
                actions.push(UiAction::SetExtensionEnabled {
                    id: entry.id,
                    enabled,
                });
            }
            for key in entry.capabilities() {
                note(ui, palette, tr(key));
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
            action_pair(ui, |ui| {
                if let Some(url) = entry.listing.as_deref()
                    && let Some((key, _)) = STORES.iter().find(|(_, root)| url.starts_with(root))
                {
                    store_link(ui, palette, key, url, actions);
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
                site_row(ui, palette, state, false, actions);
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
    fn shield_opens_settings_even_when_the_site_switch_is_unavailable() {
        for state in [
            SiteState::Private(true),
            SiteState::Private(false),
            SiteState::Off,
        ] {
            let actions = click(tr("blocking-settings"), |ui, palette, actions| {
                site_row(ui, palette, state, false, actions);
            });
            assert!(matches!(
                actions.as_slice(),
                [UiAction::OpenSetting("blocking-title")]
            ));
        }
    }

    #[test]
    fn shield_reload_leaves_the_host_policy_alone() {
        let site = SiteState::Site {
            host: "www.example.org",
            excepted: true,
            blocked: 2,
        };
        assert!(!site.enabled());
        let actions = click(tr("chrome-reload"), |ui, palette, actions| {
            site_row(ui, palette, site, false, actions);
        });
        assert!(matches!(actions.as_slice(), [UiAction::Reload]));
    }

    #[test]
    fn store_buttons_open_a_tab_without_installing() {
        for (key, url) in STORES {
            let actions = click(tr(key), |ui, palette, actions| {
                browse_stores(ui, palette, actions);
            });
            assert!(
                matches!(actions.as_slice(), [UiAction::OpenAddress(address)] if address == url)
            );
        }
    }

    #[test]
    fn direct_install_is_separate_from_opening_the_listing() {
        for example @ (name, url) in EXAMPLES {
            assert_eq!(crate::extensions::stores::canonical(url).unwrap(), url);
            let activate = |label, installed, busy| {
                click(label, |ui, palette, actions| {
                    store_example(ui, palette, example, installed, busy, actions);
                })
            };
            assert!(matches!(activate(name, false, false).as_slice(),
                [UiAction::OpenAddress(address)] if address == url));
            let install = tr("extensions-install");
            assert!(matches!(activate(install, false, false).as_slice(),
                [UiAction::InstallStoreExtension(address)] if address == url));
            assert!(activate(install, false, true).is_empty());
            assert!(activate(tr("extensions-installed"), true, false).is_empty());
        }
    }

    #[test]
    fn installation_requires_a_link_and_an_idle_downloader() {
        let activate = |link: &str, installing| {
            let key = if installing {
                "extensions-installing"
            } else {
                "extensions-install"
            };
            click(tr(key), |ui, palette, actions| {
                let id = ui.scope_id().with("store-url");
                ui.data_mut(|data| data.insert_temp(id, link.to_owned()));
                extension_import(ui, palette, installing, false, actions);
            })
        };
        let link = "https://addons.mozilla.org/firefox/addon/reader/";
        assert!(activate("   ", false).is_empty());
        assert!(activate("https://example.org/", false).is_empty());
        let chrome = "https://chromewebstore.google.com/detail/abcdefghijklmnopabcdefghijklmnop";
        assert!(
            matches!(activate(&format!("{chrome}?test=1"), false).as_slice(),
            [UiAction::InstallStoreExtension(address)] if address == chrome)
        );
        assert!(activate(link, true).is_empty());
        assert!(matches!(activate(link, false).as_slice(),
            [UiAction::InstallStoreExtension(address)] if address == link));
    }

    #[test]
    fn paste_waits_for_enter_and_submits_once() {
        let ctx = egui::Context::default();
        crate::redraw::install_fonts(&ctx);
        let palette = theme::resolve(
            theme::ThemeMode::Dark,
            false,
            theme::AccentColor::Sky,
            &theme::Appearance::default(),
        );
        let link = "https://addons.mozilla.org/firefox/addon/reader/";
        let frame = |focus: bool, events| {
            let mut actions = Vec::new();
            let input = RawInput {
                events,
                ..Default::default()
            };
            ctx.run_ui(input, |ui| {
                ui.set_width(550.);
                if focus {
                    let id = ui.scope_id().with("store-url");
                    ui.memory_mut(|memory| memory.request_focus(id));
                }
                extension_import(ui, &palette, false, false, &mut actions);
            })
            .textures_delta
            .clear();
            actions
        };
        assert!(frame(true, vec![]).is_empty());
        assert!(frame(false, vec![Event::Paste(format!(" {link} "))]).is_empty());
        let enter = Event::Key {
            key: egui::Key::Enter,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::NONE,
        };
        assert!(matches!(frame(false, vec![enter]).as_slice(),
            [UiAction::InstallStoreExtension(address)] if address == link));
        assert!(frame(false, vec![]).is_empty());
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
                extension_list(ui, palette, extensions.all(), false, None, actions);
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
