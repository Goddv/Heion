//! Moving and resizing the window by hand on Windows.
//!
//! winit hands both to the system by posting it a press on a title bar the
//! window does not have, and notes that a drag is under way until the system
//! says its move loop has ended. A press handed over once the button is
//! already up starts no loop, so nothing ends it: the note stays, and winit
//! ignores every drag after that one until Heion is started again. All it
//! takes is a click at the window's top that is over before the frame that
//! answers it has been drawn.
//!
//! So a drag is only handed over while the button is down, and the one that
//! still slips through, let go of between the asking and the system's answer,
//! is ended here.

#![cfg(target_os = "windows")]

use std::sync::atomic::{AtomicBool, Ordering};

use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
use winit::window::{ResizeDirection, Window};

const SM_SWAPBUTTON: i32 = 23;
const VK_LBUTTON: i32 = 0x01;
const VK_RBUTTON: i32 = 0x02;
const WM_EXITSIZEMOVE: u32 = 0x0232;
const SWP_NOSIZE: u32 = 0x0001;
const SWP_NOZORDER: u32 = 0x0004;
const SWP_NOACTIVATE: u32 = 0x0010;

#[link(name = "user32")]
unsafe extern "system" {
    fn GetAsyncKeyState(key: i32) -> i16;
    fn GetSystemMetrics(index: i32) -> i32;
    fn SendMessageW(window: isize, message: u32, wparam: usize, lparam: isize) -> isize;
    fn SetWindowPos(
        window: isize,
        after: isize,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
        flags: u32,
    ) -> i32;
}

/// A frame that takes longer than this holds the window back while it moves.
/// Presenting waits for the display, so on a quick one a frame is about 17 ms.
pub const SLOW_FRAME: std::time::Duration = std::time::Duration::from_millis(25);

/// Whether a drag was handed over that has not been seen to end.
static HANDED_OVER: AtomicBool = AtomicBool::new(false);
/// Whether that drag moves the window, rather than resizing it.
static MOVING: AtomicBool = AtomicBool::new(false);

/// Let the pointer move the window until its button is let go. It has already
/// gone `ahead` by so many pixels since it took hold, which the window makes
/// up for first, so what was pressed is under the pointer again.
pub fn move_window(window: &Window, ahead: (i32, i32)) {
    if button_is_down() {
        HANDED_OVER.store(true, Ordering::Relaxed);
        MOVING.store(true, Ordering::Relaxed);
        // A maximised window is put under the pointer by the system.
        if ahead != (0, 0) && !window.is_maximized() {
            shift(window, ahead);
        }
        let _ = window.drag_window();
    }
}

/// Whether the pointer has hold of the window to move it.
pub fn is_moving() -> bool {
    MOVING.load(Ordering::Relaxed)
}

/// Let the pointer resize the window that way until its button is let go.
pub fn resize_window(window: &Window, direction: ResizeDirection) {
    if button_is_down() {
        HANDED_OVER.store(true, Ordering::Relaxed);
        MOVING.store(false, Ordering::Relaxed);
        let _ = window.drag_resize_window(direction);
    }
}

/// Call whenever the event loop has run dry. The system's move loop runs
/// inside the event loop, so a drag that is still marked here with the button
/// up is over, whether or not it ever began. Telling winit so again does
/// nothing. Returns whether a drag ended.
pub fn settle(window: &Window) -> bool {
    if !HANDED_OVER.load(Ordering::Relaxed) || button_is_down() {
        return false;
    }
    HANDED_OVER.store(false, Ordering::Relaxed);
    MOVING.store(false, Ordering::Relaxed);
    if let Some(hwnd) = hwnd(window) {
        // SAFETY: the handle is this live window's own, on its own thread,
        // and the message carries no pointers.
        unsafe { SendMessageW(hwnd, WM_EXITSIZEMOVE, 0, 0) };
    }
    true
}

/// Move the window by so many pixels, without drawing it again.
fn shift(window: &Window, (x, y): (i32, i32)) {
    let (Some(hwnd), Ok(at)) = (hwnd(window), window.outer_position()) else {
        return;
    };
    // SAFETY: the handle is this live window's own.
    unsafe {
        SetWindowPos(
            hwnd,
            0,
            at.x + x,
            at.y + y,
            0,
            0,
            SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
        );
    }
}

fn hwnd(window: &Window) -> Option<isize> {
    match window.window_handle().ok()?.as_raw() {
        RawWindowHandle::Win32(handle) => Some(handle.hwnd.get()),
        _ => None,
    }
}

/// Whether the primary button is held at this moment, rather than as of the
/// last event handled. `GetAsyncKeyState` names the buttons as they are on
/// the mouse, so it is the other one where they are swapped.
fn button_is_down() -> bool {
    // SAFETY: neither call takes a pointer or has a precondition.
    unsafe {
        let key = if GetSystemMetrics(SM_SWAPBUTTON) == 0 {
            VK_LBUTTON
        } else {
            VK_RBUTTON
        };
        GetAsyncKeyState(key) < 0
    }
}
