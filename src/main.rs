//! Heion: a browser on the Servo engine, with one frontend per platform
//! family, chosen by Cargo features from one tree and one engine.
//!
//! - `chrome` (default): egui chrome around an in-process Servo, on a winit
//!   window. What the macOS and Windows builds ship. See `chrome.rs`.
//! - `linux-gtk`: the native Linux frontend, GTK 4 with libadwaita, driving
//!   the same engine through servo-gtk's runner. See `linux/` and
//!   docs/LINUX_NATIVE.md.

// A release build on Windows is a GUI application: without this it is a
// console one, and launching the browser leaves a terminal window sitting
// behind it. Debug builds keep the console, which is where the logs go.
#![cfg_attr(
    all(target_os = "windows", not(debug_assertions)),
    windows_subsystem = "windows"
)]

// surfman's `declare_surfman!()`, written out rather than invoked: the macro
// emits a bare `#[no_mangle]`, which edition 2024 rejects. Exporting the two
// symbols is how an application tells the NVIDIA and AMD drivers it wants
// the discrete GPU rather than the integrated one; without them the browser
// can end up compositing on the chip meant for spreadsheets, and surfman says
// so on the way past.
#[cfg(target_os = "windows")]
mod discrete_gpu {
    #[unsafe(link_section = ".drectve")]
    #[unsafe(no_mangle)]
    pub static _SURFMAN_LINK_ARGS: [u8; 74] =
        *b" /export:NvOptimusEnablement /export:AmdPowerXpressRequestHighPerformance ";
    #[unsafe(no_mangle)]
    pub static mut NvOptimusEnablement: i32 = 1;
    #[unsafe(no_mangle)]
    pub static mut AmdPowerXpressRequestHighPerformance: i32 = 1;
}

#[cfg(feature = "chrome")]
mod app;
#[cfg(feature = "chrome")]
mod backdrop;
#[cfg(feature = "chrome")]
mod bookmarks;
#[cfg(feature = "chrome")]
mod browsing_data;
#[cfg(feature = "chrome")]
mod compositor;
#[cfg(feature = "chrome")]
mod controls;
#[cfg(feature = "chrome")]
mod dashboard;
#[cfg(all(feature = "chrome", target_os = "macos"))]
mod display_link;
#[cfg(feature = "chrome")]
mod dot_grid;
#[cfg(feature = "chrome")]
mod downloads;
#[cfg(feature = "chrome")]
mod favicons;
// The engine-independent half of the browser, in its own crate so that clippy
// and the tests can run on a pull request without compiling Servo first.
// Re-exported at the root rather than referred to by its own name, so every
// `crate::theme::…` in the tree carries on resolving and nothing had to move.
pub use heion_core::{gestures, glass, grid, l10n, net, newtab_widgets, store, theme};
// Stays here rather than in the core crate: it reads the window's live GL
// context, which is the half of the browser the core crate exists to avoid.
#[cfg(feature = "chrome")]
mod gpu;
#[cfg(feature = "chrome")]
mod icons;
#[cfg(feature = "chrome")]
mod keyboard;
mod library;
#[cfg(all(feature = "chrome", target_os = "macos"))]
mod macos_appearance;
#[cfg(all(feature = "chrome", target_os = "macos"))]
mod macos_location;
#[cfg(all(feature = "chrome", target_os = "macos"))]
mod macos_open;
#[cfg(all(feature = "chrome", all(target_os = "macos", target_arch = "aarch64")))]
mod macos_sheet;
#[cfg(feature = "chrome")]
mod morphicons;
#[cfg(feature = "chrome")]
mod newtab;
#[cfg(feature = "chrome")]
mod newtab_custom;
#[cfg(feature = "chrome")]
mod newtab_wallpaper;
#[cfg(feature = "chrome")]
mod notifications;
#[cfg(feature = "chrome")]
mod overlay_glass;
#[cfg(feature = "chrome")]
mod passwords;
#[cfg(feature = "chrome")]
mod phosphor;
mod profiles;
#[cfg(feature = "chrome")]
mod reset;
#[cfg(feature = "chrome")]
mod transition;
#[cfg(feature = "chrome")]
mod trouble;
#[cfg(feature = "chrome")]
mod updates;
#[cfg(all(feature = "chrome", all(target_os = "macos", target_arch = "aarch64")))]
mod widget_composer;
#[cfg(feature = "chrome")]
mod widget_photo;
// macOS has its own paths inline, using the AppKit bindings it already has.
#[cfg(all(feature = "chrome", not(target_os = "macos")))]
mod platform;
#[cfg(feature = "chrome")]
mod process_memory;
#[cfg(feature = "chrome")]
mod settings;
#[cfg(feature = "chrome")]
mod shot;
#[cfg(feature = "chrome")]
mod site_security;
#[cfg(feature = "chrome")]
mod state;
#[cfg(feature = "chrome")]
mod ui;
#[cfg(all(feature = "chrome", target_os = "macos"))]
mod vibrancy;
#[cfg(feature = "chrome")]
mod widgets;

#[cfg(feature = "chrome")]
mod chrome;
#[cfg(feature = "chrome")]
pub(crate) use chrome::WakerEvent;
#[cfg(feature = "linux-gtk")]
mod linux;

#[cfg(not(any(feature = "chrome", feature = "linux-gtk")))]
compile_error!("Heion needs a frontend: enable `chrome` or `linux-gtk`.");

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // The native Linux frontend runs the engine in a child process, which is
    // this same executable started with a marker argument. It has to be
    // caught before anything else happens: the child must not open a window
    // or touch the profile.
    #[cfg(feature = "linux-gtk")]
    linux::run_engine_if_requested();

    rustls::crypto::aws_lc_rs::default_provider()
        .install_default()
        .expect("Failed to install crypto provider");

    #[cfg(feature = "linux-gtk")]
    if linux::frontend::gtk() {
        return linux::run();
    }

    #[cfg(feature = "chrome")]
    return chrome::run();

    #[cfg(not(feature = "chrome"))]
    unreachable!("a build without the egui chrome always runs GTK")
}
