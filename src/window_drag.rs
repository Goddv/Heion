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

#[link(name = "user32")]
unsafe extern "system" {
    fn GetAsyncKeyState(key: i32) -> i16;
    fn GetSystemMetrics(index: i32) -> i32;
    fn SendMessageW(window: isize, message: u32, wparam: usize, lparam: isize) -> isize;
}

/// Whether a drag was handed over that has not been seen to end.
static HANDED_OVER: AtomicBool = AtomicBool::new(false);

/// Let the pointer move the window until its button is let go.
pub fn move_window(window: &Window) {
    if button_is_down() {
        HANDED_OVER.store(true, Ordering::Relaxed);
        let _ = window.drag_window();
    }
}

/// Let the pointer resize the window that way until its button is let go.
pub fn resize_window(window: &Window, direction: ResizeDirection) {
    if button_is_down() {
        HANDED_OVER.store(true, Ordering::Relaxed);
        let _ = window.drag_resize_window(direction);
    }
}

/// Call whenever the event loop has run dry. The system's move loop runs
/// inside the event loop, so a drag that is still marked here with the button
/// up is over, whether or not it ever began. Telling winit so again does
/// nothing.
pub fn settle(window: &Window) {
    if !HANDED_OVER.load(Ordering::Relaxed) || button_is_down() {
        return;
    }
    HANDED_OVER.store(false, Ordering::Relaxed);
    let Ok(handle) = window.window_handle() else {
        return;
    };
    if let RawWindowHandle::Win32(handle) = handle.as_raw() {
        // SAFETY: the handle is this live window's own, on its own thread,
        // and the message carries no pointers.
        unsafe { SendMessageW(handle.hwnd.get(), WM_EXITSIZEMOVE, 0, 0) };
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
