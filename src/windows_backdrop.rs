//! Mica or Acrylic behind the window on Windows 11: Phase 0 of
//! `docs/WINDOWS-MATERIALS.md`. On by default from Windows 11 22H2, the
//! first release with these backdrops; `HEION_MICA=0` turns it off.
//! They stand where the Mac's materials do: Mica for Frosted, Acrylic for
//! Liquid Glass, and Settings › Appearance chooses between them as it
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

/// Whether this run draws Mica or Acrylic behind the window: from Windows 11
/// 22H2 (build 22621) on, unless `HEION_MICA=0` says not to. Earlier
/// Windows has no system backdrop to show, and a transparent window there
/// would show the desktop itself through the chrome.
pub fn requested() -> bool {
    static REQUESTED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *REQUESTED.get_or_init(|| match std::env::var("HEION_MICA") {
        Ok(value) if value == "0" => false,
        Ok(_) => true,
        Err(_) => windows_build() >= FIRST_BACKDROP_BUILD,
    })
}

/// Windows 11 22H2, which brought `DWMWA_SYSTEMBACKDROP_TYPE`.
const FIRST_BACKDROP_BUILD: u32 = 22621;

/// The running Windows' build number, 0 if it cannot be read. Asked of
/// `RtlGetVersion`, which answers truthfully where `GetVersionEx` answers
/// what the manifest claims.
fn windows_build() -> u32 {
    #[repr(C)]
    struct OsVersionInfo {
        size: u32,
        major: u32,
        minor: u32,
        build: u32,
        platform: u32,
        service_pack: [u16; 128],
    }
    #[link(name = "ntdll")]
    unsafe extern "system" {
        fn RtlGetVersion(info: *mut OsVersionInfo) -> i32;
    }
    let mut info = OsVersionInfo {
        size: std::mem::size_of::<OsVersionInfo>() as u32,
        major: 0,
        minor: 0,
        build: 0,
        platform: 0,
        service_pack: [0; 128],
    };
    // SAFETY: `info` is a valid OSVERSIONINFOW with its size filled in.
    if unsafe { RtlGetVersion(&mut info) } == 0 {
        info.build
    } else {
        0
    }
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
) -> bool {
    use crate::theme::Translucency;
    use std::sync::atomic::{AtomicU8, Ordering};
    use winit::platform::windows::BackdropType;

    static APPLIED: AtomicU8 = AtomicU8::new(u8::MAX);
    let wanted = match translucency {
        Translucency::Solid => BackdropType::None,
        Translucency::Frosted => BackdropType::MainWindow,
        Translucency::LiquidGlass if material.is_glass() => BackdropType::TransientWindow,
        Translucency::LiquidGlass => BackdropType::MainWindow,
    };
    hide_system_caption_buttons(window);
    if APPLIED.load(Ordering::Relaxed) == wanted as u8 {
        return true;
    }
    let Some(hwnd) = hwnd(window) else {
        return false;
    };
    // winit's setter discards the HRESULT. If the compositor rejects the
    // requested material, keep the page readable with an opaque window.
    const DWMWA_SYSTEMBACKDROP_TYPE: u32 = 38;
    let value = wanted as i32;
    // SAFETY: hwnd belongs to this window and the attribute takes one i32.
    let result = unsafe {
        DwmSetWindowAttribute(
            hwnd,
            DWMWA_SYSTEMBACKDROP_TYPE,
            &value,
            std::mem::size_of_val(&value) as u32,
        )
    };
    if result < 0 {
        log::warn!("DWM rejected {wanted:?}: HRESULT {result:#x}");
        return false;
    }
    APPLIED.store(wanted as u8, Ordering::Relaxed);
    true
}

