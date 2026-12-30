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
    Saved,
    Optional(bool),
}

impl Retention {
    pub(crate) fn for_request(kind: Option<Kind>, private: bool, embedded: bool) -> Self {
        match kind {
            _ if private => Self::Temporary,
            Some(Kind::Camera | Kind::Microphone) if embedded => Self::Temporary,
            Some(Kind::Camera | Kind::Microphone) => Self::Optional(false),
            Some(Kind::Location | Kind::Notifications) => Self::Saved,
            None => Self::Temporary,
        }
    }

    pub(crate) fn save(self) -> bool {
        matches!(self, Self::Saved | Self::Optional(true))
    }
}

#[derive(Clone)]
pub(crate) struct Prompt {
    title: String,
    frame: Option<String>,
    icon: Icon,
    pub(crate) retention: Retention,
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
        self.clone().show(&mut measure, palette, false);
        measure.min_rect().height().ceil()
    }

    pub(crate) fn show(
        &mut self,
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
        let hint = if self.retention.save() {
            tr("dialog-you-can-change-your-mind-later-in")
        } else {
            tr("dialog-permission-temporary")
        };
        if let Retention::Optional(save) = &mut self.retention {
            widgets::toggle_row(
                ui,
                save,
                tr("dialog-remember-for-site"),
                Some(hint),
                palette,
            );
        } else {
            ui.add(
                Label::new(RichText::new(hint).size(13.).color(palette.text_muted))
                    .wrap()
                    .selectable(false),
            );
        }

        let block = tr("dialog-block");
        let allow = tr(if self.retention.save() {
            "dialog-allow"
        } else {
            "dialog-allow-once"
        });
        let required = [block, allow]
            .iter()
            .map(|text| {
                ui.painter()
                    .layout_no_wrap((*text).to_owned(), FontId::proportional(12.5), palette.text)
                    .size()
                    .x
                    + 44.
            })
            .sum::<f32>()
            + ui.spacing().item_spacing.x;
        let actions = |ui: &mut Ui| {
            let deny = widgets::action_button(ui, palette, Icon::XCircle, block, false);
            if focus_block && ui.is_enabled() {
                deny.request_focus();
            }
            let grant = widgets::action_button(ui, palette, Icon::Check, allow, true);
            if deny.clicked() {
                Some(Decision::Block)
            } else if grant.clicked() {
                Some(Decision::Allow)
            } else {
                None
            }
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
    fn only_a_first_party_device_request_can_offer_to_remember() {
        for kind in [Kind::Camera, Kind::Microphone] {
            for (private, embedded) in [(true, false), (true, true), (false, true)] {
                assert_eq!(
                    Retention::for_request(Some(kind), private, embedded),
                    Retention::Temporary
                );
            }
            let regular = Retention::for_request(Some(kind), false, false);
            assert_eq!(regular, Retention::Optional(false));
            assert!(!regular.save());
        }
        assert!(Retention::Optional(true).save());
        assert!(Retention::for_request(Some(Kind::Notifications), false, false).save());
        assert!(!Retention::for_request(Some(Kind::Location), true, false).save());
        assert!(!Retention::for_request(None, false, false).save());
    }

    #[test]
    fn long_origins_wrap_and_pointer_choices_match_the_displayed_duration() {
        for (width, dark) in [(202., false), (412., true)] {
            let ctx = Context::default();
            crate::redraw::install_fonts(&ctx);
            let palette = theme::resolve(
                ThemeMode::Auto,
                dark,
                AccentColor::Sky,
                &Appearance::default(),
            );
            let host = format!("https://{}meet.example:8443", "conference.".repeat(15));
            let mut prompt = Prompt::new(
                PermissionFeature::Camera,
                &host,
                None,
                Retention::Optional(false),
            );
            let mut draw = |events| {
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
                ("dialog-allow-once", Some(Decision::Allow)),
                ("dialog-remember-for-site", None),
                ("dialog-allow", Some(Decision::Allow)),
                ("dialog-block", Some(Decision::Block)),
            ] {
                let (_, output) = draw(vec![]);
                let pos = output
                    .shapes
                    .iter()
                    .find_map(|s| match &s.shape {
                        Shape::Text(t) if t.galley.text() == tr(label) => {
                            Some(t.pos + t.galley.size() * 0.5)
                        },
                        _ => None,
                    })
                    .expect("visible permission action");
                let click = |pressed| Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed,
                    modifiers: Modifiers::NONE,
                };
                draw(vec![Event::PointerMoved(pos), click(true)]);
                assert_eq!(draw(vec![click(false)]).0, expected);
            }
            assert!(prompt.retention.save());
        }
    }
}
