//! Shared by the site prompt and the offline example on the Updates page.
//! No permission request, device or profile is accessible from the example.

use egui::{Align, FontId, Label, Layout, Rect, RichText, Ui, UiBuilder, vec2};
use servo::PermissionFeature;

use crate::icons::{self, Icon};
use crate::l10n::{message, text as tr};
use crate::site_permissions::{Decision, Kind};
use crate::theme::Palette;
use crate::widgets;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Retention {
    Temporary,
    Site,
}

impl Retention {
    pub(crate) fn for_request(kind: Option<Kind>, private: bool, embedded: bool) -> Self {
        if kind.is_some() && !private && !embedded {
            Self::Site
        } else {
            Self::Temporary
        }
    }
}

pub(crate) struct Prompt {
    title: String,
    frame: Option<String>,
    icon: Icon,
    retention: Retention,
}

impl Prompt {
    pub(crate) fn new(
        feature: PermissionFeature,
        host: &str,
        top: Option<&str>,
        retention: Retention,
    ) -> Self {
        let icon = match feature {
            PermissionFeature::Camera => Icon::Camera,
            PermissionFeature::Microphone => Icon::Microphone,
            _ => Icon::Globe,
        };
        Self {
            title: message(permission_prompt(feature), [("host", host.into())]),
            frame: top.map(|page| message("dialog-asked-by-a-frame-on", [("host", page.into())])),
            icon,
            retention,
        }
    }

    /// Measure the same wrapped content we draw. Two long origins, a
    /// translated prompt or stacked buttons can each change the height.
    pub(crate) fn height(&self, ui: &mut Ui, palette: &Palette, width: f32) -> f32 {
        let rect = Rect::from_min_size(ui.max_rect().min, vec2(width, 0.));
        let mut measure = ui.new_child(
            UiBuilder::new()
                .id_salt("measure-permission")
                .invisible()
                .sizing_pass()
                .layout(Layout::top_down(Align::Min))
                .max_rect(rect),
        );
        self.show(&mut measure, palette, false);
        measure.min_rect().height().ceil()
    }

    pub(crate) fn show(
        &self,
        ui: &mut Ui,
        palette: &Palette,
        focus_block: bool,
    ) -> Option<Decision> {
        ui.spacing_mut().item_spacing = vec2(8., 8.);
        ui.horizontal_top(|ui| {
            let (icon, _) = ui.allocate_exact_size(vec2(24., 24.), egui::Sense::hover());
            icons::draw_icon(ui.painter(), icon, self.icon, palette.accent_ink());
            ui.add(
                Label::new(
                    RichText::new(&self.title)
                        .size(15.)
                        .strong()
                        .color(palette.text),
                )
                .wrap()
                .selectable(false),
            );
        });
        if let Some(frame) = &self.frame {
            ui.add(
                Label::new(RichText::new(frame).size(13.).color(palette.text_muted))
                    .wrap()
                    .selectable(false),
            );
        }
        let hint = match self.retention {
            Retention::Site => tr("dialog-permission-site"),
            Retention::Temporary => tr("dialog-permission-temporary"),
        };
        ui.add(
            Label::new(RichText::new(hint).size(13.).color(palette.text_muted))
                .wrap()
                .selectable(false),
        );

        // Ask allows just this request. Make that the prominent action,
        // and focus Block before accepting any keyboard input.
        let block = (Decision::Block, Icon::XCircle, tr("dialog-block"));
        let once = (Decision::Ask, Icon::Clock, tr("dialog-allow-once"));
        let choices = match self.retention {
            Retention::Site => &[
                block,
                once,
                (Decision::Allow, Icon::Check, tr("dialog-always-allow")),
            ][..],
            Retention::Temporary => &[block, once][..],
        };
        let required = choices
            .iter()
            .map(|&(_, _, text)| {
                ui.painter()
                    .layout_no_wrap(text.to_owned(), FontId::proportional(12.5), palette.text)
                    .size()
                    .x
                    + 44.
            })
            .sum::<f32>()
            + (choices.len() - 1) as f32 * ui.spacing().item_spacing.x;
        let actions = |ui: &mut Ui| {
            let mut answer = None;
            for &(decision, icon, label) in choices {
                let button =
                    widgets::action_button(ui, palette, icon, label, decision == Decision::Ask);
                if focus_block && decision == Decision::Block && ui.is_enabled() {
                    button.request_focus();
                }
                if button.clicked() {
                    answer = Some(decision);
                }
            }
            answer
        };
        if ui.available_width() >= required {
            ui.horizontal(actions).inner
        } else {
            ui.vertical(actions).inner
        }
    }
}