const GWL_STYLE: i32 = -16;
const WS_SYSMENU: isize = 0x0008_0000;
const SWP_NOSIZE: u32 = 0x0001;
const SWP_NOMOVE: u32 = 0x0002;
const SWP_NOZORDER: u32 = 0x0004;
const SWP_NOACTIVATE: u32 = 0x0010;
const SWP_FRAMECHANGED: u32 = 0x0020;

#[link(name = "user32")]
unsafe extern "system" {
    fn RemovePropA(window: isize, name: *const std::ffi::c_char) -> isize;
    fn SystemParametersInfoW(
        action: u32,
        param: u32,
        value: *mut std::ffi::c_void,
        flags: u32,
    ) -> i32;
    fn GetWindowLongPtrW(window: isize, index: i32) -> isize;
    fn SetWindowLongPtrW(window: isize, index: i32, value: isize) -> isize;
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

/// Windows' Animation effects switch, independent of the window material
/// and available even on releases without Mica.
pub fn reduced_motion() -> bool {
    const SPI_GETCLIENTAREAANIMATION: u32 = 0x1042;
    let mut enabled = 1_i32;
    // SAFETY: this read-only action writes one Win32 BOOL into `enabled`.
    let ok = unsafe {
        SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, (&raw mut enabled).cast(), 0)
    };
    ok != 0 && enabled == 0
}

/// Keep the system menu style off the window.
///
/// With the frame extended over the whole window, the Desktop Window Manager
/// draws the caption buttons of any window with a system menu into it, under
/// Heion's transparent chrome: two sets in the corner, a few pixels apart.
/// winit sets the style back whenever it restyles the window (on maximising,
/// say), so this checks every frame and only touches the window when the
/// style has come back. Alt+F4 and the window menu do not need it: Heion
/// handles the one, and the other is fetched with `GetSystemMenu`.
fn hide_system_caption_buttons(window: &Window) {
    let Some(hwnd) = hwnd(window) else {
        return;
    };
    // SAFETY: the handle is this live window's own.
    unsafe {
        let style = GetWindowLongPtrW(hwnd, GWL_STYLE);
        if style & WS_SYSMENU == 0 {
            return;
        }
        SetWindowLongPtrW(hwnd, GWL_STYLE, style & !WS_SYSMENU);
        SetWindowPos(
            hwnd,
            0,
            0,
            0,
            0,
            0,
            SWP_NOSIZE | SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED,
        );
    }
}

fn hwnd(window: &Window) -> Option<isize> {
    let handle = window.window_handle().ok()?;
    match handle.as_raw() {
        RawWindowHandle::Win32(handle) => Some(handle.hwnd.get()),
        _ => None,
    }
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
    fn DwmSetWindowAttribute(window: isize, attribute: u32, data: *const i32, size: u32) -> i32;
    fn DwmExtendFrameIntoClientArea(window: isize, margins: *const Margins) -> i32;
}

/// Extend the frame over the client area so the backdrop covers it. True when
/// the window now has a backdrop to show through its transparent pixels.
pub fn install(window: &Window) -> bool {
    if !requested() {
        return false;
    }
    let Some(hwnd) = hwnd(window) else {
        return false;
    };
    // The marker is set only when ANGLE accepted DirectComposition.
    // SAFETY: the live HWND and terminated name match the surfman patch.
    if unsafe { RemovePropA(hwnd, c"Surfman.DirectComposition".as_ptr()) } != hwnd {
        log::warn!("No DirectComposition surface, using opaque window chrome");
        return false;
    }
    // -1 on every side: "sheet of glass", the whole client area.
    let margins = Margins {
        left: -1,
        right: -1,
        top: -1,
        bottom: -1,
    };
    // SAFETY: the handle is this live window's own, and `margins` outlives
    // the call.
    let result = unsafe { DwmExtendFrameIntoClientArea(hwnd, &margins) };
    if result < 0 {
        log::warn!("could not extend the frame for Mica: HRESULT {result:#x}");
        return false;
    }
    log::info!("Mica requested: the window is drawn with a system backdrop");
    true
}
