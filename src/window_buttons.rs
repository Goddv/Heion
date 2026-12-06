//! The window's own buttons and edges on Linux.
//!
//! Heion's sidebar runs to the top of the window, as it does on the Mac, so
//! the window has no title bar for the desktop to put its buttons in. Where
//! macOS lends its traffic lights, here Heion draws the buttons itself: the
//! ones the desktop's button layout asks for, in its order: its start side in
//! the place the chrome keeps for window controls at the top left, its end
//! side at the top right, over the page, as a GNOME header bar has them. The
//! shapes are the symbolic glyphs
//! GNOME and Plasma both draw, on a round hover fill.
//!
//! Without a title bar the window also has no frame to resize it by, so the
//! outermost few points of the window are the frame: the pointer turns into
//! a resize cursor there, and pressing hands the move to the compositor.

use egui::{Color32, Id, Order, Pos2, Rect, Sense, Stroke, pos2, vec2};
use winit::window::{ResizeDirection, Window};

use crate::freedesktop::{self, Button};
use crate::l10n::text as tr;
use crate::theme::Palette;

/// Each button's square, and the space between two.
const SIZE: f32 = 24.0;
const GAP: f32 = 6.0;
/// Where the row starts: the same inset the Mac's traffic lights take.
const INSET: Pos2 = pos2(12.0, 11.0);
/// How far in from the window's edge the resize frame reaches, in points.
const FRAME: f32 = 6.0;

/// The buttons the desktop's layout puts at the start of the title bar, and
/// those it puts at the end, each in its order.
pub fn buttons() -> (Vec<Button>, Vec<Button>) {
    freedesktop::look().buttons
}

/// The rectangle a row of `count` buttons takes, in points: the start side's
/// at the top left, the end side's at the top right of a window
/// `window_width` points wide. `None` when there are none to draw, or the
/// window is fullscreen.
pub fn rect(window: &Window, count: usize, end: bool, window_width: f32) -> Option<Rect> {
    if count == 0 || window.fullscreen().is_some() {
        return None;
    }
    let width = count as f32 * SIZE + (count - 1) as f32 * GAP;
    let left = if end {
        window_width - INSET.x - width
    } else {
        INSET.x
    };
    Some(Rect::from_min_size(pos2(left, INSET.y), vec2(width, SIZE)))
}

/// Draw a row of buttons over everything else and do what a pressed one
/// asks.
#[allow(clippy::too_many_arguments)]
pub fn show(
    ctx: &egui::Context,
    window: &Window,
    buttons: &[Button],
    rect: Rect,
    palette: &Palette,
    opacity: f32,
    quit: &std::cell::Cell<bool>,
) {
    // Faded out over a page, and out of the way of it while they are.
    if opacity <= 0.01 || buttons.is_empty() {
        return;
    }
    let maximized = window.is_maximized();
    let plasma = std::env::var("XDG_CURRENT_DESKTOP").is_ok_and(|desktop| desktop.contains("KDE"));
    let mut pressed = None;
    egui::Area::new(Id::unique(("heion_window_buttons", buttons[0] as u8)))
        .order(Order::Foreground)
        .fixed_pos(rect.min)
        .show(ctx, |ui| {
            ui.set_opacity(opacity);
            for (index, button) in buttons.iter().enumerate() {
                let square = Rect::from_min_size(
                    rect.min + vec2(index as f32 * (SIZE + GAP), 0.0),
                    vec2(SIZE, SIZE),
                );
                let label = match button {
                    Button::Minimize => tr("window-minimize"),
                    Button::Maximize if maximized => tr("window-restore"),
                    Button::Maximize => tr("window-maximize"),
                    Button::Close => tr("window-close"),
                };
                let response = ui
                    .interact(
                        square,
                        Id::unique(("heion_window_button", *button as u8)),
                        Sense::click(),
                    )
                    .on_hover_text(label);
                response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label));
                let hover = ui
                    .ctx()
                    .animate_bool_with_time(response.id, response.hovered(), 0.12);
                let held = response.is_pointer_button_down_on();
                // Plasma's Breeze reddens its close button; GNOME greys every
                // button alike.
                let danger = plasma && *button == Button::Close;
                let base = if danger {
                    palette.danger
                } else {
                    palette.surface_hover
                };
                let fill = if held {
                    base.gamma_multiply(1.0)
                } else {
                    base.gamma_multiply(0.55 + 0.45 * hover)
                };
                let painter = ui.painter();
                painter.circle_filled(square.center(), SIZE * 0.5, fill);
                let ink = if danger && hover > 0.5 {
                    Color32::WHITE
                } else {
                    palette.text
                };
                glyph(painter, square.shrink(7.5), *button, maximized, ink);
                if response.clicked() {
                    pressed = Some(*button);
                }
            }
        });
    match pressed {
        Some(Button::Minimize) => window.set_minimized(true),
        Some(Button::Maximize) => window.set_maximized(!maximized),
        // The way Quit leaves, so the session is saved the one way.
        Some(Button::Close) => {
            quit.set(true);
            window.request_redraw();
        },
        None => {},
    }
}

