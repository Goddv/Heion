//! Settings › General: profiles, sync, language, startup and resetting Heion.

use super::*;
use crate::engines;
use crate::widgets::Controls as _;

pub(crate) fn settings_general(
    ui: &mut Ui,
    chrome: &mut ChromeContext,
    palette: &Palette,
    actions: &mut Vec<UiAction>,
) {
    sync_placeholder(ui, palette);
    profile_settings(
        ui,
        palette,
        chrome.profiles,
        chrome.wallpaper.can_generate(),
        actions,
    );

    settings_section(ui, palette, tr("settings-language"), |ui| {
        setting_row(
            ui,
            palette,
            tr("ui-language"),
            Some(tr("language-fallback")),
            |ui| language_picker(ui, chrome.settings, true, actions),
        );
    });

    settings_section(ui, palette, tr("settings-startup"), |ui| {
        ui.label(
            RichText::new(tr("settings-homepage"))
                .size(12.0)
                .color(palette.text_muted),
        );
        let response = crate::overlay_glass::text_field(
            ui,
            TextEdit::singleline(&mut chrome.settings.homepage)
                .font(FontId::proportional(13.0))
                .desired_width(f32::INFINITY),
        )
        .response;
        if response.lost_focus() {
            actions.push(UiAction::SettingsChanged);
        }
    });

    settings_section(ui, palette, tr("common-search"), |ui| {
        setting_row(ui, palette, tr("settings-search-engine"), None, |ui| {
            egui::ComboBox::from_id_salt("search_engine")
                .selected_text(engines::named(ui.ctx(), chrome.settings.search_engine))
                .width(170.0)
                .show_glass(ui, |ui| {
                    for engine in SearchEngine::ALL {
                        if ui
                            .selectable_value(
                                &mut chrome.settings.search_engine,
                                engine,
                                engines::named(ui.ctx(), engine),
                            )
                            .changed()
                        {
                            actions.push(UiAction::SettingsChanged);
                        }
                    }
                });
        });
    });

    trackpad_settings(ui, chrome, palette, actions);
    reset_settings(ui, palette, actions);
}

