//! The part of a screen that windows can use: the display without the menu
//! bar, the Dock, taskbars and panels. Pages read it as `screen.availWidth`
//! and `screen.availHeight`, and pop-ups and full-window pages size
//! themselves by it.
//!
//! - macOS: AppKit's visible frame for the window's screen.
//! - Windows: the work rectangle of the window's monitor.
//! - Linux on X11: the window manager's `_NET_WORKAREA` for the current
//!   desktop, clipped to the window's monitor.
//! - Linux on Wayland: no protocol tells a client the work area, so the
//!   whole screen stands in, as it does in Firefox and Chromium there.

// The rectangle helpers are Linux's; macOS and Windows use only some of them.
#![cfg_attr(
    any(target_os = "macos", target_os = "windows"),
    expect(dead_code, reason = "the rectangle helpers serve X11")
)]

use winit::monitor::MonitorHandle;
use winit::window::Window;

/// A rectangle in physical pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Rect {
    x: i64,
    y: i64,
    width: i64,
    height: i64,
}

impl Rect {
    fn of_monitor(monitor: &MonitorHandle) -> Self {
        let position = monitor.position();
        let size = monitor.size();
        Self {
            x: position.x.into(),
            y: position.y.into(),
            width: size.width.into(),
            height: size.height.into(),
        }
    }

    /// The overlap of two rectangles, or `None` when they do not overlap.
    fn intersection(self, other: Self) -> Option<Self> {
        let left = self.x.max(other.x);
        let top = self.y.max(other.y);
        let right = (self.x + self.width).min(other.x + other.width);
        let bottom = (self.y + self.height).min(other.y + other.height);
        (right > left && bottom > top).then_some(Self {
            x: left,
            y: top,
            width: right - left,
            height: bottom - top,
        })
    }

    fn size(self) -> Option<servo::DeviceIntSize> {
        Some(servo::DeviceIntSize::new(
            i32::try_from(self.width).ok()?,
            i32::try_from(self.height).ok()?,
        ))
    }
}

// Windows cascades new windows even when their requested size exceeds
// the desktop. Preserve its placement whenever the whole frame fits.
#[cfg(any(target_os = "windows", test))]
fn opening_frame(frame: Rect, work: Rect, margin: i64) -> Rect {
    if frame.intersection(work) == Some(frame) {
        return frame;
    }
    let width = frame.width.min((work.width - 2 * margin).max(1));
    let height = frame.height.min((work.height - 2 * margin).max(1));
    Rect {
        x: work.x + (work.width - width) / 2,
        y: work.y + (work.height - height) / 2,
        width,
        height,
    }
}

/// Keep the setup footer and caption buttons on screen before the first
/// paint. Work in physical pixels on the monitor Windows chose for us.
#[cfg(target_os = "windows")]
pub fn fit_opening_window(window: &Window) {
    use winit::dpi::{PhysicalPosition, PhysicalSize};

    let (Some(work), Ok(position)) = (windows::work_area(window), window.outer_position()) else {
        return;
    };
    let outer = window.outer_size();
    let frame = Rect {
        x: position.x.into(),
        y: position.y.into(),
        width: outer.width.into(),
        height: outer.height.into(),
    };
    let target = opening_frame(frame, work, (12. * window.scale_factor()).round() as i64);
    if target == frame {
        return;
    }
    let inner = window.inner_size();
    let width = target.width - (frame.width - i64::from(inner.width));
    let height = target.height - (frame.height - i64::from(inner.height));
    if target.width != frame.width || target.height != frame.height {
        let _ =
            window.request_inner_size(PhysicalSize::new(width.max(1) as u32, height.max(1) as u32));
    }
    window.set_outer_position(PhysicalPosition::new(target.x as i32, target.y as i32));
}

/// The usable size of the screen `window` is on, in device pixels, or
/// `None` when the platform cannot say and the whole screen should stand in.
pub fn available_size(window: &Window, monitor: &MonitorHandle) -> Option<servo::DeviceIntSize> {
    platform_available_size(window, monitor)
}

