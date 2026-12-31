//! Heion: winit + Servo + egui chrome.
//!
//! Architecture (mirrors servoshell): one surfman GL context renders to the
//! window; Servo webviews render into an FBO-backed `OffscreenRenderingContext`
//! sized to the content rect, which an egui background paint-callback blits
//! under the chrome. Tabs are one live `WebView` each, switched via
//! show/focus + hide/blur.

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

#[cfg(target_os = "macos")]
mod aerial;
mod app;
mod backdrop;
mod blur;
mod bookmarks;
mod browsing_data;
mod compositor;
mod controls;
mod devtools;
#[cfg(target_os = "macos")]
mod display_link;
mod dot_grid;
mod downloads;
mod engines;
mod favicons;
mod find;
// The desktop's own services on Linux: portals, appearance, notifications.
#[cfg(all(unix, not(target_os = "macos")))]
mod freedesktop;
// The engine-independent half of the browser, in its own crate so that clippy
// and the tests can run on a pull request without compiling Servo first.
// Re-exported at the root rather than referred to by its own name, so every
// `crate::theme::…` in the tree carries on resolving and nothing had to move.
pub use heion_core::{gestures, glass, grid, l10n, net, newtab_widgets, rim, store, theme};
// Stays here rather than in the core crate: it reads the window's live GL
// context, which is the half of the browser the core crate exists to avoid.
mod gpu;
mod grain;
mod icons;
mod keyboard;
mod library;
#[cfg(target_os = "macos")]
mod macos_appearance;
#[cfg(target_os = "macos")]
mod macos_capture;
#[cfg(target_os = "macos")]
mod macos_drag;
#[cfg(target_os = "macos")]
mod macos_location;
#[cfg(target_os = "macos")]
mod macos_menu;
#[cfg(target_os = "macos")]
mod macos_open;
#[cfg(target_os = "macos")]
mod macos_share;
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
mod macos_sheet;
// The GStreamer a Linux package carries in lib/heion, found before the engine
// starts it.
#[cfg(all(target_os = "linux", feature = "media"))]
mod media;
mod morphicons;
mod newtab;
mod newtab_custom;
mod newtab_hero;
mod newtab_wallpaper;
mod notifications;
mod overlay_glass;
mod passwords;
mod phosphor;
mod pictures;
mod profiles;
mod pull_refresh;
mod quiet;
mod reset;
mod scene;
mod transition;
mod trouble;
mod updates;
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
mod widget_composer;
mod widget_photo;
#[cfg(not(target_os = "macos"))]
mod window_buttons;
#[cfg(target_os = "windows")]
mod window_drag;
#[cfg(all(unix, not(target_os = "macos")))]
mod window_shadow;
// macOS has its own paths inline, using the AppKit bindings it already has,
// and Linux asks its desktop through `freedesktop`.
mod actions;
mod blocking;
mod events;
mod extensions;
mod external_links;
#[cfg(target_os = "windows")]
mod platform;
mod process_memory;
mod protocol_handlers;
mod redraw;
mod settings;
mod shot;
mod site_compat;
mod site_permissions;
mod site_security;
mod site_zoom;
mod state;
mod system_notifications;
mod tab_previews;
mod ui;
#[cfg(target_os = "macos")]
mod vibrancy;
mod widgets;
#[cfg(target_os = "windows")]
mod windows_backdrop;
mod work_area;

use actions::*;
use redraw::*;

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::error::Error;
use std::rc::Rc;
use std::sync::{Arc, Mutex};

