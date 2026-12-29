//! Settings › Privacy & Data. Visited pages stay in the History manager.

use super::*;
use crate::widgets::Controls as _;

pub(super) fn settings_history(
    ui: &mut Ui,
    chrome: &mut ChromeContext,
    palette: &Palette,
    actions: &mut Vec<UiAction>,
) {
    let has_history = !chrome.library.history.is_empty();
    let mut requested = false;
    danger_section(ui, palette, "chrome-clear-all-history", |ui| {
        setting_row(
            ui,
            palette,
            tr("common-history"),
            Some(tr("history-description")),
            |ui| {
                if widgets::action_button(ui, palette, Icon::History, tr("common-open"), false)
                    .clicked()
                {
                    actions.push(UiAction::OpenHistory);
                }
            },
        );
        setting_row(
            ui,
            palette,
            tr("history-clear-note"),
            Some(tr("settings-history-effects")),
            |ui| {
                let clear = egui::Button::new(
                    RichText::new(tr("history-clear-button")).color(danger_ink(palette)),
                )
                .fill(palette.danger);
                requested = ui.press_if(has_history, clear).clicked();
            },
        );
    });
    confirm_clear_history(ui, palette, chrome, requested, actions);
}

/// The History manager and Settings use the same confirmation, with a separate
/// dialog per tab. Moving to a different Space never approves a pending clear.
pub(in crate::ui) fn confirm_clear_history(
    ui: &mut Ui,
    palette: &Palette,
    chrome: &ChromeContext,
    requested: bool,
    actions: &mut Vec<UiAction>,
) {
    let id = ui
        .scope_id()
        .with(("clear_history", chrome.browser.active_tab));
    let ctx = ui.ctx().clone();
    let pending = ctx
        .data(|data| data.get_temp::<bool>(id))
        .unwrap_or_default();
    if !requested && !pending {
        return;
    }
    if chrome.library.history.is_empty() {
        ctx.data_mut(|data| data.remove::<bool>(id));
        return;
    }
    let profile = profile_scope(chrome.profiles);
    let modal = history_dialog(&ctx, id, palette, &profile, requested);
    if pending && modal.inner {
        actions.push(UiAction::ClearHistory);
    }
    let open = !modal.should_close();
    ctx.data_mut(|data| data.insert_temp(id, open));
}

fn history_dialog(
    ctx: &egui::Context,
    id: Id,
    palette: &Palette,
    profile: &str,
    opening: bool,
) -> egui::ModalResponse<bool> {
    confirm_modal(id, palette).show(ctx, |ui| {
        ui.set_max_width((ctx.content_rect().width() - 64.0).clamp(120.0, 360.0));
        ui.heading(tr("chrome-clear-all-history"));
        ui.label(profile);
        note(ui, palette, tr("history-clear-note"));
        note(ui, palette, tr("settings-history-effects"));
        ui.add_space(12.0);
        ui.horizontal_wrapped(|ui| {
            let cancel = ui.press(tr("common-cancel"));
            if opening {
                cancel.request_focus();
            }
            if cancel.clicked() {
                ui.close();
            }
            let clear = RichText::new(tr("history-clear-button")).color(palette.danger);
            let confirmed = ui.press(clear).clicked();
            if confirmed {
                ui.close();
            }
            confirmed
        })
        .inner
    })
}

/// Ink that reads on a button filled with the danger colour, which is a
/// pale red under the dark theme and a deep one under the light.
pub(in crate::ui) fn danger_ink(palette: &Palette) -> egui::Color32 {
    if super::color_is_light(palette.danger) {
        egui::Color32::from_rgb(40, 12, 16)
    } else {
        egui::Color32::WHITE
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Event, Key, Modifiers, PointerButton, RawInput, Shape};

    #[test]
    fn history_needs_a_separate_confirmation_and_escape_cancels() {
        let ctx = egui::Context::default();
        crate::redraw::install_fonts(&ctx);
        let palette = theme::resolve(
            ThemeMode::Dark,
            true,
            AccentColor::Blue,
            &theme::Appearance::default(),
        );
        let id = Id::unique("history_dialog_test");
        let frame = |opening, events| {
            let input = RawInput {
                screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(320.0, 520.0))),
                events,
                ..Default::default()
            };
            let mut answer = (false, false);
            let mut output = ctx.run_ui(input, |_| {
                let response = history_dialog(&ctx, id, &palette, "Test profile", opening);
                answer = (response.inner, response.should_close());
            });
            output.textures_delta.clear();
            let button = output.shapes.iter().find_map(|s| match &s.shape {
                Shape::Text(label) if label.galley.text() == tr("history-clear-button") => {
                    Some(label.pos + 0.5 * label.galley.size())
                },
                _ => None,
            });
            (answer, button)
        };
        assert_eq!(frame(true, Vec::new()).0, (false, false));
        frame(false, Vec::new());
        let escape = Event::Key {
            key: Key::Escape,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::NONE,
        };
        assert_eq!(frame(false, vec![escape]).0, (false, true));

        frame(true, Vec::new());
        let button = frame(false, Vec::new()).1.expect("clear button");
        let click = |pressed| Event::PointerButton {
            pos: button,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        assert_eq!(
            frame(false, vec![Event::PointerMoved(button), click(true)]).0,
            (false, false)
        );
        assert_eq!(frame(false, vec![click(false)]).0, (true, true));
    }
}
