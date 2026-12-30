//! Settings › Privacy & Data, Passwords and Websites.

use super::*;
use crate::widgets::Controls as _;

fn browsing_data_settings(
    ui: &mut Ui,
    chrome: &mut ChromeContext,
    palette: &Palette,
    actions: &mut Vec<UiAction>,
) {
    use crate::browsing_data::Selection;
    let selection_id = ui
        .scope_id()
        .with(("browsing_data_selection", chrome.browser.active_tab));
    let confirm_id = selection_id.with("confirmation");
    let ctx = ui.ctx().clone();
    let mut selection = ctx
        .data(|data| data.get_temp::<Selection>(selection_id))
        .unwrap_or_default();
    let mut confirm = ctx
        .data(|data| data.get_temp::<bool>(confirm_id))
        .unwrap_or_default();
    settings_section(ui, palette, "browsing-data-title", |ui| {
        setting_row(
            ui,
            palette,
            tr("browsing-data-clear").trim_end_matches('…'),
            Some(tr("browsing-data-description")),
            |ui| {
                if ui.press(tr("browsing-data-confirm-button")).clicked() {
                    confirm = true;
                    chrome.browser.browsing_data_cleared = false;
                }
                egui::ComboBox::from_id_salt("site_data_type")
                    .selected_text(selection.label())
                    .show_glass(ui, |ui| {
                        for choice in Selection::ALL {
                            if ui
                                .selectable_value(&mut selection, choice, choice.label())
                                .changed()
                            {
                                chrome.browser.browsing_data_cleared = false;
                            }
                        }
                    });
            },
        );
        if chrome.browser.browsing_data_cleared {
            note(ui, palette, tr("browsing-data-cleared"));
        }
    });

    if confirm {
        let modal = confirm_modal(confirm_id, palette).show(&ctx, |ui| {
            ui.set_max_width(340.0);
            ui.heading(tr("browsing-data-clear").trim_end_matches('…'));
            ui.label(profile_scope(chrome.profiles));
            ui.label(selection.label());
            note(ui, palette, tr("browsing-data-confirm"));
            ui.add_space(10.0);
            ui.horizontal_wrapped(|ui| {
                if ui.press(tr("common-cancel")).clicked() {
                    ui.close();
                }
                if ui.press(tr("browsing-data-confirm-button")).clicked() {
                    actions.push(UiAction::ClearBrowsingData(selection));
                    ui.close();
                }
            });
        });
        confirm = !modal.should_close();
    }
    ctx.data_mut(|data| {
        data.insert_temp(selection_id, selection);
        data.insert_temp(confirm_id, confirm);
    });
}

pub(super) fn settings_privacy(
    ui: &mut Ui,
    chrome: &mut ChromeContext,
    palette: &Palette,
    actions: &mut Vec<UiAction>,
) {
    browsing_data_settings(ui, chrome, palette, actions);
    site_data_settings(ui, chrome, palette, actions);
    settings_history(ui, chrome, palette, actions);
}

pub(super) fn settings_websites(
    ui: &mut Ui,
    chrome: &mut ChromeContext,
    palette: &Palette,
    actions: &mut Vec<UiAction>,
) {
    protection::protection_settings(ui, chrome, palette, actions);
    site_permission_settings(ui, chrome, palette, actions);
    protection::extension_settings(ui, chrome, palette, actions);
    protocol_handler_settings(ui, chrome, palette, actions);
    settings_section(ui, palette, "settings-compatibility", |ui| {
        if switch(
            ui,
            &mut chrome.settings.user_agent_compat,
            tr("settings-present-as-plain-firefox"),
            Some(tr("settings-servo-s-own-user-agent-already-claims")),
            palette,
        ) {
            actions.push(UiAction::SettingsChanged);
        }
    });
    developer_tools_settings(ui, chrome, palette, actions);
}

/// Servo's DevTools server: a switch, read at launch, and where it stands.
fn developer_tools_settings(
    ui: &mut Ui,
    chrome: &mut ChromeContext,
    palette: &Palette,
    actions: &mut Vec<UiAction>,
) {
    settings_section(ui, palette, "settings-developer-tools", |ui| {
        if switch(
            ui,
            &mut chrome.settings.developer_tools,
            tr("settings-developer-tools-allow"),
            Some(tr("settings-developer-tools-detail")),
            palette,
        ) {
            actions.push(UiAction::SettingsChanged);
        }
        let devtools = chrome.devtools;
        let status = if chrome.settings.developer_tools != devtools.launched {
            None
        } else if let Some(port) = devtools.port {
            Some(crate::l10n::message(
                "settings-developer-tools-listening",
                [("address", format!("localhost:{port}").into())],
            ))
        } else if devtools.failed {
            Some(tr("settings-developer-tools-failed").to_owned())
        } else {
            None
        };
        if let Some(status) = status {
            note(ui, palette, status);
        }
        if chrome.settings.developer_tools != devtools.launched {
            let note = tr("settings-developer-tools-restart-note");
            setting_row(ui, palette, note, None, |ui| {
                if ui.press(tr("settings-developer-tools-restart")).clicked() {
                    actions.push(UiAction::Relaunch);
                }
            });
        }
    });
}