/// The profiles on this Mac: open, rename, remove and add them.
///
/// The list is the app's: each change goes back to it as an action, which
/// writes it to disk. Opening one reopens Heion on it, because the engine
/// cannot change folders while it runs.
pub(super) fn profile_settings(
    ui: &mut Ui,
    palette: &Palette,
    shown: &crate::profiles::Shown,
    can_generate: bool,
    actions: &mut Vec<UiAction>,
) {
    use crate::profiles;

    #[derive(Clone, Default)]
    struct Editing {
        /// The profile being renamed, and its name so far.
        rename: Option<(String, String)>,
        /// The name typed for a new profile.
        new_name: String,
        /// The profile waiting on a yes before it is removed.
        remove: Option<String>,
        /// Put the cursor in the name field on the next frame.
        focus: bool,
    }

    let id = Id::unique("heion_profiles");
    let ctx = ui.ctx().clone();
    let mut registry = shown.registry.clone();
    let mut editing = ctx
        .data(|data| data.get_temp::<Editing>(id.with("editing")))
        .unwrap_or_default();
    let in_use = shown.active.as_str();
    let mut changed = false;

    settings_section(ui, palette, tr("profiles-title"), |ui| {
        // The profile in use leads, larger, as who you are here; the others
        // follow as rows to open.
        let mut listed = registry.profiles.clone();
        listed.sort_by_key(|profile| profile.id != in_use);
        for profile in listed {
            let current = profile.id == in_use;
            row_divider(ui, palette);
            ui.add_space(if current { 2.0 } else { 0.0 });
            ui.horizontal(|ui| {
                profile_badge(
                    ui,
                    palette,
                    shown,
                    &profile,
                    if current { 44.0 } else { 28.0 },
                    can_generate,
                    actions,
                );
                ui.add_space(6.0);
                let renaming = editing
                    .rename
                    .as_ref()
                    .is_some_and(|(which, _)| *which == profile.id);
                if renaming {
                    let (_, name) = editing.rename.as_mut().expect("renaming");
                    let field = crate::overlay_glass::text_field(
                        ui,
                        TextEdit::singleline(name)
                            .char_limit(profiles::MAX_NAME)
                            .font(FontId::proportional(13.0))
                            .desired_width((ui.available_width() - 120.0).clamp(80.0, 260.0)),
                    )
                    .response;
                    if std::mem::take(&mut editing.focus) {
                        field.request_focus();
                    }
                    let enter = ui.input(|input| input.key_pressed(egui::Key::Enter));
                    let escape = ui.input(|input| input.key_pressed(egui::Key::Escape));
                    if ui.press(tr("common-done")).clicked() || (field.lost_focus() && enter) {
                        let name = name.clone();
                        changed |= registry.rename(&profile.id, &name);
                        editing.rename = None;
                    } else if escape {
                        editing.rename = None;
                    }
                    return;
                }
                if current {
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 2.0;
                        ui.add_space(3.0);
                        ui.label(
                            RichText::new(profile.label())
                                .size(16.0)
                                .strong()
                                .color(palette.text),
                        );
                        ui.label(
                            RichText::new(tr("profiles-in-use"))
                                .size(12.0)
                                .color(palette.text_muted),
                        );
                    });
                } else {
                    ui.label(
                        RichText::new(profile.label())
                            .size(13.5)
                            .color(palette.text),
                    );
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if !current {
                        if registry.profiles.len() > 1
                            && ui
                                .button(RichText::new(tr("profiles-remove")).color(palette.danger))
                                .clicked()
                        {
                            editing.remove = Some(profile.id.clone());
                        }
                        if ui.press(tr("profiles-open")).clicked() {
                            actions.push(UiAction::SwitchProfile(profile.id.clone()));
                        }
                    }
                    if ui
                        .button(tr("profiles-rename"))
                        .on_hover_text(tr("profiles-rename"))
                        .clicked()
                    {
                        editing.rename = Some((profile.id.clone(), profile.label()));
                        editing.focus = true;
                    }
                });
            });
            ui.add_space(if current { 4.0 } else { 0.0 });
        }

        row_divider(ui, palette);
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            let field = crate::overlay_glass::text_field(
                ui,
                TextEdit::singleline(&mut editing.new_name)
                    .char_limit(profiles::MAX_NAME)
                    .hint_text(tr("profiles-new-name"))
                    .font(FontId::proportional(13.0))
                    .desired_width((ui.available_width() - 120.0).clamp(120.0, 280.0)),
            )
            .response;
            let enter = field.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter));
            let ready = !editing.new_name.trim().is_empty();
            if (ui
                .press_if(ready, egui::Button::new(tr("profiles-add")))
                .clicked()
                || enter)
                && ready
            {
                registry.add(&editing.new_name);
                editing.new_name.clear();
                changed = true;
            }
        });
        note(ui, palette, tr("profiles-note"));
    });

    if let Some(which) = editing.remove.clone() {
        let name = registry
            .get(&which)
            .map(profiles::Profile::label)
            .unwrap_or_default();
        let modal = confirm_modal(id.with("remove"), palette).show(&ctx, |ui| {
            ui.set_max_width(360.0);
            ui.heading(crate::l10n::message(
                "profiles-remove-title",
                [("name", name.clone().into())],
            ));
            ui.add_space(4.0);
            note(
                ui,
                palette,
                tr(crate::l10n::on_this_device(
                    "profiles-remove-confirm",
                    "profiles-remove-confirm-computer",
                )),
            );
            ui.add_space(12.0);
            ui.horizontal(|ui| {
                if ui.press(tr("common-cancel")).clicked() {
                    ui.close();
                }
                if ui
                    .button(RichText::new(tr("profiles-remove")).color(palette.danger))
                    .clicked()
                {
                    if registry.remove(&which, in_use) {
                        actions.push(UiAction::EraseProfile(which.clone()));
                        changed = true;
                    }
                    ui.close();
                }
            });
        });
        if modal.should_close() {
            editing.remove = None;
        }
    }

    if changed {
        actions.push(UiAction::SaveProfiles(registry));
    }
    ctx.data_mut(|data| data.insert_temp(id.with("editing"), editing));
}

