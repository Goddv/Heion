//! Active devices come from Servo, independently of tab sound and saved grants.
//! Keep a stop action within reach even if a tab is pinned or in another Space.

use super::*;
use crate::state::{Capture, Tab};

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

    pub(super) fn indicator_width(self) -> f32 {
        if self == Self::Both { 44. } else { 24. }
    }
}

fn indicator_id() -> Id {
    Id::unique("heion_device_sharing")
}

fn paint_indicator(
    ui: &Ui,
    palette: &Palette,
    button: &egui::Response,
    devices: Capture,
    fill: Color32,
) {
    let ink = palette.ink_on(fill).0;
    let painter = ui.painter();
    let rect = button.rect;
    if button.hovered() || button.has_focus() {
        painter.rect_filled(rect.expand(3.), 15., fill.gamma_multiply(0.22));
    }
    painter.rect_filled(rect, 12., fill);
    let glyph = |offset, icon| {
        let bounds = Rect::from_center_size(rect.center() + vec2(offset, 0.), vec2(14., 14.));
        icons::draw_icon(painter, bounds, icon, ink);
    };
    if devices == Capture::Both {
        glyph(-9., Icon::Camera);
        glyph(9., Icon::Microphone);
    } else {
        glyph(0., devices.icon());
    }
    if button.has_focus() {
        painter.rect_stroke(
            rect.expand(3.),
            15.,
            Stroke::new(1.5, palette.text),
            StrokeKind::Inside,
        );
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
    let label = format!("{} · {}", devices.label(), tr("capture-stop-sharing"));
    button.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, button.enabled(), &label));
    crate::overlay_glass::tooltip(
        button.on_hover_cursor(CursorIcon::PointingHand),
        palette,
        label,
    )
}

fn captures(browser: &BrowserState) -> impl Iterator<Item = (bool, &Tab, Capture)> {
    browser.workspaces.iter().flat_map(|space| {
        space
            .tabs
            .iter()
            .filter_map(move |tab| tab.capture.map(|devices| (space.private, tab, devices)))
    })
}

pub(super) fn live_devices(browser: &BrowserState) -> Option<Capture> {
    captures(browser)
        .map(|(_, _, devices)| devices)
        .reduce(|a, b| if a == b { a } else { Capture::Both })
}