/// A DevTools client asking to inspect Heion's pages: let it in or not.
/// Drawn over whatever page is open, as the request can come at any time.
pub(crate) fn devtools_prompt(ctx: &egui::Context, palette: &Palette, actions: &mut Vec<UiAction>) {
    let modal = confirm_modal(Id::unique("heion_devtools_prompt"), palette).show(ctx, |ui| {
        ui.set_max_width(380.0);
        ui.heading(tr("devtools-prompt-title"));
        ui.add_space(4.0);
        note(ui, palette, tr("devtools-prompt-detail"));
        ui.add_space(12.0);
        ui.horizontal_wrapped(|ui| {
            if ui.press(tr("devtools-prompt-deny")).clicked() {
                actions.push(UiAction::AnswerDevtools(false));
            }
            if ui.press(tr("devtools-prompt-allow")).clicked() {
                actions.push(UiAction::AnswerDevtools(true));
            }
        });
    });
    // Escape or a click outside is a no.
    if modal.should_close() {
        actions.push(UiAction::AnswerDevtools(false));
    }
}

/// The sites keeping cookies or storage, each with a way to remove it.
fn site_data_settings(
    ui: &mut Ui,
    chrome: &mut ChromeContext,
    palette: &Palette,
    actions: &mut Vec<UiAction>,
) {
    settings_section(ui, palette, "site-data-title", |ui| {
        note(
            ui,
            palette,
            tr(crate::l10n::on_this_device(
                "site-data-description",
                "site-data-description-computer",
            )),
        );
        let Some(sites) = &chrome.browser.site_data else {
            // Read once when the page is first shown, and again after
            // anything is removed: asking the engine every frame would
            // block the window on it.
            actions.push(UiAction::LoadSiteData);
            return;
        };
        if sites.is_empty() {
            nothing_yet(ui, palette, tr("site-data-empty"));
        }
        let kept: Vec<Kept> = sites
            .iter()
            .map(|site| Kept {
                name: site.name.clone(),
                detail: site.label().to_owned(),
                remove: format!("{} · {}", tr("site-data-remove"), site.name),
            })
            .collect();
        if let Some(gone) = kept_list(ui, palette, chrome.browser.active_tab, &kept) {
            actions.push(UiAction::ClearSite(sites[gone].name.clone()));
        }
    });
}

/// What a list says while there is nothing in it.
fn nothing_yet(ui: &mut Ui, palette: &Palette, text: &str) {
    ui.add_space(4.0);
    ui.label(RichText::new(text).size(13.5).color(palette.text));
}

/// What each site may do, with the choices in view and a way to forget it.
fn site_permission_settings(
    ui: &mut Ui,
    chrome: &ChromeContext,
    palette: &Palette,
    actions: &mut Vec<UiAction>,
) {
    settings_section(ui, palette, "site-permissions-title", |ui| {
        note(ui, palette, tr("site-permissions-description"));
        let grants = chrome.site_permissions.all();
        if !grants.is_empty() {
            note(ui, palette, tr("site-permissions-reload"));
        }
        if grants.is_empty() {
            nothing_yet(ui, palette, tr("site-permissions-empty"));
        }
        let kept: Vec<Kept> = grants
            .iter()
            .map(|grant| {
                // The scheme is part of the origin, and an http and https
                // answer are kept apart, so it is shown only when it is not
                // the usual one.
                let name = grant
                    .origin
                    .strip_prefix("https://")
                    .unwrap_or(&grant.origin)
                    .to_owned();
                let kind = grant.kind.label();
                Kept {
                    // What the row shows, for the filter to go by.
                    detail: format!("{kind} · {}", grant.decision.choice()),
                    remove: crate::l10n::message(
                        "site-permissions-forget",
                        [("kind", kind.into()), ("site", name.clone().into())],
                    ),
                    name,
                }
            })
            .collect();
        let tab = chrome.browser.active_tab;
        kept_rows(ui, palette, tab, &kept, |ui, index| {
            let grant = &grants[index];
            let now = (grant.kind, grant.decision);
            let Some(change) = permission_row(ui, palette, &kept[index], now) else {
                return;
            };
            let origin = grant.origin.clone();
            actions.push(match change {
                PermissionChange::Choose(decision) => {
                    UiAction::SetPermission(origin, grant.kind, decision)
                },
                PermissionChange::Forget => UiAction::ForgetPermission(origin, grant.kind),
            });
        });
    });
}