/// The symbolic glyph for a button, drawn in hairlines.
fn glyph(painter: &egui::Painter, area: Rect, button: Button, maximized: bool, ink: Color32) {
    let stroke = Stroke::new(1.3, ink);
    match button {
        Button::Minimize => {
            let y = area.center().y + 1.0;
            painter.line_segment([pos2(area.left(), y), pos2(area.right(), y)], stroke);
        },
        Button::Maximize if maximized => {
            let back = Rect::from_min_max(area.min + vec2(2.5, 0.0), area.max - vec2(0.0, 2.5));
            let front = Rect::from_min_max(area.min + vec2(0.0, 2.5), area.max - vec2(2.5, 0.0));
            painter.line_segment([back.left_top(), back.right_top()], stroke);
            painter.line_segment([back.right_top(), back.right_bottom()], stroke);
            painter.rect_stroke(front, 1.5, stroke, egui::StrokeKind::Middle);
        },
        Button::Maximize => {
            painter.rect_stroke(area, 1.5, stroke, egui::StrokeKind::Middle);
        },
        Button::Close => {
            painter.line_segment([area.left_top(), area.right_bottom()], stroke);
            painter.line_segment([area.right_top(), area.left_bottom()], stroke);
        },
    }
}

/// Which way the window would be resized from `point`, in physical pixels,
/// or `None` away from the edges and whenever the window cannot be resized
/// by hand.
pub fn edge(window: &Window, point: winit::dpi::PhysicalPosition<f64>) -> Option<ResizeDirection> {
    if window.is_maximized() || window.fullscreen().is_some() || !window.is_resizable() {
        return None;
    }
    let size = window.inner_size();
    let frame = FRAME as f64 * window.scale_factor();
    // The corners reach further along each side, so they are easy to catch.
    let corner = frame * 3.0;
    let (x, y) = (point.x, point.y);
    let (width, height) = (f64::from(size.width), f64::from(size.height));
    let left = x < frame;
    let right = x >= width - frame;
    let top = y < frame;
    let bottom = y >= height - frame;
    let near_left = x < corner;
    let near_right = x >= width - corner;
    let near_top = y < corner;
    let near_bottom = y >= height - corner;
    use ResizeDirection::{East, North, NorthEast, NorthWest, South, SouthEast, SouthWest, West};
    Some(match () {
        () if (top && near_left) || (left && near_top) => NorthWest,
        () if (top && near_right) || (right && near_top) => NorthEast,
        () if (bottom && near_left) || (left && near_bottom) => SouthWest,
        () if (bottom && near_right) || (right && near_bottom) => SouthEast,
        () if top => North,
        () if bottom => South,
        () if left => West,
        () if right => East,
        () => return None,
    })
}

/// The cursor for resizing that way.
pub fn cursor(direction: ResizeDirection) -> winit::window::CursorIcon {
    use winit::window::CursorIcon;
    match direction {
        ResizeDirection::North => CursorIcon::NResize,
        ResizeDirection::South => CursorIcon::SResize,
        ResizeDirection::East => CursorIcon::EResize,
        ResizeDirection::West => CursorIcon::WResize,
        ResizeDirection::NorthEast => CursorIcon::NeResize,
        ResizeDirection::NorthWest => CursorIcon::NwResize,
        ResizeDirection::SouthEast => CursorIcon::SeResize,
        ResizeDirection::SouthWest => CursorIcon::SwResize,
    }
}
