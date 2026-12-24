//! The window's own buttons and edges on Linux and Windows.
//!
//! Heion's sidebar runs to the top of the window, as it does on the Mac, so
//! the window has no title bar for the desktop to put its buttons in. Where
//! macOS lends its traffic lights, here Heion draws the buttons itself: the
//! ones the desktop's button layout asks for, in its order: its start side in
//! the place the chrome keeps for window controls at the top left, its end
//! side at the top right, as a GNOME header bar has them. The
//! shapes are the symbolic glyphs
//! GNOME and Plasma both draw, on a round hover fill.
//!
//! Windows has no button layout to ask for: minimise, maximise and close sit
//! flush in the top right corner, square, with close turning red under the
//! pointer, as every Windows 11 title bar has them.
//!
//! On both, a website starts below the row they stand in (`ui::WINDOW_ROW`),
//! so no button ever covers one.
//!
//! Without a title bar the window also has no frame to resize it by, so the
//! outermost few points of the window are the frame: the pointer turns into
//! a resize cursor there, and pressing hands the move to the compositor.

use egui::{Color32, Id, Order, Pos2, Rect, Sense, Stroke, Vec2, pos2, vec2};
use winit::window::{ResizeDirection, Window};

#[cfg(unix)]
use crate::freedesktop::{self, Button};
use crate::l10n::text as tr;
use crate::theme::Palette;
use crate::ui::WINDOW_ROW;

/// One of the window's buttons. On Linux it is the desktop's, from its
/// button layout.
#[cfg(windows)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Button {
    Minimize,
    Maximize,
    Close,
}

/// Each button's square, and the space between two.
#[cfg(unix)]
const SIZE: Vec2 = vec2(24.0, 24.0);
#[cfg(unix)]
const GAP: f32 = 6.0;
/// Where the row starts: in line with the sidebar's own buttons, and in the
/// middle of the window's top row.
#[cfg(unix)]
const INSET: Pos2 = pos2(12.0, 8.0);
/// Windows' caption buttons: wider than tall, touching each other and the
/// window's corner. As tall as the row, like those of a Windows 11 title bar
/// with controls in it, so their glyphs are level with the sidebar's buttons.
#[cfg(windows)]
const SIZE: Vec2 = vec2(46.0, WINDOW_ROW);
#[cfg(windows)]
const GAP: f32 = 0.0;
#[cfg(windows)]
const INSET: Pos2 = pos2(0.0, 0.0);
const _: () = assert!(
    2.0 * INSET.y + SIZE.y == WINDOW_ROW,
    "the buttons stand in the middle of their row"
);
/// Windows 11's close button red, under the pointer and pressed.
#[cfg(windows)]
const CLOSE_RED: Color32 = Color32::from_rgb(0xC4, 0x2B, 0x1C);
#[cfg(windows)]
const CLOSE_RED_PRESSED: Color32 = Color32::from_rgb(0xC8, 0x40, 0x31);
/// How far in from the window's edge the resize frame reaches, in points.
const FRAME: f32 = 6.0;

/// The buttons the desktop's layout puts at the start of the title bar, and
/// those it puts at the end, each in its order.
#[cfg(unix)]
pub fn buttons() -> (Vec<Button>, Vec<Button>) {
    freedesktop::look().buttons
}

/// Windows puts all three at the end, in the one order it has.
#[cfg(windows)]
pub fn buttons() -> (Vec<Button>, Vec<Button>) {
    (
        Vec::new(),
        vec![Button::Minimize, Button::Maximize, Button::Close],
    )
}

/// The rectangle a row of `count` buttons takes, in points: the start side's
/// at the top left, the end side's at the top right of a window
/// `window_width` points wide. `None` when there are none to draw, or the
/// window is fullscreen.
pub fn rect(window: &Window, count: usize, end: bool, window_width: f32) -> Option<Rect> {
    if count == 0 || window.fullscreen().is_some() {
        return None;
    }
    let width = count as f32 * SIZE.x + (count - 1) as f32 * GAP;
    let left = if end {
        window_width - INSET.x - width
    } else {
        INSET.x
    };
    Some(Rect::from_min_size(
        pos2(left, INSET.y),
        vec2(width, SIZE.y),
    ))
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
    #[cfg(unix)]
    let plasma = std::env::var("XDG_CURRENT_DESKTOP").is_ok_and(|desktop| desktop.contains("KDE"));
    let mut pressed = None;
    egui::Area::new(Id::unique(("heion_window_buttons", buttons[0] as u8)))
        .order(Order::Foreground)
        .fixed_pos(rect.min)
        // Exactly the buttons' rectangle. Left to itself an area that lays
        // nothing out takes egui's default size, 600 points wide, and is then
        // pushed back onto the screen: over the right half of the window's
        // top, where it took the page's clicks and the window's drags.
        .default_size(rect.size())
        .constrain(false)
        .show(ctx, |ui| {
            ui.set_max_size(rect.size());
            // The buttons only `interact`, which takes no room, so without
            // this the area is empty: `layer_id_at` then finds nothing over
            // the page under them, and every press goes to the page instead.
            ui.expand_to_include_rect(rect);
            ui.set_opacity(opacity);
            for (index, button) in buttons.iter().enumerate() {
                let square =
                    Rect::from_min_size(rect.min + vec2(index as f32 * (SIZE.x + GAP), 0.0), SIZE);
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
                #[cfg(unix)]
                let (painter, ink, area) = {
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
                    painter.circle_filled(square.center(), SIZE.x * 0.5, fill);
                    let ink = if danger && hover > 0.5 {
                        Color32::WHITE
                    } else {
                        palette.text
                    };
                    (painter, ink, square.shrink(7.5))
                };
                #[cfg(windows)]
                let (painter, ink, area) = {
                    let close = *button == Button::Close;
                    let fill = match (close, held) {
                        (true, true) => CLOSE_RED_PRESSED,
                        (true, false) => CLOSE_RED.gamma_multiply(hover),
                        (false, true) => palette.surface_hover,
                        (false, false) => palette.surface_hover.gamma_multiply(hover),
                    };
                    let painter = ui.painter();
                    painter.rect_filled(square, 0.0, fill);
                    let ink = if close && (hover > 0.5 || held) {
                        Color32::WHITE
                    } else {
                        palette.text
                    };
                    // Windows' glyphs are ten pixels across, centred.
                    (
                        painter,
                        ink,
                        Rect::from_center_size(square.center(), vec2(10.0, 10.0)),
                    )
                };
                glyph(painter, area, *button, maximized, ink);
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