use egui::LayerId;
use egui_glow::{CallbackFn, EguiGlow};
use euclid::{Point2D, Rect, Scale};
use keyboard_types::ShortcutMatcher;
use servo::{
    ClipboardAction, DevicePixel, EventLoopWaker, InputEvent, Key, MouseButton as ServoMouseButton,
    MouseButtonAction, MouseButtonEvent, MouseLeftViewportEvent, MouseMoveEvent, NamedKey,
    RenderingContext, ServoBuilder, WebView, WebViewId, WheelDelta, WheelEvent, WheelMode,
    WindowRenderingContext,
};
use url::Url;
use winit::application::ApplicationHandler;
use winit::dpi::{LogicalSize, PhysicalPosition, PhysicalSize};
use winit::event::{ElementState, KeyEvent, MouseButton, MouseScrollDelta, WindowEvent};
use winit::event_loop::{ActiveEventLoop, EventLoop};
use winit::keyboard::ModifiersState;
use winit::raw_window_handle::{HasDisplayHandle, HasWindowHandle};
use winit::window::Window;

/// How long the chrome takes to cross from one theme to the other.
const THEME_FADE: std::time::Duration = std::time::Duration::from_millis(220);

/// The soonest egui has asked to be woken.
///
/// egui reports the delay it wants through a callback rather than through
/// `EguiGlow::run`, which destructures each `ViewportOutput { commands, .. }`
/// and drops `repaint_delay` on the floor. Without it the loop has no idea
/// whether egui wanted twenty milliseconds or twenty seconds.
///
/// The callback can be invoked from anywhere, so the answer lands here and the
/// event loop collects it after the pass. Requests accumulate by taking the
/// earliest: two cards asking for different delays both want to be served, and
/// the sooner of the two is the one that decides when to wake.
#[derive(Clone, Default)]
struct RepaintAt(Arc<Mutex<Option<std::time::Instant>>>);

impl RepaintAt {
    fn request(&self, delay: std::time::Duration) {
        // `Duration::MAX` is how egui says "nothing pending", and adding it to a
        // point in time would overflow. `checked_add` covers that and every
        // other absurd delay in one.
        let Some(deadline) = std::time::Instant::now().checked_add(delay) else {
            return;
        };
        let mut slot = self
            .0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        *slot = Some(slot.map_or(deadline, |at| at.min(deadline)));
    }

    fn take(&self) -> Option<std::time::Instant> {
        self.0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .take()
    }
}

/// Which side of the window owns the pointer between a press and its release.
#[derive(Clone, Copy, PartialEq, Eq)]
enum PointerOwner {
    Free,
    Chrome,
    Page,
}

use crate::app::AppState;
use crate::keyboard::{
    CMD_OR_ALT, CMD_OR_CONTROL, CMD_OR_CONTROL_SHIFT, keyboard_event_from_winit,
};
use crate::settings::{NewTabPage, Settings};
use crate::state::{BrowserState, TabId, TabKind};
use crate::theme::Palette;
use crate::ui::UiAction;

/// Servo's own user agent already claims Firefox 140, but carries a `Servo/x.y`
/// token and no `Gecko/20100101`. Enough sites match on exactly those to serve a
/// "browser not supported" page, so offer the plain Firefox string instead.
const COMPAT_USER_AGENT: &str =
    "Mozilla/5.0 (Macintosh; Intel Mac OS X 10.15; rv:140.0) Gecko/20100101 Firefox/140.0";

fn main() -> Result<(), Box<dyn Error>> {
    // The guest starts before Servo, profile migration and platform UI.
    if std::env::args_os()
        .nth(1)
        .is_some_and(|arg| arg == "--heion-webextension-host")
    {
        #[cfg(windows)]
        return Err("Use the dedicated extension host on Windows".into());
        #[cfg(not(windows))]
        return extensions::runtime::child().map_err(Into::into);
    }
    // Before any thread starts: it sets the environment GStreamer reads.
    #[cfg(all(target_os = "linux", feature = "media"))]
    media::use_bundled_gstreamer();
    // And the environment surfman reads to present with alpha, for Mica.
    #[cfg(target_os = "windows")]
    windows_backdrop::prepare();
    // An erase asked for in the last session happens before anything opens
    // the profile, and a profile saved before the rename moves to its current
    // folder before anything, the engine included, opens a file in it.
    reset::erase_if_scheduled();
    settings::adopt_legacy_profile();
    settings::adopt_moved_client_storage();

    rustls::crypto::aws_lc_rs::default_provider()
        .install_default()
        .expect("Failed to install crypto provider");

    let event_loop = EventLoop::with_user_event().build()?;
    #[cfg(target_os = "macos")]
    macos_open::install(event_loop.create_proxy());
    let mut app = App::Initial(Waker::new(&event_loop));
    Ok(event_loop.run_app(&mut app)?)
}

