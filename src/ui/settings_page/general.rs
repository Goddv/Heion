//! Settings › General: profiles, browsing, the trackpad, sync and resetting
//! Heion.

use super::*;
use crate::engines;
use crate::widgets::Controls as _;

pub(crate) fn settings_general(
    ui: &mut Ui,
    chrome: &mut ChromeContext,
    palette: &Palette,
    actions: &mut Vec<UiAction>,
) {
    profile_settings(
        ui,
        palette,
        chrome.profiles,
        chrome.wallpaper.can_generate(),
        actions,
    );
    browsing_settings(ui, chrome, palette, actions);
    trackpad_settings(ui, chrome, palette, actions);
    sync_placeholder(ui, palette);
    reset_settings(ui, palette, actions);
}

/// Where Heion starts, where it searches, and in which language.
fn browsing_settings(
    ui: &mut Ui,
    chrome: &mut ChromeContext,
    palette: &Palette,
    actions: &mut Vec<UiAction>,
) {
    settings_section(ui, palette, tr("settings-browsing"), |ui| {
        let homepage = tr("settings-homepage");
        setting_row(ui, palette, homepage, None, |ui| {
            let field = crate::overlay_glass::text_field(
                ui,
                TextEdit::singleline(&mut chrome.settings.homepage)
                    .font(FontId::proportional(13.0))
                    .desired_width(250.0_f32.min(ui.available_width() - 24.0)),
            )
            .response;
            field.widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, homepage));
            if field.lost_focus() {
                actions.push(UiAction::SettingsChanged);
            }
        });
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
        setting_row(
            ui,
            palette,
            tr("ui-language"),
            Some(tr("language-fallback")),
            |ui| language_picker(ui, chrome.settings, true, actions),
        );
    });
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
            let size = if current { 44.0 } else { 32.0 };
            let name = profile.label();
            let typed = match &mut editing.rename {
                Some((which, typed)) if *which == profile.id => Some(typed),
                _ => None,
            };
            let badge = |ui: &mut Ui| {
                profile_badge(ui, palette, shown, &profile, size, can_generate, actions);
            };
            let pressed = ui
                .push_id(&profile.id, |ui| match typed {
                    Some(typed) => {
                        let focus = std::mem::take(&mut editing.focus);
                        rename_row(ui, palette, badge, typed, focus)
                    },
                    None => profile_row(ui, palette, (Vec2::splat(size), badge), &name, current),
                })
                .inner;
            match pressed {
                Some(Pressed::Open) => {
                    actions.push(UiAction::SwitchProfile(profile.id.clone()));
                },
                Some(Pressed::Rename) => {
                    editing.rename = Some((profile.id.clone(), name));
                    editing.focus = true;
                },
                Some(Pressed::Remove) => editing.remove = Some(profile.id.clone()),
                Some(Pressed::Done) => {
                    if let Some((which, typed)) = editing.rename.take() {
                        changed |= registry.rename(&which, &typed);
                    }
                },
                Some(Pressed::Cancel) => editing.rename = None,
                None => {},
            }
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

/// What was pressed on the row of a profile.
enum Pressed {
    Open,
    Rename,
    Remove,
    /// The name typed is the one to have.
    Done,
    /// The name stays what it was.
    Cancel,
}

fn profile_row(
    ui: &mut Ui,
    palette: &Palette,
    badge: (Vec2, impl FnOnce(&mut Ui)),
    name: &str,
    current: bool,
) -> Option<Pressed> {
    let mut pressed = None;
    let description = current.then(|| tr("profiles-in-use"));
    led_row(ui, palette, badge, name, description, |ui| {
        if !current {
            let label = RichText::new(tr("profiles-remove")).color(palette.danger);
            if ui.press(label).clicked() {
                pressed = Some(Pressed::Remove);
            }
            if ui.press(tr("profiles-open")).clicked() {
                pressed = Some(Pressed::Open);
            }
        }
        if ui.press(tr("profiles-rename")).clicked() {
            pressed = Some(Pressed::Rename);
        }
    });
    pressed
}

/// The row of a profile while its name is being changed.
fn rename_row(
    ui: &mut Ui,
    palette: &Palette,
    badge: impl FnOnce(&mut Ui),
    typed: &mut String,
    focus: bool,
) -> Option<Pressed> {
    on_row(ui, palette, "", None, |ui| {
        ui.add_space(5.0);
        let pressed = ui.horizontal(|ui| {
            badge(ui);
            ui.add_space(4.0);
            let field = crate::overlay_glass::text_field(
                ui,
                TextEdit::singleline(typed)
                    .char_limit(crate::profiles::MAX_NAME)
                    .font(FontId::proportional(13.0))
                    .desired_width((ui.available_width() - 120.0).clamp(80.0, 260.0)),
            )
            .response;
            field.widget_info(|| {
                let label = tr("profiles-new-name");
                egui::WidgetInfo::labeled(egui::Role::TextInput, true, label)
            });
            if focus {
                field.request_focus();
            }
            let pressed = |key| ui.input(|input| input.key_pressed(key));
            let enter = field.lost_focus() && pressed(Key::Enter);
            let escape = pressed(Key::Escape);
            if ui.press(tr("common-done")).clicked() || enter {
                Some(Pressed::Done)
            } else {
                escape.then_some(Pressed::Cancel)
            }
        });
        ui.add_space(5.0);
        pressed.inner
    })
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
        let size = Vec2::splat(40.0);
        let picture = |ui: &mut Ui| {
            let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
            icon_tile(ui.painter(), rect, Icon::Cloud, palette);
        };
        led_row(
            ui,
            palette,
            (size, picture),
            tr("sync-account-name"),
            Some(tr(crate::l10n::on_this_device(
                "sync-account-detail",
                "sync-account-detail-computer",
            ))),
            |ui| {
                let label = tr("sync-work-in-progress");
                status_pill(ui, palette, label, palette.warning, Sense::hover());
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
