//! Settings › Privacy & Passwords: browsing data, site data and saved logins.

use super::*;
use crate::widgets::Controls as _;

pub(super) fn browsing_data_settings(
    ui: &mut Ui,
    chrome: &mut ChromeContext,
    palette: &Palette,
    actions: &mut Vec<UiAction>,
) {
    use crate::browsing_data::Selection;
    let selection_id = Id::unique("browsing_data_selection");
    let confirm_id = Id::unique("browsing_data_confirmation");
    let ctx = ui.ctx().clone();
    let mut selection = ctx
        .data(|data| data.get_temp::<Selection>(selection_id))
        .unwrap_or_default();
    let mut confirm = ctx
        .data(|data| data.get_temp::<bool>(confirm_id))
        .unwrap_or_default();
    settings_section(ui, palette, tr("browsing-data-title"), |ui| {
        note(ui, palette, tr("browsing-data-description"));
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
        if ui.press(tr("browsing-data-clear")).clicked() {
            confirm = true;
            chrome.browser.browsing_data_cleared = false;
        }
        if chrome.browser.browsing_data_cleared {
            note(ui, palette, tr("browsing-data-cleared"));
        }
    });

    if confirm {
        let modal = confirm_modal(confirm_id, palette).show(&ctx, |ui| {
            ui.set_max_width(340.0);
            ui.heading(tr("browsing-data-clear"));
            ui.label(selection.label());
            note(ui, palette, tr("browsing-data-confirm"));
            ui.add_space(10.0);
            ui.horizontal(|ui| {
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
    site_permission_settings(ui, chrome, palette, actions);
    protocol_handler_settings(ui, chrome, palette, actions);
    settings_passwords(ui, chrome, actions);
    settings_section(ui, palette, tr("settings-compatibility"), |ui| {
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
    #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
    if crate::macos_sheet::summary_available() {
        settings_section(ui, palette, tr("settings-quiet-mode"), |ui| {
            if switch(
                ui,
                &mut chrome.settings.quiet_summary,
                tr("settings-quiet-summary"),
                Some(tr("settings-quiet-summary-detail")),
                palette,
            ) {
                actions.push(UiAction::SettingsChanged);
            }
        });
    }
    developer_tools_settings(ui, chrome, palette, actions);
}

/// Servo's DevTools server: a switch, read at launch, and where it stands.
fn developer_tools_settings(
    ui: &mut Ui,
    chrome: &mut ChromeContext,
    palette: &Palette,
    actions: &mut Vec<UiAction>,
) {
    settings_section(ui, palette, tr("settings-developer-tools"), |ui| {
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
            note(ui, palette, tr("settings-developer-tools-restart-note"));
            ui.add_space(6.0);
            if ui.press(tr("settings-developer-tools-restart")).clicked() {
                actions.push(UiAction::Relaunch);
            }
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
        ui.horizontal(|ui| {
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
pub(super) fn site_data_settings(
    ui: &mut Ui,
    chrome: &mut ChromeContext,
    palette: &Palette,
    actions: &mut Vec<UiAction>,
) {
    settings_section(ui, palette, tr("site-data-title"), |ui| {
        note(
            ui,
            palette,
            tr(crate::l10n::on_this_device(
                "site-data-description",
                "site-data-description-computer",
            )),
        );
        ui.add_space(8.0);
        let Some(sites) = &chrome.browser.site_data else {
            // Read once when the page is first shown, and again after
            // anything is removed: asking the engine every frame would
            // block the window on it.
            actions.push(UiAction::LoadSiteData);
            return;
        };
        if sites.is_empty() {
            note(ui, palette, tr("site-data-empty"));
        }
        for site in sites {
            let (row, response) =
                ui.allocate_exact_size(vec2(ui.available_width(), 30.0), Sense::hover());
            if response.hovered() {
                ui.painter()
                    .rect_filled(row, palette.corner(Tier::Control), palette.surface_hover);
            }
            ui.painter().text(
                pos2(row.min.x + 6.0, row.center().y),
                Align2::LEFT_CENTER,
                &site.name,
                FontId::proportional(13.0),
                palette.text,
            );
            ui.painter().text(
                pos2(row.min.x + 6.0 + 220.0, row.center().y),
                Align2::LEFT_CENTER,
                site.label(),
                FontId::proportional(12.5),
                palette.text_muted,
            );
            let remove =
                Rect::from_center_size(pos2(row.max.x - 14.0, row.center().y), vec2(18.0, 18.0));
            icons::draw_icon(
                ui.painter(),
                remove.shrink(4.0),
                Icon::Trash,
                palette.text_muted,
            );
            if ui
                .interact(
                    remove,
                    Id::unique("heion_site_data_remove").with(&site.name),
                    Sense::click(),
                )
                .on_hover_text(tr("site-data-remove"))
                .on_hover_cursor(CursorIcon::PointingHand)
                .clicked()
            {
                actions.push(UiAction::ClearSite(site.name.clone()));
            }
        }
    });
}

/// What each site was allowed or blocked from, each with a way to forget it.
fn site_permission_settings(
    ui: &mut Ui,
    chrome: &ChromeContext,
    palette: &Palette,
    actions: &mut Vec<UiAction>,
) {
    settings_section(ui, palette, tr("site-permissions-title"), |ui| {
        note(ui, palette, tr("site-permissions-description"));
        ui.add_space(8.0);
        let grants = chrome.site_permissions.all();
        if grants.is_empty() {
            note(ui, palette, tr("site-permissions-empty"));
        }
        for grant in grants {
            let (row, response) =
                ui.allocate_exact_size(vec2(ui.available_width(), 30.0), Sense::hover());
            if response.hovered() {
                ui.painter()
                    .rect_filled(row, palette.corner(Tier::Control), palette.surface_hover);
            }
            // The scheme is part of the origin, and an http and https
            // answer are kept apart, so it is shown only when it is not
            // the usual one.
            let name = grant
                .origin
                .strip_prefix("https://")
                .unwrap_or(&grant.origin);
            let galley = ui.painter().layout_no_wrap(
                name.to_owned(),
                FontId::proportional(13.0),
                palette.text,
            );
            let name_width = (row.width() - 220.0 - 40.0).max(80.0);
            ui.painter()
                .with_clip_rect(Rect::from_min_size(
                    row.min,
                    vec2(6.0 + name_width, row.height()),
                ))
                .galley(
                    pos2(row.min.x + 6.0, row.center().y - galley.size().y / 2.0),
                    galley,
                    palette.text,
                );
            ui.painter().text(
                pos2(row.max.x - 220.0, row.center().y),
                Align2::LEFT_CENTER,
                grant.kind.label(),
                FontId::proportional(12.5),
                palette.text_muted,
            );
            ui.painter().text(
                pos2(row.max.x - 110.0, row.center().y),
                Align2::LEFT_CENTER,
                grant.decision.label(),
                FontId::proportional(12.5),
                match grant.decision {
                    crate::site_permissions::Decision::Allow => palette.text,
                    crate::site_permissions::Decision::Block => palette.text_muted,
                },
            );
            let forget =
                Rect::from_center_size(pos2(row.max.x - 14.0, row.center().y), vec2(18.0, 18.0));
            icons::draw_icon(
                ui.painter(),
                forget.shrink(4.0),
                Icon::Trash,
                palette.text_muted,
            );
            let hint = crate::l10n::message(
                "site-permissions-forget",
                [
                    ("kind", grant.kind.label().into()),
                    ("site", name.to_owned().into()),
                ],
            );
            let response = ui.interact(
                forget,
                Id::unique("heion_site_permission_forget").with((&grant.origin, grant.kind)),
                Sense::click(),
            );
            response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &hint));
            if response
                .on_hover_text(hint)
                .on_hover_cursor(CursorIcon::PointingHand)
                .clicked()
            {
                actions.push(UiAction::ForgetPermission(grant.origin.clone(), grant.kind));
            }
        }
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
    settings_section(ui, palette, tr("protocol-handlers-title"), |ui| {
        note(ui, palette, tr("protocol-handlers-description"));
        ui.add_space(8.0);
        let handlers = chrome.protocol_handlers.all();
        if handlers.is_empty() {
            note(ui, palette, tr("protocol-handlers-empty"));
        }
        for handler in handlers {
            let (row, response) =
                ui.allocate_exact_size(vec2(ui.available_width(), 30.0), Sense::hover());
            if response.hovered() {
                ui.painter()
                    .rect_filled(row, palette.corner(Tier::Control), palette.surface_hover);
            }
            let site = handler.host();
            let galley =
                ui.painter()
                    .layout_no_wrap(site.clone(), FontId::proportional(13.0), palette.text);
            let name_width = (row.width() - 220.0 - 40.0).max(80.0);
            ui.painter()
                .with_clip_rect(Rect::from_min_size(
                    row.min,
                    vec2(6.0 + name_width, row.height()),
                ))
                .galley(
                    pos2(row.min.x + 6.0, row.center().y - galley.size().y / 2.0),
                    galley,
                    palette.text,
                );
            ui.painter().text(
                pos2(row.max.x - 220.0, row.center().y),
                Align2::LEFT_CENTER,
                format!("{}:", handler.scheme),
                FontId::proportional(12.5),
                palette.text_muted,
            );
            ui.painter().text(
                pos2(row.max.x - 110.0, row.center().y),
                Align2::LEFT_CENTER,
                handler.decision.label(),
                FontId::proportional(12.5),
                match handler.decision {
                    crate::site_permissions::Decision::Allow => palette.text,
                    crate::site_permissions::Decision::Block => palette.text_muted,
                },
            );
            let forget =
                Rect::from_center_size(pos2(row.max.x - 14.0, row.center().y), vec2(18.0, 18.0));
            icons::draw_icon(
                ui.painter(),
                forget.shrink(4.0),
                Icon::Trash,
                palette.text_muted,
            );
            let hint = crate::l10n::message(
                "protocol-handlers-forget",
                [
                    ("site", site.into()),
                    ("scheme", handler.scheme.clone().into()),
                ],
            );
            let response = ui.interact(
                forget,
                Id::unique("heion_protocol_handler_forget")
                    .with((&handler.scheme, &handler.template)),
                Sense::click(),
            );
            response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &hint));
            if response
                .on_hover_text(hint)
                .on_hover_cursor(CursorIcon::PointingHand)
                .clicked()
            {
                actions.push(UiAction::ForgetProtocolHandler(
                    handler.scheme.clone(),
                    handler.template.clone(),
                ));
            }
        }
    });
}

/// Saved logins.
///
/// Deliberately plain about what this can and cannot do: Servo gives the
/// embedder no way to see a submitted form or write into a page, so there is no
/// autofill to offer and pretending otherwise would be worse than saying so.
pub(crate) fn settings_passwords(
    ui: &mut Ui,
    chrome: &mut ChromeContext,
    actions: &mut Vec<UiAction>,
) {
    let palette = chrome.palette;
    let fill_keys = if cfg!(target_os = "macos") {
        "⇧⌘L"
    } else {
        "Ctrl+Shift+L"
    };

    settings_section(ui, &palette, tr("settings-saved-logins"), |ui| {
        ui.label(
            RichText::new(crate::l10n::message(
                "settings-passwords-are-kept-in-your-system-keychain",
                [("keys", fill_keys.into())],
            ))
            .size(12.0)
            .color(palette.text_muted),
        );
        ui.add_space(10.0);
        // What the engine cannot do, said where the feature is rather than in
        // the README where nobody using the browser will read it. Somebody who
        // signs in, is never offered a save, and is not told why concludes the
        // password manager is broken; somebody who was told concludes the
        // engine is young. Same fact, opposite conclusion.
        crate::ui::limitation(
            ui,
            &palette,
            Icon::Info,
            tr("settings-the-engine-gives-heion-no-hook-for"),
        );
        ui.add_space(12.0);

        if chrome.vault.is_empty() {
            ui.label(
                RichText::new(tr("settings-nothing-saved-yet"))
                    .size(13.0)
                    .color(palette.text_muted),
            );
        }
        let logins: Vec<(String, String)> = chrome
            .vault
            .logins()
            .iter()
            .map(|login| (login.site.clone(), login.username.clone()))
            .collect();
        for (site, username) in logins {
            let (row, response) =
                ui.allocate_exact_size(vec2(ui.available_width(), 30.0), Sense::hover());
            if response.hovered() {
                ui.painter()
                    .rect_filled(row, palette.corner(Tier::Control), palette.surface_hover);
            }
            ui.painter().text(
                pos2(row.min.x + 6.0, row.center().y),
                Align2::LEFT_CENTER,
                &site,
                FontId::proportional(13.0),
                palette.text,
            );
            ui.painter().text(
                pos2(row.min.x + 6.0 + 170.0, row.center().y),
                Align2::LEFT_CENTER,
                &username,
                FontId::proportional(12.5),
                palette.text_muted,
            );
            let remove =
                Rect::from_center_size(pos2(row.max.x - 14.0, row.center().y), vec2(18.0, 18.0));
            icons::draw_icon(
                ui.painter(),
                remove.shrink(4.0),
                Icon::Trash,
                palette.text_muted,
            );
            if ui
                .interact(
                    remove,
                    Id::unique("heion_pw_remove").with((&site, &username)),
                    Sense::click(),
                )
                .on_hover_text(tr("settings-forget-this-login"))
                .on_hover_cursor(CursorIcon::PointingHand)
                .clicked()
            {
                actions.push(UiAction::RemovePassword(site.clone(), username.clone()));
            }
        }
    });

    settings_section(ui, &palette, tr("settings-add-a-login"), |ui| {
        let field = |ui: &mut Ui, label: &str, value: &mut String, secret: bool| {
            ui.horizontal(|ui| {
                // A fixed label column, so the three fields line up.
                let (rect, _) = ui.allocate_exact_size(vec2(90.0, 26.0), Sense::hover());
                ui.painter().text(
                    rect.left_center(),
                    egui::Align2::LEFT_CENTER,
                    label,
                    FontId::proportional(12.5),
                    palette.text_muted,
                );
                crate::overlay_glass::text_field(
                    ui,
                    TextEdit::singleline(value)
                        .password(secret)
                        .font(FontId::proportional(13.0))
                        .desired_width(ui.available_width().min(260.0)),
                );
            });
        };
        let draft = &mut chrome.browser.password_draft;
        field(ui, tr("settings-site"), &mut draft.0, false);
        field(ui, tr("settings-username"), &mut draft.1, false);
        field(ui, tr("settings-password"), &mut draft.2, true);
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            if ui.press(tr("settings-save-login")).clicked() {
                actions.push(UiAction::SavePassword);
            }
            ui.add_space(6.0);
            if ui.press(tr("settings-import")).clicked() {
                actions.push(UiAction::ImportPasswords);
            }
            if ui
                .button(tr("settings-export"))
                .on_hover_text(tr("settings-writes-every-password-to-a-plain-unencrypted"))
                .clicked()
            {
                actions.push(UiAction::ExportPasswords);
            }
        });
        if !chrome.browser.password_notice.is_empty() {
            ui.add_space(8.0);
            ui.label(
                RichText::new(chrome.browser.password_notice.clone())
                    .size(12.0)
                    .color(palette.text_muted),
            );
        }
    });
}