/// Sites that open links of a scheme, and those turned down, each with a
/// way to forget it.
fn protocol_handler_settings(
    ui: &mut Ui,
    chrome: &ChromeContext,
    palette: &Palette,
    actions: &mut Vec<UiAction>,
) {
    settings_section(ui, palette, "protocol-handlers-title", |ui| {
        note(ui, palette, tr("protocol-handlers-description"));
        let handlers = chrome.protocol_handlers.all();
        if handlers.is_empty() {
            nothing_yet(ui, palette, tr("protocol-handlers-empty"));
        }
        let kept: Vec<Kept> = handlers
            .iter()
            .map(|handler| {
                let (site, scheme) = (handler.host(), &handler.scheme);
                Kept {
                    detail: format!("{scheme} · {}", handler.decision.label()),
                    remove: crate::l10n::message(
                        "protocol-handlers-forget",
                        [
                            ("site", site.clone().into()),
                            ("scheme", scheme.clone().into()),
                        ],
                    ),
                    name: site,
                }
            })
            .collect();
        if let Some(gone) = kept_list(ui, palette, chrome.browser.active_tab, &kept) {
            let handler = &handlers[gone];
            actions.push(UiAction::ForgetProtocolHandler(
                handler.scheme.clone(),
                handler.template.clone(),
            ));
        }
    });
}

/// The saved logins, a local filter and controls to add, import and export.
pub(super) fn settings_passwords(
    ui: &mut Ui,
    chrome: &mut ChromeContext,
    palette: &Palette,
    actions: &mut Vec<UiAction>,
) {
    let fill_keys = if cfg!(target_os = "macos") {
        "⇧⌘L"
    } else {
        "Ctrl+Shift+L"
    };
    settings_section(ui, palette, "settings-saved-logins", |ui| {
        let about = crate::l10n::message("settings-logins-note", [("keys", fill_keys.into())]);
        note(ui, palette, about);
        if chrome.vault.is_empty() {
            nothing_yet(ui, palette, tr("settings-nothing-saved-yet"));
        }
        let logins = chrome.vault.logins();
        let kept: Vec<Kept> = logins
            .iter()
            .map(|login| {
                let (site, username) = (login.site.clone(), login.username.clone());
                Kept {
                    remove: format!("{} · {site} · {username}", tr("settings-forget-this-login")),
                    name: site,
                    detail: username,
                }
            })
            .collect();
        if let Some(gone) = kept_list(ui, palette, chrome.browser.active_tab, &kept) {
            let login = &logins[gone];
            let (site, username) = (login.site.clone(), login.username.clone());
            actions.push(UiAction::RemovePassword(site, username));
        }
        ui.add_space(6.0);
        row_divider(ui, palette);
        ui.add_space(8.0);
        add_login(ui, chrome, palette, actions);
    });
}

fn add_login(
    ui: &mut Ui,
    chrome: &mut ChromeContext,
    palette: &Palette,
    actions: &mut Vec<UiAction>,
) {
    const GAP: f32 = 12.0;
    ui.label(weighted(
        tr("settings-add-a-login"),
        14.0,
        580.0,
        palette.text,
    ));
    ui.add_space(4.0);
    let room = ui.available_width();
    let across = room >= 480.0;
    let width = if across {
        (room - 2.0 * GAP) / 3.0
    } else {
        room
    };
    let draft = &mut chrome.browser.password_draft;
    let mut entered = false;
    let fields = [
        (tr("settings-site"), &mut draft.0, false),
        (tr("settings-username"), &mut draft.1, false),
        (tr("settings-password"), &mut draft.2, true),
    ];
    let along = if across {
        egui::Layout::left_to_right(egui::Align::Min)
    } else {
        egui::Layout::top_down(egui::Align::Min)
    };
    ui.with_layout(along, |ui| {
        ui.spacing_mut().item_spacing = vec2(GAP, 10.0);
        for (label, value, secret) in fields {
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 5.0;
                ui.set_width(width);
                let name = ui.label(RichText::new(label).size(12.5).color(palette.text_muted));
                let edit = TextEdit::singleline(value)
                    .password(secret)
                    .font(FontId::proportional(13.0))
                    .desired_width(width);
                let field = crate::overlay_glass::text_field(ui, edit).response;
                let field = field.response.labelled_by(name.id);
                entered |= field.lost_focus() && ui.input(|input| input.key_pressed(Key::Enter));
            });
        }
    });
    ui.add_space(10.0);
    ui.horizontal_wrapped(|ui| {
        let (site, username, password) = &chrome.browser.password_draft;
        let ready = !site.trim().is_empty() && !username.is_empty() && !password.is_empty();
        let save = ui.press_if(ready, egui::Button::new(tr("settings-save-login")));
        if save.clicked() || (entered && ready) {
            actions.push(UiAction::SavePassword);
        }
        ui.add_space(6.0);
        if ui.press(tr("settings-import")).clicked() {
            actions.push(UiAction::ImportPasswords);
        }
        if ui
            .press(tr("settings-export"))
            .on_hover_text(tr("settings-writes-every-password-to-a-plain-unencrypted"))
            .clicked()
        {
            actions.push(UiAction::ExportPasswords);
        }
    });
    if !chrome.browser.password_notice.is_empty() {
        note(ui, palette, chrome.browser.password_notice.clone());
    }
}