#[cfg(target_os = "macos")]
fn platform_available_size(
    window: &Window,
    _monitor: &MonitorHandle,
) -> Option<servo::DeviceIntSize> {
    let screen = crate::vibrancy::content_view(window)?.window()?.screen()?;
    let visible = screen.visibleFrame();
    let scale = screen.backingScaleFactor();
    Some(servo::DeviceIntSize::new(
        (visible.size.width * scale).round() as i32,
        (visible.size.height * scale).round() as i32,
    ))
}

#[cfg(target_os = "windows")]
fn platform_available_size(
    window: &Window,
    _monitor: &MonitorHandle,
) -> Option<servo::DeviceIntSize> {
    windows::work_area(window)?.size()
}

#[cfg(all(unix, not(target_os = "macos")))]
fn platform_available_size(
    window: &Window,
    monitor: &MonitorHandle,
) -> Option<servo::DeviceIntSize> {
    x11::work_area(window)?
        .intersection(Rect::of_monitor(monitor))?
        .size()
}

#[cfg(target_os = "windows")]
mod windows {
    use super::Rect;
    use winit::raw_window_handle::{HasWindowHandle as _, RawWindowHandle};
    use winit::window::Window;

    const MONITOR_DEFAULTTONEAREST: u32 = 2;

    #[repr(C)]
    #[derive(Default)]
    struct Win32Rect {
        left: i32,
        top: i32,
        right: i32,
        bottom: i32,
    }

    #[repr(C)]
    #[derive(Default)]
    struct MonitorInfo {
        size: u32,
        monitor: Win32Rect,
        work: Win32Rect,
        flags: u32,
    }

    #[link(name = "user32")]
    unsafe extern "system" {
        fn MonitorFromWindow(window: isize, flags: u32) -> isize;
        fn GetMonitorInfoW(monitor: isize, info: *mut MonitorInfo) -> i32;
    }

    /// The work rectangle of the monitor the window is mostly on: the
    /// monitor without the taskbar and docked app bars. Heion is per-monitor
    /// DPI aware, so it is in physical pixels.
    pub(super) fn work_area(window: &Window) -> Option<Rect> {
        let RawWindowHandle::Win32(handle) = window.window_handle().ok()?.as_raw() else {
            return None;
        };
        let mut info = MonitorInfo {
            size: size_of::<MonitorInfo>() as u32,
            ..MonitorInfo::default()
        };
        // SAFETY: the handle is this live window's own, and `info` is a
        // MONITORINFO with its size filled in, as the call requires.
        let found = unsafe {
            let monitor = MonitorFromWindow(handle.hwnd.get(), MONITOR_DEFAULTTONEAREST);
            monitor != 0 && GetMonitorInfoW(monitor, &mut info) != 0
        };
        found.then(|| Rect {
            x: info.work.left.into(),
            y: info.work.top.into(),
            width: i64::from(info.work.right) - i64::from(info.work.left),
            height: i64::from(info.work.bottom) - i64::from(info.work.top),
        })
    }
}

/// Pick the current desktop's rectangle out of `_NET_WORKAREA`, which holds
/// four numbers (x, y, width, height) for each desktop. A window manager
/// that keeps one rectangle for every desktop, or does not say which desktop
/// is current, gets the first.
fn desktop_work_area(values: &[u32], desktop: Option<u32>) -> Option<Rect> {
    let rect = |index: usize| {
        let numbers = values.get(index * 4..index * 4 + 4)?;
        Some(Rect {
            x: numbers[0].into(),
            y: numbers[1].into(),
            width: numbers[2].into(),
            height: numbers[3].into(),
        })
    };
    desktop
        .and_then(|desktop| rect(usize::try_from(desktop).ok()?))
        .or_else(|| rect(0))
        .filter(|rect| rect.width > 0 && rect.height > 0)
}

#[cfg(all(unix, not(target_os = "macos")))]
mod x11 {
    use super::{Rect, desktop_work_area};
    use std::sync::OnceLock;
    use winit::raw_window_handle::{HasDisplayHandle as _, RawDisplayHandle};
    use winit::window::Window;
    use x11rb::connection::Connection as _;
    use x11rb::protocol::xproto::{AtomEnum, ConnectionExt as _};
    use x11rb::rust_connection::RustConnection;

    /// A connection of Heion's own to the X server winit uses, opened the
    /// first time a page asks: winit keeps its connection to itself.
    struct Server {
        connection: RustConnection,
        root: u32,
        work_area: u32,
        current_desktop: u32,
    }