/// The indicator keeps its keyboard focus when a second device starts or a
/// tab changes. A private hostname must never appear in a regular window.
pub(super) fn menu(
    ui: &mut Ui,
    browser: &BrowserState,
    first: usize,
    devices: Capture,
    palette: &Palette,
    actions: &mut Vec<UiAction>,
) -> Id {
    let (_, rect) = ui.allocate_space(vec2(devices.indicator_width(), 24.));
    let button = ui.interact(rect, indicator_id(), Sense::click());
    // The marker follows the active Space even with a fixed global accent.
    let fill = browser.space_colour(browser.active_workspace, first);
    paint_indicator(ui, palette, &button, devices, fill);
    button.widget_info(|| {
        egui::WidgetInfo::labeled(egui::Role::Button, button.enabled(), devices.label())
    });
    let button = crate::overlay_glass::tooltip(
        button.on_hover_cursor(CursorIcon::PointingHand),
        palette,
        devices.label(),
    );
    let popup = egui::Popup::menu(&button)
        .gap(8.)
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside);
    crate::overlay_glass::popup(popup, ui.ctx(), |ui| {
        ui.set_width((ui.ctx().content_rect().width() - 48.).clamp(168., 240.));
        let private = browser.workspaces[browser.active_workspace].private;
        egui::ScrollArea::vertical()
            .max_height((ui.ctx().content_rect().height() - 88.).clamp(112., 280.))
            .show(ui, |ui| {
                for (index, (hidden, tab, kind)) in captures(browser).enumerate() {
                    if index > 0 {
                        ui.separator();
                    }
                    ui.push_id(tab.id, |ui| {
                        let origin = if hidden && !private {
                            tr("space-private-name").to_owned()
                        } else {
                            url::Url::parse(&tab.url)
                                .map(|url| url.origin().ascii_serialization())
                                .unwrap_or_else(|_| tr("dialog-this-page").to_owned())
                        };
                        ui.add(
                            egui::Label::new(RichText::new(&origin).color(palette.text).strong())
                                .wrap(),
                        );
                        ui.add(
                            egui::Label::new(
                                RichText::new(kind.label())
                                    .size(12.)
                                    .color(palette.text_muted),
                            )
                            .wrap(),
                        );
                        ui.add_space(4.);
                        let stop = crate::widgets::action_button(
                            ui,
                            palette,
                            Icon::XCircle,
                            tr("capture-stop-sharing"),
                            false,
                        );
                        stop.widget_info(|| {
                            egui::WidgetInfo::labeled(
                                egui::Role::Button,
                                stop.enabled(),
                                format!(
                                    "{} · {origin} · {}",
                                    tr("capture-stop-sharing"),
                                    kind.label()
                                ),
                            )
                        });
                        if button.clicked() && index == 0 {
                            stop.request_focus();
                        }
                        if stop.gained_focus() {
                            stop.scroll_to_me(None);
                        }
                        if stop.clicked() {
                            actions.push(UiAction::StopCapture(tab.id));
                            ui.close();
                        }
                    });
                }
            });
        if ui.input(|input| input.key_pressed(Key::Escape)) {
            button.request_focus();
        }
    });
    button.id
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Context, Event, Modifiers, PointerButton, RawInput, Shape};

    #[test]
    fn live_indicator_combines_tabs_and_follows_the_space_independently_of_the_accent() {
        let ctx = Context::default();
        crate::redraw::install_fonts(&ctx);
        let mut browser = BrowserState::new("https://call.example/");
        assert!(live_devices(&browser).is_none());
        let camera = browser.add_tab(0, "https://camera.example/");
        let mic = browser.add_tab(0, "https://mic.example/");
        browser.tab_mut(camera).unwrap().capture = Some(Capture::Camera);
        let mut indicator = None;
        for (dark, rgb, expected, width) in [
            (false, [0, 0, 0], Capture::Camera, 24.),
            (true, [255, 255, 255], Capture::Both, 44.),
            (false, [48, 96, 238], Capture::Both, 44.),
        ] {
            let palette = theme::resolve(
                theme::ThemeMode::Auto,
                dark,
                theme::AccentColor::Rose,
                &theme::Appearance::default(),
            );
            browser.set_space_colour(0, Some(rgb));
            if expected == Capture::Both {
                browser.tab_mut(mic).unwrap().capture = Some(Capture::Microphone);
            }
            let devices = live_devices(&browser).unwrap();
            assert_eq!(devices, expected);
            let mut frame = ctx.run_ui(RawInput::default(), |ui| {
                let id = menu(ui, &browser, 0, devices, &palette, &mut vec![]);
                assert_eq!(*indicator.get_or_insert(id), id);
            });
            frame.textures_delta.clear();
            let fill = browser.space_colour(0, 0);
            let ink = palette.ink_on(fill).0;
            assert!(frame.shapes.iter().any(|s| matches!(&s.shape,
                Shape::Rect(r) if r.fill == fill && r.rect.size() == vec2(width, 24.))));
            let drawn = |icon: Icon| {
                frame.shapes.iter().any(|s| {
                    matches!(&s.shape,
                Shape::Text(t) if t.fallback_color == ink && t.galley.text() == icon.glyph())
                })
            };
            assert!(drawn(Icon::Camera));
            assert_eq!(drawn(Icon::Microphone), expected == Capture::Both);
        }
    }

    #[test]
    fn enter_opens_the_live_menu_and_escape_returns_focus_without_stopping() {
        let ctx = Context::default();
        crate::redraw::install_fonts(&ctx);
        let palette = theme::resolve(
            theme::ThemeMode::Dark,
            true,
            theme::AccentColor::Sky,
            &theme::Appearance::default(),
        );
        let mut browser = BrowserState::new("https://normal.example/");
        let tab = browser.add_tab(0, "https://call.example/");
        browser.tab_mut(tab).unwrap().capture = Some(Capture::Both);
        let press = |key| {
            let mut actions = vec![];
            for pressed in [true, false] {
                let event = Event::Key {
                    key,
                    physical_key: None,
                    pressed,
                    repeat: false,
                    modifiers: Modifiers::NONE,
                };
                let input = RawInput {
                    events: vec![event],
                    ..Default::default()
                };
                ctx.run_ui(input, |ui| {
                    menu(ui, &browser, 0, Capture::Both, &palette, &mut actions);
                })
                .textures_delta
                .clear();
            }
            actions
        };
        assert!(press(Key::Tab).is_empty());
        assert_eq!(ctx.memory(egui::Memory::focused), Some(indicator_id()));
        assert!(press(Key::Enter).is_empty());
        assert!(egui::Popup::is_any_open(&ctx));
        assert!(press(Key::Escape).is_empty());
        assert!(!egui::Popup::is_any_open(&ctx));
        assert_eq!(ctx.memory(egui::Memory::focused), Some(indicator_id()));
        assert!(press(Key::Enter).is_empty());
        assert!(matches!(press(Key::Enter)[..], [UiAction::StopCapture(id)] if id == tab));
    }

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
                    menu(
                        ui,
                        &browser,
                        0,
                        live_devices(&browser).unwrap(),
                        &palette,
                        &mut actions,
                    );
                },
            );
            frame.textures_delta.clear();
            frame.shapes
        };
        let open = draw(vec![])
            .iter()
            .find_map(|s| match &s.shape {
                Shape::Rect(rect)
                    if rect.fill == browser.space_colour(browser.active_workspace, 0) =>
                {
                    Some(rect.rect.center())
                },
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
            .find(|(label, _)| label.contains(tr("capture-stop-sharing")))
            .expect("stop control")
            .1;
        draw(vec![Event::PointerMoved(stop), click(stop, true)]);
        draw(vec![click(stop, false)]);
        assert!(matches!(actions[..], [UiAction::StopCapture(tab)] if tab == id));
    }
}