/// A profile's photo or initial. Clicking it offers a photo from a file, one
/// made with Image Playground where this Mac has it, or going back to the
/// initial.
pub(super) fn profile_badge(
    ui: &mut Ui,
    palette: &Palette,
    shown: &crate::profiles::Shown,
    profile: &crate::profiles::Profile,
    size: f32,
    can_generate: bool,
    actions: &mut Vec<UiAction>,
) {
    let (rect, response) = ui.allocate_exact_size(vec2(size, size), Sense::click());
    super::paint_profile_avatar(ui, rect, shown, &profile.id, &profile.label());
    let hover = ui.ctx().animate_bool_with_time(
        response.id,
        response.hovered() || response.has_focus(),
        palette.material.animation.min(0.12),
    );
    if response.has_focus() {
        ui.painter().circle_stroke(
            rect.center(),
            size * 0.5 + 2.5,
            Stroke::new(1.5, palette.accent_ink()),
        );
    }
    if hover > 0.0 {
        // A camera over the picture says it can be changed.
        ui.painter().circle_filled(
            rect.center(),
            size * 0.5,
            egui::Color32::from_black_alpha((110.0 * hover) as u8),
        );
        icons::draw_icon(
            ui.painter(),
            Rect::from_center_size(rect.center(), vec2(size * 0.42, size * 0.42)),
            Icon::Camera,
            egui::Color32::WHITE.gamma_multiply(hover),
        );
    }
    let label = tr("profiles-photo");
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label));
    let response = response.on_hover_cursor(CursorIcon::PointingHand);
    let popup = egui::Popup::menu(&response)
        .gap(6.0)
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside);
    crate::overlay_glass::popup(popup, ui.ctx(), |ui| {
        ui.set_width(230.0);
        if super::menu_row(ui, palette, Icon::Image, tr("profiles-photo-choose")).clicked() {
            actions.push(UiAction::ChooseProfilePhoto(profile.id.clone()));
            ui.close();
        }
        if can_generate
            && super::menu_row(ui, palette, Icon::Sparkle, tr("profiles-photo-generate")).clicked()
        {
            actions.push(UiAction::GenerateProfilePhoto(profile.id.clone()));
            ui.close();
        }
        let has_photo = shown.photo(&profile.id).is_some();
        if has_photo
            && super::menu_row(ui, palette, Icon::Trash, tr("profiles-photo-remove")).clicked()
        {
            actions.push(UiAction::RemoveProfilePhoto(profile.id.clone()));
            ui.close();
        }
    });
}

/// Where Heion Sync will be: an account to keep Spaces, tabs and passwords
/// the same on each Mac. Not built yet, and the card says so plainly rather
/// than offering a sign-in that goes nowhere.
pub(super) fn sync_placeholder(ui: &mut Ui, palette: &Palette) {
    settings_section(ui, palette, tr("sync-title"), |ui| {
        ui.allocate_ui_with_layout(
            vec2(ui.available_width(), 52.0),
            egui::Layout::right_to_left(egui::Align::Center),
            |ui| {
                ui.press_if(false, egui::Button::new(tr("sync-manage-account")));
                ui.add_space(12.0);
                ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    let (rect, _) = ui.allocate_exact_size(vec2(48.0, 48.0), Sense::hover());
                    ui.painter().circle_filled(
                        rect.center(),
                        24.0,
                        palette.accent.gamma_multiply(0.18),
                    );
                    icons::draw_icon(
                        ui.painter(),
                        Rect::from_center_size(rect.center(), vec2(22.0, 22.0)),
                        Icon::Cloud,
                        palette.accent_ink(),
                    );
                    ui.add_space(10.0);
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 3.0;
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(tr("sync-account-name"))
                                    .size(16.0)
                                    .strong()
                                    .color(palette.text),
                            );
                            status_pill(ui, palette, tr("sync-work-in-progress"), palette.warning);
                        });
                        ui.label(
                            RichText::new(tr(crate::l10n::on_this_device(
                                "sync-account-detail",
                                "sync-account-detail-computer",
                            )))
                            .size(12.5)
                            .color(palette.text_muted),
                        );
                    });
                });
            },
        );
        note(
            ui,
            palette,
            tr(crate::l10n::on_this_device(
                "sync-placeholder-note",
                "sync-placeholder-note-computer",
            )),
        );
    });
}

