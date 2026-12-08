//! Mica or Acrylic behind the window on Windows 11: Phase 0 of
//! `docs/WINDOWS-MATERIALS.md`, behind `HEION_MICA=1` until it is proven.
//! They stand where the Mac's materials do: Mica for Frosted, Acrylic for
//! Liquid Glass, and Settings › Sidebar & Window chooses between them as it
//! chooses Frosted or Liquid Glass on the Mac.
//!
//! Two things have to hold for the Desktop Window Manager's backdrop to show
//! through Heion's transparent pixels:
//!
//! * ANGLE presents through DirectComposition, with a premultiplied-alpha swap
//!   chain. surfman asks for that when `SURFMAN_ANGLE_DIRECT_COMPOSITION` is
//!   set (`patches/surfman`), and falls back to an opaque surface otherwise.
//! * The frame is extended over the whole client area, so the system backdrop
//!   covers it on a window without a title bar.
//!
//! The window keeps its redirection bitmap. Without one
//! (`WS_EX_NOREDIRECTIONBITMAP`) nothing Heion draws reached the screen in a
//! Windows 11 VM, with DirectComposition or without: only the backdrop
//! showed. With it, the composition visual is drawn over the bitmap and the
//! backdrop shows through the chrome.

#![cfg(target_os = "windows")]

use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
use winit::window::{Window, WindowAttributes};

/// Whether this run was asked to try Mica.
pub fn requested() -> bool {
    std::env::var_os("HEION_MICA").is_some()
}

/// Ask surfman for a DirectComposition surface. Call first in `main`.
pub fn prepare() {
    if requested() {
        // SAFETY: called at the top of `main`, before any other thread starts,
        // so nothing can be reading the environment at the same time.
        unsafe { std::env::set_var("SURFMAN_ANGLE_DIRECT_COMPOSITION", "1") };
    }
}

/// The window attributes Mica needs, when it was asked for.
pub fn window_attributes(attributes: WindowAttributes) -> WindowAttributes {
    use winit::platform::windows::{BackdropType, WindowAttributesExtWindows};

    if !requested() {
        return attributes;
    }
    attributes.with_system_backdrop(BackdropType::MainWindow)
}

/// Give the window the backdrop the Mac would have behind it, in Windows'
/// materials: none for Solid, Mica where the Mac is frosted, and for Liquid
/// Glass whichever the sidebar switch asks for, Mica for Frosted and Acrylic
/// for Liquid Glass. Cheap to call every frame; DWM is only told when the
/// choice changes.
pub fn apply(
    window: &Window,
    translucency: crate::theme::Translucency,
    material: crate::settings::SidebarMaterial,
) {
    use crate::theme::Translucency;
    use std::sync::atomic::{AtomicU8, Ordering};
    use winit::platform::windows::{BackdropType, WindowExtWindows};

    static APPLIED: AtomicU8 = AtomicU8::new(u8::MAX);
    let wanted = match translucency {
        Translucency::Solid => BackdropType::None,
        Translucency::Frosted => BackdropType::MainWindow,
        Translucency::LiquidGlass if material.is_glass() => BackdropType::TransientWindow,
        Translucency::LiquidGlass => BackdropType::MainWindow,
    };
    if APPLIED.swap(wanted as u8, Ordering::Relaxed) == wanted as u8 {
        return;
    }
    window.set_system_backdrop(wanted);
}

#[repr(C)]
struct Margins {
    left: i32,
    right: i32,
    top: i32,
    bottom: i32,
}

#[link(name = "dwmapi")]
unsafe extern "system" {
    fn DwmExtendFrameIntoClientArea(window: isize, margins: *const Margins) -> i32;
}

/// Extend the frame over the client area so the backdrop covers it. True when
/// the window now has a backdrop to show through its transparent pixels.
pub fn install(window: &Window) -> bool {
    if !requested() {
        return false;
    }
    let Ok(handle) = window.window_handle() else {
        return false;
    };
    let RawWindowHandle::Win32(handle) = handle.as_raw() else {
        return false;
    };
    // -1 on every side: "sheet of glass", the whole client area.
    let margins = Margins {
        left: -1,
        right: -1,
        top: -1,
        bottom: -1,
    };
    // SAFETY: the handle is this live window's own, and `margins` outlives
    // the call.
    let result = unsafe { DwmExtendFrameIntoClientArea(handle.hwnd.get(), &margins) };
    if result < 0 {
        log::warn!("could not extend the frame for Mica: HRESULT {result:#x}");
        return false;
    }
    log::info!("Mica requested: the window is drawn with a system backdrop");
    true
}