// `Running` is about two kilobytes and `Initial` is a pointer, which clippy
// reads as a reason to box. It is not one here: exactly one `App` exists, in
// `main`, and it changes variant once when the window appears. Boxing would buy
// nothing and put a dereference in front of every field the event loop touches.
#[expect(clippy::large_enum_variant)]
enum App {
    Initial(Waker),
    Running(RunningApp),
    /// After `exiting`: everything has been torn down while the event loop
    /// was still alive.
    Exited,
}

struct RunningApp {
    /// The profile a photo is being chosen or made for.
    photo_for: Option<String>,
    state: Rc<AppState>,
    egui_glow: EguiGlow,
    settings: Settings,
    /// Current OS appearance, driving ThemeMode::Auto.
    system_dark: bool,
    #[cfg(target_os = "macos")]
    _appearance_observer: Option<macos_appearance::AppearanceObserver>,
    #[cfg(any(target_os = "macos", target_os = "linux", target_os = "windows"))]
    updater: Option<updates::Updater>,
    update_snapshot: updates::Snapshot,
    /// A picture of the window, when one was asked for. Debug builds only.
    shot: Option<shot::Shot>,
    /// Which workspace the chrome is currently in.
    ///
    /// Cached rather than read where it is wanted: `target_palette` is called
    /// from inside the frame, where `AppState::browser` is already borrowed,
    /// and a second borrow there would be a panic rather than a colour.
    space_colour: egui::Color32,
    /// Favicon textures by tab, rebuilt when the engine reports changes.
    favicons: HashMap<TabId, favicons::LiveIcon>,
    saved_favicons: favicons::Store,
    wallpaper: pictures::State,
    photo_refresh: widget_photo::Refresh,
    #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
    widget_composer: widget_composer::Composer,
    /// Whether the settings page currently covers the content area.
    settings_open: bool,
    modifiers: ModifiersState,
    /// The modifiers the engine believes are held (see
    /// [`RunningApp::send_key_to_page`]).
    page_modifiers: keyboard_types::Modifiers,
    /// Last cursor position in window physical pixels.
    cursor: Option<PhysicalPosition<f64>>,
    /// The webview that last received a pointer move and may still show a hover.
    hovered_webview: Option<WebView>,
    /// The content rect left over after the chrome panels, in egui points.
    content_rect_points: egui::Rect,
    /// How far down from the page's top edge presses move the window rather
    /// than reach the page. Zero while the page is fullscreen.
    window_drag_band: f32,
    sidebar_overlay: Option<egui::Rect>,
    /// The saved-login list under a sign-in field, over the page: the
    /// chrome's, for the pointer.
    login_offer_rect: Option<egui::Rect>,
    sidebar_bounds: Option<egui::Rect>,
    /// The surface the page was painted on last frame, which is what the
    /// blurred copy every glass surface frosts against is a copy of. Not the
    /// card's own rectangle once the chrome floats over the page — see
    /// [`ui::UiOutput::page_rect`].
    page_rect_points: egui::Rect,
    /// A page-initiated dialog or menu is up.
    controls_open: bool,
    /// Accumulates scroll events into trackpad swipes.
    swipe: gestures::Recognizer,
    pull_refresh: Option<pull_refresh::Pending>,
    find: find::Find,
    /// Whichever side the pointer went down on keeps it until the button
    /// comes back up, wherever it has travelled to since.
    ///
    /// Without this a drag that crosses the boundary is handed to the other
    /// side halfway through and never finishes, because the release is
    /// delivered somewhere the press was not: a tab dragged out over the page
    /// loses its drop, and a control dragged off the page onto the sidebar is
    /// left stuck to the cursor.
    pointer_owner: PointerOwner,
    /// Throttles history writes: every visit marks the library dirty, and
    /// rewriting the file on each one would be a lot of churn for a browse.
    library_saved_at: std::time::Instant,
    /// Deadline for a deferred egui repaint (e.g. caret blink) — served via
    /// ControlFlow::WaitUntil instead of a max-FPS redraw loop.
    pending_repaint_at: Option<std::time::Instant>,
    /// When Heion started, and when background tabs were last checked for
    /// having gone long enough unseen to be put to sleep.
    launched_at: std::time::Instant,
    tabs_checked_at: std::time::Instant,
    /// Where egui leaves the delay it actually asked for. See `RepaintAt`.
    repaint_at: RepaintAt,
    animation_waker: Waker,
    animation_pending: bool,
    painted_webview: Option<WebViewId>,
    /// Pictures of pages for the tabs' hover cards.
    tab_previews: tab_previews::TabPreviews,
    /// In Split View: where the pane beside the active one is, in points,
    /// and its tab.
    split_other: Option<(egui::Rect, TabId)>,
    /// The webview last painted beside the active one, so a change of
    /// split repaints.
    split_painted: Option<WebViewId>,
    /// The page Quiet Mode is summarising, while the model writes.
    #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
    quiet_summarizing: Option<WebViewId>,
    /// Private GPU target. Only the completed composition is copied to the window.
    composition: Option<compositor::ColorTarget>,
    /// Area where page pointer motion also reveals the native traffic lights.
    controls_hover_rect: Option<egui::Rect>,
    /// How visible Heion's own window buttons are: they fade out over a page
    /// until the pointer comes near, as the Mac's traffic lights do.
    #[cfg(not(target_os = "macos"))]
    controls_opacity: Cell<f32>,
    /// The shadow under the window, on Wayland. See `window_shadow`.
    #[cfg(all(unix, not(target_os = "macos")))]
    window_shadow: Option<window_shadow::Shadow>,
    /// The window edge under the pointer, which a press would resize from.
    /// Linux only: the window has no frame of the desktop's to resize by.
    #[cfg(not(target_os = "macos"))]
    resize_edge: Option<winit::window::ResizeDirection>,
    /// Where the button went down on something that moves the window, in
    /// points, until the pointer has dragged it or let go.
    #[cfg(target_os = "windows")]
    title_press: Option<egui::Pos2>,
    /// How long the last frame took to draw and present.
    #[cfg(target_os = "windows")]
    frame_cost: std::time::Duration,
    /// What `apply_theme` was last run for. Reapplying the theme
    /// means restyling egui, retuning the window's appearance and the frosted
    /// material, and telling every webview its prefers-color-scheme changed —
    /// which makes the page relayout. Doing all that because someone toggled
    /// "outline around content", or on every frame of a slider drag, is what
    /// made the chrome jump.
    applied_theme: (
        theme::ThemeMode,
        theme::AccentColor,
        bool,
        theme::Translucency,
    ),
    /// The rest of the arrangement, which is a repaint rather than a theme
    /// change.
    ///
    /// Kept apart from `applied_theme` on purpose. Nothing in here touches the
    /// platform's appearance or the engine, so none of it is worth a crossfade
    /// or a `prefers-color-scheme` message to every webview — and half of it
    /// is a slider, which would send one per frame of a drag. Restyling egui's
    /// own widgets from it is cheap, so that happens whenever any of it moves.
    applied_appearance: theme::Appearance,
    /// The desktop's motion preference, independent of the saved speed.
    reduce_motion: bool,
    /// A theme change in flight: the palette it started from, and when.
    ///
    /// The chrome crosses over rather than snapping, because half of what the
    /// user sees is not ours to snap. The frosted sidebar backdrop is an
    /// NSVisualEffectView composited by the WindowServer, a frame behind our
    /// own GL output, so an instant switch changed everything opaque on one
    /// frame and the frost on the next — a staggered redraw, and the jolt
    /// people reported. Crossing both over the same interval leaves no single
    /// frame for them to disagree on.
    theme_fade: Option<(Palette, std::time::Instant)>,
    /// The process's memory footprint for the Tabs page, and when it was
    /// read: a system call, so at most once a second.
    memory_footprint: Option<(std::time::Instant, Option<u64>)>,
    /// File downloads accepted from Servo.
    downloads: downloads::DownloadManager,
    /// A blurred copy of the page, for the chrome to frost itself against.
    /// Shared because the copy is taken inside a paint callback, which runs
    /// while `self` is already borrowed by `EguiGlow::run` — and behind a
    /// mutex because egui requires a paint callback to be `Send + Sync`, not
    /// because anything here is on another thread. It never contends.
    page_backdrop: Arc<std::sync::Mutex<backdrop::PageBackdrop>>,
    page_backdrop_texture: Option<theme::Frost>,
    /// Which page the frost above is a copy of.
    ///
    /// It is only ever *replaced*, never dropped, and three of the internal
    /// pages never register a capture at all — so switching to History, or to
    /// a page that has just crashed, left every glass surface on it frosted
    /// against a picture of the page that had gone.
    frosted_for: Option<(state::TabId, state::TabKind)>,
    /// The readback that takes a picture of a page on its way out, and what it
    /// has taken. See [`crate::transition`].
    crossing_copier: backdrop::PageBackdrop,
    crossing: Option<transition::Crossing>,
    crossing_wanted: Option<transition::Wanted>,
    /// True only while the redraw is applying the actions its own pass
    /// produced. See `want_crossing`.
    draining: bool,
    /// Owns the little program that takes the card's corners out of the
    /// framebuffer; it is compiled on first use inside a paint callback.
    corner_eraser: Arc<Mutex<backdrop::Eraser>>,
    /// Whether an erased pixel shows a backdrop rather than nothing.
    ///
    /// The card's corners are rounded by cutting them out of the framebuffer
    /// and drawing the chrome back over the hole — same paint, same backdrop,
    /// nothing left to match. That only works where the window composites with
    /// alpha and something sits behind it, which today means macOS with its
    /// `NSVisualEffectView`. Everywhere else the window is opaque, and the
    /// destination-out pass takes the colour with it and leaves black.
    ///
    /// So this decides between the two techniques rather than assuming one.
    translucent_window: bool,
    /// The uploaded textures for it: the picture, and the blurred copy every
    /// glass surface over it is frosted against. Held here rather than in the
    /// manager because making one needs an egui context, and the manager runs
    /// on a thread that has none.
    /// Retained frosted-glass backdrop, kept so its material can be retuned.
    #[cfg(target_os = "macos")]
    _vibrancy: Option<vibrancy::Vibrancy>,
    #[cfg(target_os = "macos")]
    glass_overlays: Option<overlay_glass::GlassOverlays>,
}

