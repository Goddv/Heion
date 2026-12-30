//! Active devices come from Servo, independently of tab sound and saved grants.
//! Keep a stop action within reach even if a tab is pinned or in another Space.

use super::*;
use crate::state::Capture;

impl Capture {
    fn label(self) -> &'static str {
        tr(match self {
            Self::Camera => "capture-camera-in-use",
            Self::Microphone => "capture-mic-in-use",
            Self::Both => "capture-both-in-use",
        })
    }

    fn icon(self) -> Icon {
        match self {
            Self::Camera | Self::Both => Icon::Camera,
            Self::Microphone => Icon::Microphone,
        }
    }
}

pub(super) fn paint(
    ui: &Ui,
    palette: &Palette,
    button: &egui::Response,
    devices: Capture,
    stop: bool,
) {
    let center = button.rect.center();
    let radius = button.rect.height() * 0.45;
    let fill = palette.danger;
    let ink = palette.ink_on(fill).0;
    let painter = ui.painter();
    painter.circle_filled(center, radius, fill);
    if stop && (button.hovered() || button.has_focus()) {
        painter.rect_filled(
            Rect::from_center_size(center, vec2(radius, radius)),
            2.,
            ink,
        );
    } else {
        icons::draw_icon(
            painter,
            Rect::from_center_size(center, button.rect.size() * 0.64),
            devices.icon(),
            ink,
        );
    }
    if button.has_focus() {
        painter.circle_stroke(center, radius + 1.5, Stroke::new(1.5, palette.text));
    }
}

/// Register the target before any visibility check so keyboard users
/// can scroll a clipped tab into view. Paint it after the tab background.
pub(super) fn stop_button(
    ui: &Ui,
    palette: &Palette,
    rect: Rect,
    tab: TabId,
    devices: Capture,
    actions: &mut Vec<UiAction>,
) -> egui::Response {
    let button = ui.interact(
        rect,
        ui.scope_id().with(("stop-capture", tab)),
        Sense::click(),
    );
    if button.gained_focus() {
        button.scroll_to_me(None);
    }
    if button.clicked() {
        actions.push(UiAction::StopCapture(tab));
    }
    let label = format!("{} · {}", devices.label(), tr("chrome-stop"));
    button.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, button.enabled(), &label));
    crate::overlay_glass::tooltip(
        button.on_hover_cursor(CursorIcon::PointingHand),
        palette,
        label,
    )
}

/// A single indicator opens a list of the sites that currently use a
/// device. Never put a private hostname into an ordinary window.
pub(super) fn menu(
    ui: &mut Ui,
    browser: &BrowserState,
    palette: &Palette,
    actions: &mut Vec<UiAction>,
) -> bool {
    let captures = browser.workspaces.iter().flat_map(|space| {
        space
            .tabs
            .iter()
            .filter_map(move |tab| tab.capture.map(|devices| (space.private, tab, devices)))
    });
    let Some(devices) = captures
        .clone()
        .map(|(_, _, devices)| devices)
        .reduce(|a, b| if a == b { a } else { Capture::Both })
    else {
        return false;
    };
    let (_, button) = ui.allocate_exact_size(vec2(24., 24.), Sense::click());
    paint(ui, palette, &button, devices, false);
    button.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, devices.label()));
    let button = crate::overlay_glass::tooltip(
        button.on_hover_cursor(CursorIcon::PointingHand),
        palette,
        devices.label(),
    );
    let popup =
        egui::Popup::menu(&button).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside);
    crate::overlay_glass::popup(popup, ui.ctx(), |ui| {
        ui.set_width(248.);
        let private = browser.workspaces[browser.active_workspace].private;
        egui::ScrollArea::vertical()
            .max_height(280.)
            .show(ui, |ui| {
                for (hidden, tab, kind) in captures {
                    ui.push_id(tab.id, |ui| {
                        let origin = if hidden && !private {
                            tr("space-private-name").to_owned()
                        } else {
                            url::Url::parse(&tab.url)
                                .map(|url| url.origin().ascii_serialization())
                                .unwrap_or_else(|_| tr("dialog-this-page").to_owned())
                        };
                        ui.add(
                            egui::Label::new(RichText::new(origin).color(palette.text).strong())
                                .wrap(),
                        );
                        if crate::widgets::action_button(
                            ui,
                            palette,
                            kind.icon(),
                            &format!("{} · {}", kind.label(), tr("chrome-stop")),
                            false,
                        )
                        .clicked()
                        {
                            actions.push(UiAction::StopCapture(tab.id));
                            ui.close();
                        }
                    });
                }
            });
    });
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Context, Event, Modifiers, PointerButton, RawInput, Shape};

    #[test]
    fn address_menu_can_stop_a_hidden_tab_without_showing_its_private_site() {
        let ctx = Context::default();
        crate::redraw::install_fonts(&ctx);
        let palette = theme::resolve(
            theme::ThemeMode::Light,
            false,
            theme::AccentColor::Sky,
            &theme::Appearance::default(),
        );
        let mut browser = BrowserState::new("https://normal.example/");
        let private = browser.add_private_workspace("Test");
        let id = browser.add_tab(private, "https://private.example/call");
        browser.tab_mut(id).unwrap().capture = Some(Capture::Microphone);
        let mut actions = Vec::new();
        let mut draw = |events| {
            let mut frame = ctx.run_ui(
                RawInput {
                    events,
                    ..Default::default()
                },
                |ui| {
                    assert!(menu(ui, &browser, &palette, &mut actions));
                },
            );
            frame.textures_delta.clear();
            frame.shapes
        };
        let open = draw(vec![])
            .iter()
            .find_map(|s| match &s.shape {
                Shape::Circle(circle) if circle.fill == palette.danger => Some(circle.center),
                _ => None,
            })
            .expect("active device indicator");
        let click = |pos, pressed| Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        draw(vec![Event::PointerMoved(open), click(open, true)]);
        draw(vec![click(open, false)]);
        let shapes = draw(vec![]);
        let labels: Vec<_> = shapes
            .iter()
            .filter_map(|s| match &s.shape {
                Shape::Text(t) => Some((t.galley.text(), t.pos + t.galley.size() * 0.5)),
                _ => None,
            })
            .collect();
        assert!(
            labels
                .iter()
                .any(|(label, _)| *label == tr("space-private-name"))
        );
        assert!(
            labels
                .iter()
                .all(|(label, _)| !label.contains("private.example"))
        );
        let stop = labels
            .iter()
            .find(|(label, _)| label.contains(tr("chrome-stop")))
            .expect("stop control")
            .1;
        draw(vec![Event::PointerMoved(stop), click(stop, true)]);
        draw(vec![click(stop, false)]);
        assert!(matches!(actions[..], [UiAction::StopCapture(tab)] if tab == id));
    }
}