/// What to call a capability on screen. Phrased to finish "example.com
/// wants …", so a person reads a sentence rather than a spec term.
pub(crate) fn permission_prompt(feature: servo::PermissionFeature) -> &'static str {
    use servo::PermissionFeature as F;
    match feature {
        F::Geolocation => "dialog-permission-location",
        F::Notifications => "dialog-permission-notifications",
        F::Push => "dialog-permission-push",
        F::Midi => "dialog-permission-midi",
        F::Camera => "dialog-permission-camera",
        F::Microphone => "dialog-permission-microphone",
        F::Speaker => "dialog-permission-speaker",
        F::DeviceInfo => "dialog-permission-device-info",
        F::BackgroundSync => "dialog-permission-background-sync",
        F::Bluetooth => "dialog-permission-bluetooth",
        F::PersistentStorage => "dialog-permission-persistent-storage",
        F::ScreenWakeLock(_) => "dialog-permission-screen-wake-lock",
        F::Gamepad => "dialog-permission-gamepad",
        // Deliberately exhaustive, with no catch-all: when Servo adds a
        // feature this stops compiling, which is the moment to decide what to
        // call it rather than shipping "a permission".
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::{self, AccentColor, Appearance, ThemeMode};
    use egui::{Context, Event, Modifiers, PointerButton, RawInput, Shape};

    #[test]
    fn only_a_regular_first_party_request_can_offer_to_remember() {
        for kind in [
            Kind::Camera,
            Kind::Microphone,
            Kind::Location,
            Kind::Notifications,
        ] {
            for (private, embedded) in [(true, false), (true, true), (false, true)] {
                assert_eq!(
                    Retention::for_request(Some(kind), private, embedded),
                    Retention::Temporary
                );
            }
            assert_eq!(
                Retention::for_request(Some(kind), false, false),
                Retention::Site
            );
        }
        assert_eq!(
            Retention::for_request(None, false, false),
            Retention::Temporary
        );
    }

    #[test]
    fn long_origins_wrap_and_pointer_choices_match_the_displayed_duration() {
        for (width, dark, retention) in [
            (202., false, Retention::Site),
            (412., true, Retention::Site),
            (202., true, Retention::Temporary),
        ] {
            let ctx = Context::default();
            crate::redraw::install_fonts(&ctx);
            let palette = theme::resolve(
                ThemeMode::Auto,
                dark,
                AccentColor::Sky,
                &Appearance::default(),
            );
            let host = format!("https://{}meet.example:8443", "conference.".repeat(15));
            let prompt = Prompt::new(PermissionFeature::Camera, &host, None, retention);
            let draw = |events| {
                let mut answer = None;
                let mut output = ctx.run_ui(
                    RawInput {
                        events,
                        ..Default::default()
                    },
                    |ui| {
                        ui.set_width(width);
                        let height = prompt.height(ui, &palette, width);
                        answer = prompt.show(ui, &palette, false);
                        assert!(ui.min_rect().width() <= width + 1.);
                        assert!(ui.min_rect().height() <= height + 1.);
                    },
                );
                output.textures_delta.clear();
                (answer, output)
            };
            for (label, expected) in [
                ("dialog-allow-once", Some(Decision::Ask)),
                ("dialog-always-allow", Some(Decision::Allow)),
                ("dialog-block", Some(Decision::Block)),
            ] {
                let (_, output) = draw(vec![]);
                let pos = output.shapes.iter().find_map(|s| match &s.shape {
                    Shape::Text(t) if t.galley.text() == tr(label) => {
                        Some(t.pos + t.galley.size() * 0.5)
                    },
                    _ => None,
                });
                if retention == Retention::Temporary && expected == Some(Decision::Allow) {
                    assert!(pos.is_none());
                    continue;
                }
                let pos = pos.expect("visible permission action");
                let click = |pressed| Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed,
                    modifiers: Modifiers::NONE,
                };
                draw(vec![Event::PointerMoved(pos), click(true)]);
                assert_eq!(draw(vec![click(false)]).0, expected);
            }
        }
    }

    #[test]
    fn block_has_initial_focus_and_allow_once_precedes_permanent_access() {
        use egui::Key::{Enter, Tab};
        let ctx = Context::default();
        crate::redraw::install_fonts(&ctx);
        let palette = theme::resolve(
            ThemeMode::Dark,
            true,
            AccentColor::Sky,
            &Appearance::default(),
        );
        let prompt = Prompt::new(
            PermissionFeature::Microphone,
            "https://meet.example",
            None,
            Retention::Site,
        );
        let frame = |event: Option<Event>, first| {
            let input = RawInput {
                events: event.into_iter().collect(),
                ..Default::default()
            };
            let mut answer = None;
            ctx.run_ui(input, |ui| {
                ui.set_width(228.);
                answer = prompt.show(ui, &palette, first);
            })
            .textures_delta
            .clear();
            answer
        };
        let press = |key| {
            let event = |pressed| Event::Key {
                key,
                physical_key: None,
                pressed,
                repeat: false,
                modifiers: Modifiers::NONE,
            };
            let answer = frame(Some(event(true)), false);
            let released = frame(Some(event(false)), false);
            answer.or(released)
        };
        assert_eq!(frame(None, true), None);
        assert_eq!(press(Enter), Some(Decision::Block));
        assert_eq!(press(Tab), None);
        assert_eq!(press(Enter), Some(Decision::Ask));
        assert_eq!(press(Tab), None);
        assert_eq!(press(Enter), Some(Decision::Allow));
    }
}