/// Restore the default settings, or erase everything and start again. Each
/// asks first, and says what it keeps and what it removes.
pub(super) fn reset_settings(ui: &mut Ui, palette: &Palette, actions: &mut Vec<UiAction>) {
    #[derive(Clone, Copy, PartialEq)]
    enum Confirm {
        Defaults,
        Erase,
    }
    let confirm_id = Id::unique("reset_heion_confirmation");
    let ctx = ui.ctx().clone();
    let mut confirm = ctx
        .data(|data| data.get_temp::<Option<Confirm>>(confirm_id))
        .flatten();
    danger_section(ui, palette, tr("settings-reset-heion"), |ui| {
        setting_row(
            ui,
            palette,
            tr("settings-restore-defaults").trim_end_matches('…'),
            Some(tr("settings-restore-defaults-note")),
            |ui| {
                if ui.press(tr("settings-restore-defaults-button")).clicked() {
                    confirm = Some(Confirm::Defaults);
                }
            },
        );
        setting_row(
            ui,
            palette,
            tr("settings-erase-everything").trim_end_matches('…'),
            Some(tr("settings-erase-everything-note")),
            |ui| {
                let erase = egui::Button::new(
                    RichText::new(tr("settings-erase-everything-button"))
                        .color(danger_ink(palette)),
                )
                .fill(palette.danger);
                if ui.press_if(true, erase).clicked() {
                    confirm = Some(Confirm::Erase);
                }
            },
        );
    });

    if let Some(which) = confirm {
        let (title, body, button) = match which {
            Confirm::Defaults => (
                tr("settings-restore-defaults"),
                tr("settings-restore-defaults-confirm"),
                tr("settings-restore-defaults-button"),
            ),
            Confirm::Erase => (
                tr("settings-erase-everything"),
                tr(crate::l10n::on_this_device(
                    "settings-erase-everything-confirm",
                    "settings-erase-everything-confirm-computer",
                )),
                tr("settings-erase-everything-button"),
            ),
        };
        let modal = confirm_modal(confirm_id.with("modal"), palette).show(&ctx, |ui| {
            ui.set_max_width(360.0);
            ui.heading(title.trim_end_matches('…'));
            ui.add_space(4.0);
            note(ui, palette, body);
            ui.add_space(12.0);
            ui.horizontal(|ui| {
                if ui.press(tr("common-cancel")).clicked() {
                    ui.close();
                }
                let text = RichText::new(button);
                let text = if which == Confirm::Erase {
                    text.color(palette.danger)
                } else {
                    text
                };
                if ui.press(text).clicked() {
                    actions.push(match which {
                        Confirm::Defaults => UiAction::RestoreDefaultSettings,
                        Confirm::Erase => UiAction::EraseEverything,
                    });
                    ui.close();
                }
            });
        });
        if modal.should_close() {
            confirm = None;
        }
    }
    ctx.data_mut(|data| data.insert_temp(confirm_id, confirm));
}

/// A confirmation dialog on a solid card.
///
/// egui's own modal frame takes the window fill, which is the translucent
/// menu tint meant to sit on native glass. A modal has no glass behind it, so
/// that left the page's text showing straight through the dialog.
pub(super) fn confirm_modal(id: Id, palette: &Palette) -> egui::Modal {
    let fill = egui::Color32::from_rgb(palette.bg.r(), palette.bg.g(), palette.bg.b());
    egui::Modal::new(id)
        .backdrop_color(egui::Color32::from_black_alpha(if palette.dark {
            105
        } else {
            53
        }))
        .frame(
            Frame::NONE
                .fill(fill)
                .stroke(Stroke::new(1.0, palette.border))
                .corner_radius(palette.corner(Tier::Dialog))
                .inner_margin(Margin::same(20))
                .shadow(egui::epaint::Shadow {
                    offset: [0, 14],
                    blur: 38,
                    spread: 0,
                    color: egui::Color32::from_black_alpha(95),
                }),
        )
}