impl Drop for RunningApp {
    fn drop(&mut self) {
        #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
        self.close_widget_composer();
        let _ = self.state.rendering_context.make_current();
        #[cfg(target_os = "macos")]
        if let Some(overlays) = &self.glass_overlays {
            overlays.destroy(&self.state.window_rendering_context.glow_gl_api());
        }
        if let Some(frame) = self.composition.take() {
            frame.destroy(&self.state.window_rendering_context.glow_gl_api());
        }
        self.egui_glow.destroy();
    }
}

#[derive(Clone)]
struct Waker(winit::event_loop::EventLoopProxy<WakerEvent>);

/// Anything that can wake the loop from outside a window event.
#[derive(Debug)]
enum WakerEvent {
    /// The engine has something to do; spin its event loop.
    Engine,
    /// The Linux desktop answered: a file chooser closed, or its appearance
    /// changed.
    #[cfg(all(unix, not(target_os = "macos")))]
    Desktop(freedesktop::Event),

    ExtensionFetched(Result<Box<extensions::Entry>, String>),
    /// A file chosen for one of the settings page imports, or none.
    FilePicked(Picked, Option<std::path::PathBuf>),
    #[cfg(feature = "engine-downloads")]
    Download(downloads::Event),
    PullRefreshChecked {
        stroke: std::time::Instant,
        at_top: bool,
    },
    /// The article's text in Quiet Mode, read for its summary.
    #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
    QuietText {
        webview: servo::WebViewId,
        text: String,
    },
    /// The on-device model's key points for that article, or `None`.
    #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
    QuietSummary {
        webview: servo::WebViewId,
        points: Option<Vec<String>>,
    },
    /// The page answered Quiet Mode.
    QuietAnswered {
        webview: servo::WebViewId,
        outcome: quiet::Outcome,
    },
    /// A page a form login was sent from said whether it shows its sign-in
    /// form again. `None` when the script could not answer.
    FormLoginChecked {
        webview: servo::WebViewId,
        asks_again: Option<bool>,
    },
    /// The page said what its focused field is, for the saved-login list.
    LoginFieldChecked {
        control: servo::EmbedderControlId,
        field: Option<controls::SignInField>,
    },
    /// A find-in-page search has come back from the page.
    FindResult {
        ticket: u64,
        found: Option<find::Found>,
    },
    WallpaperLoaded(Result<Box<pictures::Loaded>, pictures::Error>),
    #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
    WallpaperGenerated(Result<Option<Vec<u8>>, pictures::Error>),
    #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
    ProfilePhotoGenerated(Result<Option<Vec<u8>>, ()>),
    WidgetPhotosRefreshed(Vec<widget_photo::Update>),
    #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
    CustomWidgetGenerated {
        ticket: u64,
        result: Result<Option<Vec<u8>>, ()>,
    },
    #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
    WidgetPhotosLoaded {
        ticket: u64,
        result: Result<newtab_custom::Preview, ()>,
    },
    #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
    WidgetTranscript {
        ticket: u64,
        text: Result<Option<String>, &'static str>,
        done: bool,
    },
    /// An async texture or other egui resource became ready between passes.
    UiReady,
    /// The window's display is ready for the next animation frame.
    AnimationFrame,
    /// AppKit's application appearance changed.
    #[cfg(target_os = "macos")]
    SystemAppearanceChanged,
    /// macOS asked Heion to open links or files; `macos_open::take` has them.
    #[cfg(target_os = "macos")]
    OpenedFromSystem,
    /// Something was chosen from the menu bar.
    #[cfg(target_os = "macos")]
    Menu(macos_menu::Command),
    #[cfg(any(target_os = "macos", target_os = "linux", target_os = "windows"))]
    UpdaterChanged,
    /// One of a page's notifications was clicked in the system's notification
    /// centre: bring Heion forward on the tab that raised it.
    NotificationActivated(state::TabId),
    /// The platform's accessibility client is asking for the tree, or asking
    /// for something in it to be activated. `accesskit_winit` delivers these
    /// through the same proxy, which is why this is an enum now.
    Accessibility(egui_winit::accesskit_winit::Event),
}

impl From<egui_winit::accesskit_winit::Event> for WakerEvent {
    fn from(event: egui_winit::accesskit_winit::Event) -> Self {
        Self::Accessibility(event)
    }
}

impl Waker {
    fn new(event_loop: &EventLoop<WakerEvent>) -> Self {
        Self(event_loop.create_proxy())
    }
}

impl EventLoopWaker for Waker {
    fn clone_box(&self) -> Box<dyn EventLoopWaker> {
        Box::new(Self(self.0.clone()))
    }

    fn wake(&self) {
        if let Err(error) = self.0.send_event(WakerEvent::Engine) {
            log::warn!("Failed to wake event loop: {error:?}");
        }
    }
}
