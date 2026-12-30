//! Keyboard support for the same splitter that egui exposes to the mouse
//! and assistive technologies. Keep just one stop between the tabs and page.

use super::*;

const SIDEBAR: &str = "heion_sidebar";
pub(crate) const STEP: f32 = 8.0;

pub(super) fn panel_id(ctx: &egui::Context) -> Id {
    // Panel::left takes a salt relative to its parent, the viewport root.
    ctx.viewport_id().root_ui_id().with(SIDEBAR)
}

// egui 0.38 does not expose Panel's resize response. Keep its private salt
// here and verify it against Tab navigation through a real Panel below.
fn handle_id(ctx: &egui::Context) -> Id {
    panel_id(ctx).with("__resize")
}

pub(crate) fn reset_sidebar_width(ctx: &egui::Context) {
    let id = panel_id(ctx);
    ctx.data_mut(|data| data.remove::<egui::PanelState>(id));
}

/// Left and right move a focused splitter in the sidebar and its preview.
pub(crate) fn resize_delta(ui: &Ui) -> f32 {
    resize_axis_delta(ui, false)
}

pub(crate) fn resize_axis_delta(ui: &Ui, stacked: bool) -> f32 {
    let (less, more) = if stacked {
        (Key::ArrowUp, Key::ArrowDown)
    } else {
        (Key::ArrowLeft, Key::ArrowRight)
    };
    let steps = ui.input_mut(|input| {
        let grow = input.count_and_consume_key(egui::Modifiers::NONE, more);
        let shrink = input.count_and_consume_key(egui::Modifiers::NONE, less);
        grow as f32 - shrink as f32
    });
    if steps != 0.0 {
        // egui queues spatial navigation before the widget sees the key.
        ui.memory_mut(|m| m.move_focus(egui::FocusDirection::None));
    }
    steps * STEP
}

pub(super) fn panel(root: &Ui, mut width: f32, cap: f32) -> Panel {
    let id = handle_id(root.ctx());
    if root.memory(|m| m.has_focus(id)) {
        let delta = resize_delta(root);
        if delta != 0.0 {
            width = (width + delta).clamp(SIDEBAR_MIN_WIDTH, cap);
            reset_sidebar_width(root.ctx());
        }
    }
    Panel::left(SIDEBAR)
        .resizable(true)
        .default_size(width)
        .size_range(SIDEBAR_MIN_WIDTH..=cap)
}

/// Paint inside the sidebar, so native glass and the floating layout both
/// carry the grip. The trailing margin leaves the tab rows untouched.
pub(super) fn paint_grip(ui: &Ui, palette: &Palette) {
    let id = handle_id(ui.ctx());
    if !ui.memory(|m| m.has_focus(id)) || !ui.input(|i| i.focused) {
        return;
    }
    let centre = ui.max_rect().right_center() + vec2(f32::from(SIDEBAR_MARGIN.right) / 2.0, 0.0);
    draw_grip(&ui.ctx().layer_painter(ui.layer_id()), palette, centre);
}

pub(crate) fn draw_grip(painter: &egui::Painter, palette: &Palette, centre: egui::Pos2) {
    draw_axis_grip(painter, palette, centre, false);
}

pub(crate) fn draw_axis_grip(
    painter: &egui::Painter,
    palette: &Palette,
    centre: egui::Pos2,
    stacked: bool,
) {
    let size = if stacked {
        vec2(40.0, 4.0)
    } else {
        vec2(4.0, 40.0)
    };
    let grip = Rect::from_center_size(centre, size);
    painter.rect_filled(grip.expand(1.0), 3.0, palette.bg);
    painter.rect_filled(grip, 2.0, palette.text);
}

pub(super) fn refresh_focus(root: &Ui) {
    // Panel registers the handle *after* its contents have been painted.
    let id = handle_id(root.ctx());
    if root.memory(|m| m.had_focus_last_frame(id) != m.has_focus(id)) {
        root.request_repaint();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tab_reaches_a_visible_working_splitter_then_the_page() {
        let ctx = egui::Context::default();
        let palette = theme::resolve(
            theme::ThemeMode::Dark,
            true,
            theme::AccentColor::Blue,
            &theme::Appearance::default(),
        );
        let close = Id::unique("last_tab_close");
        let page = Id::unique("first_page_control");
        let mut settings = Settings::default();
        let cap = SIDEBAR_DEFAULT_WIDTH + STEP;
        let mut press = |key, modifiers| {
            let mut visible = false;
            for pressed in [true, false] {
                let input = egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(900.0, 600.0))),
                    events: vec![egui::Event::Key {
                        key,
                        physical_key: None,
                        pressed,
                        repeat: false,
                        modifiers,
                    }],
                    ..Default::default()
                };
                let mut output = ctx.run_ui(input, |root| {
                    panel(root, settings.sidebar_width, cap)
                        .frame(Frame::NONE.inner_margin(SIDEBAR_MARGIN))
                        .show_separator_line(false)
                        .show(root, |ui| {
                            ui.set_min_width(ui.available_width());
                            crate::ui::title_bar(
                                ui,
                                ui.max_rect(),
                                Id::unique("drag"),
                                &mut Vec::new(),
                            );
                            paint_grip(ui, &palette);
                            ui.interact(ui.max_rect(), close, Sense::click());
                        });
                    refresh_focus(root);
                    settings.sidebar_width = sidebar_width(root.ctx(), &settings);
                    root.interact(root.available_rect_before_wrap(), page, Sense::click());
                });
                output.textures_delta.clear();
                visible = output.shapes.iter().any(|shape| {
                    matches!(&shape.shape, Shape::Rect(r) if r.fill == palette.text
                        && r.rect.size() == vec2(4.0, 40.0)
                        && r.rect.right() < settings.sidebar_width)
                });
            }
            (
                ctx.memory(egui::Memory::focused),
                visible,
                settings.sidebar_width,
            )
        };
        let plain = egui::Modifiers::NONE;
        let back = egui::Modifiers::SHIFT;
        let handle = Some(handle_id(&ctx));
        let width = SIDEBAR_DEFAULT_WIDTH;
        assert_eq!(press(Key::Tab, plain), (Some(close), false, width));
        assert_eq!(press(Key::Tab, plain), (handle, true, width));
        assert_eq!(press(Key::ArrowRight, plain), (handle, true, cap));
        assert_eq!(press(Key::ArrowRight, plain), (handle, true, cap));
        assert_eq!(press(Key::Tab, plain), (Some(page), false, cap));
        assert_eq!(press(Key::Tab, back), (handle, true, cap));
        assert_eq!(press(Key::ArrowLeft, plain), (handle, true, width));
        assert_eq!(press(Key::Tab, back), (Some(close), false, width));
        assert!(egui::PanelState::load(&ctx, panel_id(&ctx)).is_some());
        reset_sidebar_width(&ctx);
        assert!(egui::PanelState::load(&ctx, panel_id(&ctx)).is_none());
    }
}