    fn server() -> Option<&'static Server> {
        static SERVER: OnceLock<Option<Server>> = OnceLock::new();
        SERVER
            .get_or_init(|| {
                let (connection, screen) = x11rb::connect(None).ok()?;
                let root = connection.setup().roots.get(screen)?.root;
                let atom = |name: &[u8]| {
                    Some(connection.intern_atom(false, name).ok()?.reply().ok()?.atom)
                };
                let work_area = atom(b"_NET_WORKAREA")?;
                let current_desktop = atom(b"_NET_CURRENT_DESKTOP")?;
                Some(Server {
                    connection,
                    root,
                    work_area,
                    current_desktop,
                })
            })
            .as_ref()
    }

    /// The window manager's work area for the current desktop, in root
    /// window coordinates. `None` on Wayland and under a window manager
    /// that does not publish one.
    pub(super) fn work_area(window: &Window) -> Option<Rect> {
        match window.display_handle().ok()?.as_raw() {
            RawDisplayHandle::Xlib(_) | RawDisplayHandle::Xcb(_) => {},
            _ => return None,
        }
        let server = server()?;
        let cardinals = |property: u32, length: u32| {
            let reply = server
                .connection
                .get_property(false, server.root, property, AtomEnum::CARDINAL, 0, length)
                .ok()?
                .reply()
                .ok()?;
            Some(reply.value32()?.collect::<Vec<u32>>())
        };
        let desktop =
            cardinals(server.current_desktop, 1).and_then(|values| values.first().copied());
        // Four numbers a desktop; 1024 desktops is more than any setup has.
        let values = cardinals(server.work_area, 4 * 1024)?;
        desktop_work_area(&values, desktop)
    }
}

#[cfg(test)]
mod tests {
    use super::{Rect, desktop_work_area};

    fn rect(x: i64, y: i64, width: i64, height: i64) -> Rect {
        Rect {
            x,
            y,
            width,
            height,
        }
    }

    #[test]
    fn opening_window_keeps_setup_and_caption_controls_on_the_desktop() {
        let desktop = rect(0, 0, 1024, 720);
        let large = rect(130, 130, 1200, 800);
        assert_eq!(
            super::opening_frame(large, desktop, 12),
            rect(12, 12, 1000, 696)
        );
        let roomy = rect(0, 0, 1920, 1040);
        assert_eq!(super::opening_frame(large, roomy, 12), large);
        let left = rect(-1920, 60, 1920, 1020);
        let scaled = rect(-1770, 180, 1800, 1200);
        assert_eq!(
            super::opening_frame(scaled, left, 18),
            rect(-1860, 78, 1800, 984)
        );
        let shifted = rect(180, 90, 900, 600);
        assert_eq!(
            super::opening_frame(shifted, desktop, 12),
            rect(62, 60, 900, 600)
        );
    }

    #[test]
    fn work_area_is_clipped_to_the_monitor() {
        // Two 1920x1080 monitors side by side, a 32-pixel panel along the
        // top of both: the window manager reports one area spanning both.
        let spanning = rect(0, 32, 3840, 1048);
        assert_eq!(
            spanning.intersection(rect(1920, 0, 1920, 1080)),
            Some(rect(1920, 32, 1920, 1048))
        );
        assert_eq!(
            rect(0, 0, 100, 100).intersection(rect(100, 0, 100, 100)),
            None
        );
    }

    #[test]
    fn work_area_follows_the_current_desktop() {
        let values = [0, 0, 1920, 1080, 0, 40, 1920, 1040];
        assert_eq!(
            desktop_work_area(&values, Some(1)),
            Some(rect(0, 40, 1920, 1040))
        );
        assert_eq!(
            desktop_work_area(&values, None),
            Some(rect(0, 0, 1920, 1080))
        );
        // One rectangle shared by every desktop.
        assert_eq!(
            desktop_work_area(&values[..4], Some(3)),
            Some(rect(0, 0, 1920, 1080))
        );
        assert_eq!(desktop_work_area(&[], Some(0)), None);
        assert_eq!(desktop_work_area(&[0, 0, 0, 0], None), None);
    }
}
