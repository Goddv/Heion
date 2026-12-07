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

mod app;
mod backdrop;
mod bookmarks;
mod browsing_data;
mod compositor;
mod controls;
mod dashboard;
#[cfg(target_os = "macos")]
mod display_link;
mod dot_grid;
mod downloads;
mod favicons;
mod find;
// The desktop's own services on Linux: portals, appearance, notifications.
#[cfg(all(unix, not(target_os = "macos")))]
mod freedesktop;
// The engine-independent half of the browser, in its own crate so that clippy
// and the tests can run on a pull request without compiling Servo first.
// Re-exported at the root rather than referred to by its own name, so every
// `crate::theme::…` in the tree carries on resolving and nothing had to move.
pub use heion_core::{gestures, glass, grid, l10n, net, newtab_widgets, store, theme};
// Stays here rather than in the core crate: it reads the window's live GL
// context, which is the half of the browser the core crate exists to avoid.
mod gpu;
mod icons;
mod keyboard;
mod library;
#[cfg(target_os = "macos")]
mod macos_appearance;
#[cfg(target_os = "macos")]
mod macos_location;
#[cfg(target_os = "macos")]
mod macos_open;
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
mod macos_sheet;
// The GStreamer a Linux package carries in lib/heion, found before the engine
// starts it.
#[cfg(all(target_os = "linux", feature = "media"))]
mod media;
mod morphicons;
mod newtab;
mod newtab_custom;
mod newtab_wallpaper;
mod notifications;
mod overlay_glass;
mod passwords;
mod phosphor;
mod profiles;
mod pull_refresh;
mod reset;
mod transition;
mod trouble;
mod updates;
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
mod widget_composer;
mod widget_photo;
#[cfg(all(unix, not(target_os = "macos")))]
mod window_buttons;
#[cfg(all(unix, not(target_os = "macos")))]
mod window_shadow;
// macOS has its own paths inline, using the AppKit bindings it already has,
// and Linux asks its desktop through `freedesktop`.
#[cfg(target_os = "windows")]
mod platform;
mod process_memory;
mod settings;
mod shot;
mod site_security;
mod state;
mod ui;
#[cfg(target_os = "macos")]
mod vibrancy;
mod widgets;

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
    // Before any thread starts: it sets the environment GStreamer reads.
    #[cfg(all(target_os = "linux", feature = "media"))]
    media::use_bundled_gstreamer();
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
    #[cfg(any(target_os = "macos", target_os = "linux"))]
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
    wallpaper: newtab_wallpaper::State,
    photo_refresh: widget_photo::Refresh,
    #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
    widget_composer: widget_composer::Composer,
    /// Whether the settings page currently covers the content area.
    settings_open: bool,
    modifiers: ModifiersState,
    /// Last cursor position in window physical pixels.
    cursor: Option<PhysicalPosition<f64>>,
    /// The webview that last received a pointer move and may still show a hover.
    hovered_webview: Option<WebView>,
    /// The content rect left over after the chrome panels, in egui points.
    content_rect_points: egui::Rect,
    sidebar_overlay: Option<egui::Rect>,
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
    /// Private GPU target. Only the completed composition is copied to the window.
    composition: Option<compositor::ColorTarget>,
    /// Area where page pointer motion also reveals the native traffic lights.
    controls_hover_rect: Option<egui::Rect>,
    /// How visible Heion's own window buttons are: they fade out over a page
    /// until the pointer comes near, as the Mac's traffic lights do.
    #[cfg(all(unix, not(target_os = "macos")))]
    controls_opacity: Cell<f32>,
    /// The shadow under the window, on Wayland. See `window_shadow`.
    #[cfg(all(unix, not(target_os = "macos")))]
    window_shadow: Option<window_shadow::Shadow>,
    /// The window edge under the pointer, which a press would resize from.
    /// Linux only: the window has no frame of the desktop's to resize by.
    #[cfg(all(unix, not(target_os = "macos")))]
    resize_edge: Option<winit::window::ResizeDirection>,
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

impl ApplicationHandler<WakerEvent> for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        let Self::Initial(waker) = self else {
            return;
        };

        let attributes = Window::default_attributes()
            .with_title(heion_core::APP_NAME)
            .with_inner_size(
                shot::window_size().map_or(LogicalSize::new(1200.0, 800.0), |(w, h)| {
                    LogicalSize::new(w, h)
                }),
            )
            .with_min_inner_size(LogicalSize::new(600.0, 400.0))
            // Shown further down, once the AccessKit adapter exists — it
            // refuses to be created for a window that has already been made
            // visible, and aborts the process saying so. Waiting also means the
            // first frame anybody sees is already themed, rather than a flash
            // of default grey while the palette is resolved.
            .with_visible(false);
        #[cfg(target_os = "macos")]
        let attributes = {
            use winit::platform::macos::WindowAttributesExtMacOS;
            attributes
                .with_titlebar_transparent(true)
                .with_title_hidden(true)
                .with_fullsize_content_view(true)
                // surfman samples NSWindow.isOpaque() when it creates the
                // window surface and marks its CALayer accordingly, so this
                // must be set before WindowRenderingContext::new below. It is
                // the only lever that makes translucent chrome possible.
                .with_transparent(true)
        };
        // A Wayland client, or an X11 one where there is no Wayland. Either
        // way the window carries Heion's application id, which is how the
        // desktop matches it to its desktop file for the icon, the name and
        // the dock; and it has no title bar, because the sidebar runs to the
        // top of the window and draws the window's buttons itself — see
        // `window_buttons`.
        #[cfg(all(unix, not(target_os = "macos")))]
        let attributes = {
            use winit::platform::{
                wayland::WindowAttributesExtWayland, x11::WindowAttributesExtX11,
            };
            let attributes =
                WindowAttributesExtWayland::with_name(attributes, freedesktop::APP_ID, "heion");
            let attributes =
                WindowAttributesExtX11::with_name(attributes, freedesktop::APP_ID, "heion");
            use winit::platform::wayland::ActiveEventLoopExtWayland as _;
            attributes
                .with_decorations(false)
                .with_window_icon(linux_window_icon())
                // On Wayland the window rounds its own corners, as GNOME's
                // windows do, so the compositor has to honour its alpha. See
                // `round_window_corners`.
                .with_transparent(event_loop.is_wayland())
        };
        let window = event_loop
            .create_window(attributes)
            .expect("Failed to create winit Window");
        #[cfg(all(unix, not(target_os = "macos")))]
        let window_shadow = window_shadow::Shadow::new(&window);
        #[cfg(all(unix, not(target_os = "macos")))]
        {
            freedesktop::set_parent_window(&window);
            // Before the palette is resolved, so the first frame is already
            // in the desktop's light or dark and its accent.
            freedesktop::start(waker.0.clone());
            theme::set_system_accent(freedesktop::look().accent);
        }

        #[cfg(target_os = "macos")]
        vibrancy::configure_titlebar(&window);

        // Frosted-glass backdrop behind the (translucent) chrome.
        #[cfg(target_os = "macos")]
        let vibrancy = vibrancy::install(
            &window,
            objc2_app_kit::NSVisualEffectMaterial::UnderWindowBackground,
        );

        // Only true where the window was created transparent *and* a backdrop
        // was actually installed behind it. If the effect view failed to go in,
        // an erased corner would be a hole onto nothing.
        #[cfg(target_os = "macos")]
        let translucent_window = vibrancy.is_some();
        #[cfg(target_os = "macos")]
        let glass_overlays = overlay_glass::GlassOverlays::install(&window);
        #[cfg(not(target_os = "macos"))]
        let translucent_window = false;

        let display_handle = event_loop
            .display_handle()
            .expect("Failed to get display handle");
        let window_handle = window.window_handle().expect("Failed to get window handle");
        #[cfg(target_os = "macos")]
        let refresh_driver = display_link::DisplayLink::for_window(&window);
        #[cfg(not(target_os = "macos"))]
        let refresh_driver: Option<Rc<dyn servo::RefreshDriver>> = None;
        let size = window.inner_size();
        let window_rendering_context = Rc::new(
            match refresh_driver {
                Some(driver) => WindowRenderingContext::new_with_refresh_driver(
                    display_handle,
                    window_handle,
                    size,
                    driver,
                ),
                None => WindowRenderingContext::new(display_handle, window_handle, size),
            }
            .expect("Could not create RenderingContext for window"),
        );
        window_rendering_context
            .make_current()
            .expect("Could not make window rendering context current");
        // With a context current, the driver will finally say who it is. The
        // about page reads this; nothing else should need it.
        gpu::record(&window_rendering_context.glow_gl_api());
        // Insurance: surfman samples the window's opacity when it builds its
        // layer, so make sure that layer really is compositing with alpha.
        #[cfg(target_os = "macos")]
        vibrancy::force_layer_transparent(&window);

        // egui paints with the same surfman-created GL context — no second context.
        let mut egui_glow = EguiGlow::new(
            event_loop,
            window_rendering_context.glow_gl_api(),
            None,
            None,
            // Dithering. The chrome's glow strip ramps across 280 points with
            // only about twenty 8-bit steps in it, which is one step every
            // dozen pixels or so — visible banding, and this is the mechanism
            // egui ships to break it up.
            true,
        );

        // The platform accessibility adapter. `EguiGlow::new` builds the
        // `egui_winit::State` but never calls this, so without it egui composes
        // an AccessKit tree every pass and has nobody to hand it to. Requests
        // from the client arrive back through the same proxy the engine's waker
        // uses -- see `WakerEvent`.
        egui_glow
            .egui_winit
            .init_accesskit(event_loop, &window, waker.0.clone());

        // egui hands the delay to a callback and nothing else, so this is the
        // only place it can be caught.
        let repaint_at = RepaintAt::default();
        {
            let slot = repaint_at.clone();
            egui_glow
                .egui_ctx
                .set_request_repaint_callback(move |info| slot.request(info.delay));
        }

        let settings = settings::load();
        l10n::select(&settings.language);
        downloads::set_folder(settings.downloads_folder.clone());
        let system_dark = system_is_dark(&window);
        theme::apply(
            &egui_glow.egui_ctx,
            &theme::resolve(
                settings.theme,
                system_dark,
                settings.accent,
                &settings.appearance,
            ),
        );
        install_fonts(&egui_glow.egui_ctx);

        // Webviews render into this FBO, blitted under the chrome each frame.
        let rendering_context =
            Rc::new(window_rendering_context.offscreen_context(window.inner_size()));

        // Without a storage directory Servo keeps the cookie jar, the auth
        // cache, the HSTS list and site storage in a temporary folder that is
        // gone on the next launch, so every launch would start logged out of
        // everything.
        let mut opts = servo::Opts::default();
        if let Some(dir) = settings::data_dir() {
            let _ = std::fs::create_dir_all(&dir);
            opts.storage_directory = Some(dir);
        }
        if let Some(dir) = settings::cache_dir() {
            let _ = std::fs::create_dir_all(&dir);
            opts.cache_directory = Some(dir);
        }
        // The colour the engine clears to, and the root default background, so
        // a page that has not painted yet shows the chrome rather than white.
        // Every navigation used to flash white first, which in a dark theme is
        // the most visible thing the browser does. A page with a background of
        // its own still wins: this is only the default underneath.
        let start = theme::resolve(
            settings.theme,
            system_dark,
            settings.accent,
            &settings.appearance,
        );
        let shell_background = {
            let bg = start.bg;
            let channel = |v: u8| f64::from(v) / 255.0;
            [
                channel(bg.r()),
                channel(bg.g()),
                channel(bg.b()),
                channel(bg.a()),
            ]
        };
        let mut preferences = servo::Preferences {
            dom_webgpu_wgpu_backend: gpu::webgpu_backend().to_owned(),
            shell_background_color_rgba: shell_background,
            // Pages describe themselves to VoiceOver through AccessKit. The
            // tree is only built for a tab while something is listening.
            accessibility_enabled: true,

            // Follow Servo's experimental web platform defaults and enable
            // the additional web interfaces implemented behind preferences.
            dom_adoptedstylesheet_enabled: true,
            dom_allow_preloading_module_descendants: true,
            dom_async_clipboard_enabled: true,
            dom_composition_event_enabled: true,
            dom_cookiestore_enabled: true,
            dom_entries_api_enabled: true,
            dom_exec_command_enabled: true,
            dom_fontface_enabled: true,
            dom_geolocation_enabled: true,
            dom_indexeddb_enabled: true,
            dom_intersection_observer_enabled: true,
            dom_navigator_protocol_handlers_enabled: true,
            dom_notification_enabled: true,
            dom_offscreen_canvas_enabled: true,
            dom_permissions_enabled: true,
            dom_sanitizer_enabled: true,
            dom_serviceworker_enabled: true,
            dom_storage_manager_api_enabled: true,
            dom_visual_viewport_enabled: true,
            dom_wakelock_enabled: true,
            dom_web_animations_enabled: true,
            dom_webgl2_enabled: true,
            dom_webgpu_enabled: true,
            dom_webxr_layers_enabled: true,
            dom_worklet_enabled: true,
            container_timing_enabled: true,
            largest_contentful_paint_enabled: true,
            layout_css_aspect_ratio_enabled: true,
            layout_css_backdrop_filter_enabled: true,
            layout_css_columns_enabled: true,
            layout_css_container_queries_enabled: true,
            layout_css_ellipse_corners_enabled: true,
            layout_css_font_variations_enabled: true,
            layout_css_webkit_text_fill_color_enabled: true,
            layout_css_writing_mode_enabled: true,
            mathml_core_enabled: true,

            // Servo's device capture paths still need permission checks.
            dom_media_devices_enabled: false,
            #[cfg(feature = "media")]
            dom_webrtc_enabled: true,
            #[cfg(feature = "media")]
            dom_webrtc_transceiver_enabled: true,
            #[cfg(feature = "media-source")]
            dom_media_source_enabled: true,
            ..Default::default()
        };
        if settings.user_agent_compat {
            preferences.user_agent = COMPAT_USER_AGENT.to_owned();
        }
        let servo = ServoBuilder::default()
            .opts(opts)
            .preferences(preferences)
            .event_loop_waker(Box::new(waker.clone()))
            .build();
        servo.setup_logging();

        let asked_for = std::env::args()
            .nth(1)
            .map(|arg| ui::normalize_url(&arg, settings.search_engine))
            .and_then(|arg| Url::parse(&arg).ok());
        // A heion:// address on the command line names one of Heion's own
        // pages, which the engine cannot load — handing it one produced a tab
        // that sat there empty. The window opens on the homepage and the
        // internal page is put in front of it once there is a browser to put
        // it in.
        let internal = asked_for
            .as_ref()
            .filter(|url| crate::state::is_internal_scheme(url.scheme()))
            .cloned();
        let explicit_url = asked_for.is_some();
        let start_url = asked_for
            .filter(|url| !crate::state::is_internal_scheme(url.scheme()))
            .or_else(|| Url::parse(&settings.homepage).ok())
            .unwrap_or_else(|| Url::parse("https://servo.org").expect("valid default URL"));

        let resolved_dark = start.dark;
        let state = Rc::new(AppState {
            web_compatibility: AppState::web_compatibility(&servo),
            servo,
            window_rendering_context,
            rendering_context,
            page_frame_ready: Cell::new(false),
            browser: RefCell::new(BrowserState::restore(
                start_url.as_str(),
                &settings.first_space,
                explicit_url,
            )),
            pending_popups: RefCell::new(Vec::new()),
            pending_closes: RefCell::new(Vec::new()),
            pending_keyboard_events: RefCell::new(HashMap::new()),
            dark_theme: Cell::new(resolved_dark),
            favicons_dirty: RefCell::default(),
            quit_requested: Cell::new(false),
            controls: RefCell::new(controls::Controls::default()),
            library: RefCell::new(library::Library::load()),
            media: RefCell::new(dashboard::Media::default()),
            media_webview: Cell::new(None),
            vault: RefCell::new(passwords::Vault::load()),
            visible_input_method: Cell::new(None),
            content_origin: Cell::new((0.0, 0.0)),
            status_text: RefCell::new(None),
            toasts: RefCell::new(crate::notifications::Toasts::default()),
            last_window_title: RefCell::new(String::new()),
            page_fullscreen: Cell::new(None),
            accessibility_active: Cell::new(false),
            pending_accesskit_updates: RefCell::new(Vec::new()),
            #[cfg(target_os = "macos")]
            location: macos_location::Location::new().map(Rc::new),
            window,
        });

        // The (transparent) titlebar material must follow the app theme, or a
        // light app under a dark system keeps a dark band across the top.
        sync_window_theme(&state.window, settings.theme);

        let (initial_tab, initial_url) = {
            let browser = state.browser.borrow();
            let tab = browser.active_tab().expect("initial tab exists");
            let url = Url::parse(&tab.url).unwrap_or(start_url);
            (tab.id, url)
        };
        state.open_tab(initial_tab, initial_url);
        // Links and files that started Heion open beside the restored tabs.
        #[cfg(target_os = "macos")]
        for url in macos_open::take() {
            state.open_new_tab(url);
        }

        // Everything is in place: the GL context, the accessibility adapter, the
        // theme and the first tab. Now it can be looked at.
        state.window.set_visible(true);

        let applied_theme = (
            settings.theme,
            settings.accent,
            system_dark,
            settings.appearance.translucency,
        );
        let applied_appearance = settings.appearance;
        #[cfg(any(target_os = "macos", target_os = "linux"))]
        let updater = updates::Updater::install(waker.0.clone());
        #[cfg(any(target_os = "macos", target_os = "linux"))]
        let update_snapshot = updater
            .as_ref()
            .map(updates::Updater::snapshot)
            .unwrap_or_default();
        #[cfg(not(any(target_os = "macos", target_os = "linux")))]
        let update_snapshot = updates::Snapshot::default();
        let mut wallpaper = newtab_wallpaper::State::default();
        #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
        {
            wallpaper.can_generate = macos_sheet::wallpaper_available();
        }
        if let Some(path) = newtab_wallpaper::saved_path().filter(|path| path.is_file()) {
            wallpaper.load(newtab_wallpaper::Input::Restore(path), waker.0.clone());
        }
        *self = Self::Running(RunningApp {
            state,
            egui_glow,
            settings,
            system_dark,
            #[cfg(target_os = "macos")]
            _appearance_observer: macos_appearance::AppearanceObserver::install(waker.0.clone()),
            #[cfg(any(target_os = "macos", target_os = "linux"))]
            updater,
            update_snapshot,
            favicons: HashMap::new(),
            saved_favicons: favicons::Store::default(),
            wallpaper,
            photo_for: None,
            photo_refresh: widget_photo::Refresh::default(),
            #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
            widget_composer: widget_composer::Composer::default(),
            settings_open: false,
            modifiers: ModifiersState::default(),
            cursor: None,
            hovered_webview: None,
            content_rect_points: egui::Rect::ZERO,
            sidebar_overlay: None,
            sidebar_bounds: None,
            page_rect_points: egui::Rect::ZERO,
            controls_open: false,
            swipe: gestures::Recognizer::default(),
            pull_refresh: None,
            find: find::Find::default(),
            pointer_owner: PointerOwner::Free,
            library_saved_at: std::time::Instant::now(),
            pending_repaint_at: None,
            launched_at: std::time::Instant::now(),
            tabs_checked_at: std::time::Instant::now(),
            repaint_at,
            animation_waker: waker.clone(),
            animation_pending: false,
            painted_webview: None,
            composition: None,
            controls_hover_rect: None,
            #[cfg(all(unix, not(target_os = "macos")))]
            controls_opacity: Cell::new(1.0),
            #[cfg(all(unix, not(target_os = "macos")))]
            window_shadow,
            #[cfg(all(unix, not(target_os = "macos")))]
            resize_edge: None,
            applied_theme,
            applied_appearance,
            shot: shot::Shot::from_env(),
            space_colour: theme::workspace_color(0),
            theme_fade: None,
            downloads: downloads::DownloadManager::default(),
            page_backdrop: Arc::new(std::sync::Mutex::new(backdrop::PageBackdrop::default())),
            page_backdrop_texture: None,
            frosted_for: None,
            // No blur: this one is a picture of the page, not a frost of it.
            crossing_copier: backdrop::PageBackdrop::at(transition::COPY, 0.0),
            crossing: None,
            crossing_wanted: None,
            draining: false,
            corner_eraser: Arc::new(Mutex::new(backdrop::Eraser::default())),
            translucent_window,
            #[cfg(target_os = "macos")]
            _vibrancy: vibrancy,
            #[cfg(target_os = "macos")]
            glass_overlays,
        });

        if let (Self::Running(app), Some(url)) = (&mut *self, internal) {
            app.apply_action(UiAction::Navigate(url.to_string()));
        }
    }

    fn new_events(&mut self, _event_loop: &ActiveEventLoop, cause: winit::event::StartCause) {
        if let Self::Running(app) = self
            && matches!(cause, winit::event::StartCause::ResumeTimeReached { .. })
        {
            app.pending_repaint_at = None;
            app.state.window.request_redraw();
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        if let Self::Running(app) = self {
            match app.pending_repaint_at {
                Some(deadline) => {
                    event_loop
                        .set_control_flow(winit::event_loop::ControlFlow::WaitUntil(deadline));
                },
                None => event_loop.set_control_flow(winit::event_loop::ControlFlow::Wait),
            }
        }
    }

    fn user_event(&mut self, _event_loop: &ActiveEventLoop, event: WakerEvent) {
        let Self::Running(app) = self else {
            return;
        };
        match event {
            WakerEvent::Engine => app.state.servo.spin_event_loop(),
            #[cfg(all(unix, not(target_os = "macos")))]
            WakerEvent::Desktop(event) => {
                if freedesktop::handle(event) {
                    app.desktop_look_changed();
                }
            },
            #[cfg(feature = "engine-downloads")]
            WakerEvent::Download(event) => {
                app.downloads.apply_event(event);
                app.state.window.request_redraw();
            },
            WakerEvent::PullRefreshChecked { stroke, at_top } => {
                app.resolve_pull_refresh(stroke, at_top);
            },
            WakerEvent::FindResult { ticket, found } => {
                app.resolve_find(ticket, found);
            },
            #[cfg(target_os = "macos")]
            WakerEvent::OpenedFromSystem => {
                for url in macos_open::take() {
                    app.state.open_new_tab(url);
                }
                app.state.window.set_minimized(false);
                app.state.window.focus_window();
            },
            #[cfg(target_os = "macos")]
            WakerEvent::SystemAppearanceChanged => {
                app.update_system_theme(system_is_dark(&app.state.window));
                app.state.servo.spin_event_loop();
            },
            #[cfg(any(target_os = "macos", target_os = "linux"))]
            WakerEvent::UpdaterChanged => {
                if let Some(updater) = &app.updater {
                    let snapshot = updater.snapshot();
                    if !snapshot.notice_version.is_empty() {
                        app.state.toasts.borrow_mut().raise_update(
                            l10n::text("updates-notification-title").into(),
                            l10n::message(
                                "updates-notification-body",
                                [("version", snapshot.notice_version.as_str().into())],
                            ),
                            std::time::Instant::now(),
                        );
                    }
                    let open_updates = snapshot.open_updates;
                    app.update_snapshot = snapshot;
                    if open_updates {
                        app.apply_action(ui::UiAction::OpenUpdates);
                    }
                    app.state.window.request_redraw();
                }
            },
            WakerEvent::WallpaperLoaded { result, select } => {
                app.wallpaper.busy = false;
                match result {
                    Ok(image) => {
                        app.wallpaper.upload(&app.egui_glow.egui_ctx, image);
                        if select {
                            app.settings.new_tab_background =
                                settings::NewTabBackground::CustomImage;
                            app.settings.save();
                        }
                    },
                    Err(error) => app.wallpaper.error = Some(error),
                }
                app.state.window.request_redraw();
            },
            #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
            WakerEvent::ProfilePhotoGenerated(result) => {
                if let (Ok(Some(bytes)), Some(id)) = (result, app.photo_for.take())
                    && let Err(error) = profiles::set_photo(&id, &bytes)
                {
                    log::warn!("could not keep the profile photo: {error}");
                }
                app.state.window.request_redraw();
            },
            #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
            WakerEvent::WallpaperGenerated(result) => {
                app.wallpaper.busy = false;
                match result {
                    Ok(Some(bytes)) => app.wallpaper.load(
                        newtab_wallpaper::Input::Generated(bytes),
                        app.animation_waker.0.clone(),
                    ),
                    Ok(None) => {},
                    Err(error) => app.wallpaper.error = Some(error),
                }
                app.state.window.request_redraw();
            },
            WakerEvent::FilePicked(picked, path) => {
                if let Some(path) = path {
                    app.file_picked(picked, path);
                }
                app.state.window.request_redraw();
            },
            WakerEvent::WidgetPhotosRefreshed(updates) => {
                if app
                    .photo_refresh
                    .finish(&mut app.settings.new_tab_custom_widgets, updates)
                {
                    app.settings.save();
                }
                app.state.window.request_redraw();
            },
            #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
            WakerEvent::CustomWidgetGenerated { ticket, result } => {
                let composer = &mut app.widget_composer;
                if composer.tab.is_some() && composer.ticket == ticket {
                    let preview = result
                        .ok()
                        .flatten()
                        .as_deref()
                        .and_then(newtab_custom::Preview::decode);
                    if preview
                        .as_ref()
                        .is_some_and(newtab_custom::Preview::has_photos)
                    {
                        let mut preview = preview.expect("draft with photo");
                        let proxy = app.animation_waker.0.clone();
                        let used = widget_photo::shown_pages(&app.settings.new_tab_custom_widgets);
                        composer.loading_photo = std::thread::Builder::new()
                            .name("widget-photo".into())
                            .spawn(move || {
                                let result = preview
                                    .resolve_photos(used)
                                    .map(|()| preview)
                                    .map_err(|_| ());
                                let _ = proxy
                                    .send_event(WakerEvent::WidgetPhotosLoaded { ticket, result });
                            })
                            .is_ok();
                        composer.generation = composer.loading_photo;
                        composer.issue =
                            (!composer.loading_photo).then_some("newtab-widget-photo-failed");
                    } else {
                        composer.generation = false;
                        composer.issue = preview
                            .is_none()
                            .then_some("newtab-widget-generation-failed");
                        composer.preview = preview;
                    }
                    app.state.window.request_redraw();
                }
            },
            #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
            WakerEvent::WidgetPhotosLoaded { ticket, result } => {
                let composer = &mut app.widget_composer;
                if composer.tab.is_some() && composer.ticket == ticket {
                    composer.generation = false;
                    composer.loading_photo = false;
                    composer.issue = result.is_err().then_some("newtab-widget-photo-failed");
                    composer.preview = result.ok();
                    app.state.window.request_redraw();
                }
            },
            #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
            WakerEvent::WidgetTranscript { ticket, text, done } => {
                use widget_composer::Dictation;
                let composer = &mut app.widget_composer;
                if composer.tab.is_some()
                    && composer.ticket == ticket
                    && composer.dictation.is_some()
                {
                    match text {
                        Ok(Some(text)) if !text.is_empty() => {
                            composer.prompt = text;
                            composer.preview = None;
                        },
                        Ok(_) if !done && composer.dictation == Some(Dictation::Starting) => {
                            composer.dictation = Some(Dictation::Listening);
                        },
                        Err(issue) => composer.issue = Some(issue),
                        _ => {},
                    }
                    if done {
                        composer.dictation = None;
                        composer.focus_prompt = true;
                    }
                    app.state.window.request_redraw();
                }
            },
            WakerEvent::AnimationFrame => {
                app.animation_pending = false;
                app.state.window.request_redraw();
            },
            WakerEvent::Accessibility(event) => {
                use egui_winit::accesskit_winit::WindowEvent as AccessEvent;
                match event.window_event {
                    // The client has just attached and has no tree yet. egui
                    // only builds one as part of a pass, so the answer to both
                    // of these is to run one.
                    AccessEvent::InitialTreeRequested => {
                        app.state.accessibility_active.set(true);
                        app.state.window.request_redraw();
                    },
                    // A request for something in a page goes to the engine,
                    // which knows which document holds that tree.
                    AccessEvent::ActionRequested(request)
                        if request.target_tree != egui::accesskit::TreeId::ROOT =>
                    {
                        app.state.servo.forward_accessibility_action(request);
                    },
                    AccessEvent::ActionRequested(request) => {
                        app.egui_glow
                            .egui_winit
                            .on_accesskit_action_request(request);
                        app.state.window.request_redraw();
                    },
                    AccessEvent::AccessibilityDeactivated => {
                        app.state.accessibility_active.set(false);
                        app.state.sync_accessibility();
                        app.state.pending_accesskit_updates.borrow_mut().clear();
                    },
                }
            },
        }
    }

    fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        _window_id: winit::window::WindowId,
        event: WindowEvent,
    ) {
        let Self::Running(app) = self else {
            return;
        };
        app.handle_window_event(event_loop, event);
        app.state.servo.spin_event_loop();
        if app.state.quit_requested.get() {
            event_loop.exit();
        }
    }

    fn exiting(&mut self, _event_loop: &ActiveEventLoop) {
        if let Self::Running(app) = self {
            app.state.shutdown();
        }
        // Tear the running app down here rather than when `main` drops it.
        // `run_app` consumes the event loop, so by the time it returns winit
        // has closed its display connection, and egui-winit's Wayland
        // clipboard — which only borrows that connection — then destroys its
        // objects on a freed `wl_display` and the process dies with SIGSEGV
        // on every quit. The engine and the GL state go the same way, while
        // the window they were made for still exists.
        *self = Self::Exited;
    }
}

impl RunningApp {
    /// Ask for a file; the answer comes back as [`WakerEvent::FilePicked`].
    fn pick_file(&self, picked: Picked) {
        let proxy = self.animation_waker.0.clone();
        self.state.pick_file(move |path| {
            let _ = proxy.send_event(WakerEvent::FilePicked(picked, path));
        });
    }

    /// Ask where to save a new file; the answer comes back as
    /// [`WakerEvent::FilePicked`].
    fn pick_save_path(&self, picked: Picked, name: &str) {
        let proxy = self.animation_waker.0.clone();
        self.state.pick_save_path(name, move |path| {
            let _ = proxy.send_event(WakerEvent::FilePicked(picked, path));
        });
    }

    /// Ask for a folder; the answer comes back as [`WakerEvent::FilePicked`].
    fn pick_folder(&self, picked: Picked) {
        let proxy = self.animation_waker.0.clone();
        self.state.pick_folder(move |path| {
            let _ = proxy.send_event(WakerEvent::FilePicked(picked, path));
        });
    }

    fn file_picked(&mut self, picked: Picked, path: std::path::PathBuf) {
        let state = &self.state;
        match picked {
            Picked::Wallpaper => {
                if !self.wallpaper.busy {
                    self.wallpaper.load(
                        newtab_wallpaper::Input::File(path),
                        self.animation_waker.0.clone(),
                    );
                }
            },
            Picked::Passwords => {
                let notice = match state.vault.borrow_mut().import(&path) {
                    Ok(count) => l10n::message("password-imported", [("count", count.into())]),
                    Err(why) => why,
                };
                state.browser.borrow_mut().password_notice = notice;
            },
            Picked::PasswordExport => {
                let outcome = state.vault.borrow().export(&path);
                state.browser.borrow_mut().password_notice = match outcome {
                    Ok(count) => l10n::message(
                        "password-exported",
                        [
                            ("count", count.into()),
                            ("path", path.display().to_string().into()),
                        ],
                    ),
                    Err(why) => why,
                };
            },
            Picked::Bookmarks => {
                let notice = import_bookmarks(state, &path);
                state.browser.borrow_mut().bookmark_notice = notice;
            },
            Picked::ProfilePhoto => {
                let Some(id) = self.photo_for.take() else {
                    return;
                };
                let result = std::fs::read(&path)
                    .map_err(|error| error.to_string())
                    .and_then(|bytes| profiles::set_photo(&id, &bytes));
                if let Err(error) = result {
                    log::warn!(
                        "could not use {} as a profile photo: {error}",
                        path.display()
                    );
                }
            },
            Picked::DownloadsFolder => {
                downloads::set_folder(Some(path.clone()));
                self.settings.downloads_folder = Some(path);
                self.settings.save();
            },
        }
    }

    #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
    fn start_widget_dictation(&mut self) {
        use widget_composer::Dictation;
        let composer = &mut self.widget_composer;
        if composer.tab.is_some() && !composer.busy() {
            composer.issue = None;
            if macos_sheet::start_widget_dictation(composer.ticket, self.animation_waker.0.clone())
            {
                composer.dictation = Some(Dictation::Starting);
            } else {
                composer.issue = Some("newtab-dictation-failed");
                composer.focus_prompt = true;
            }
        }
        self.state.window.request_redraw();
    }

    #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
    fn close_widget_composer(&mut self) {
        if self.widget_composer.generation {
            macos_sheet::cancel_widget_generation();
        }
        if self.widget_composer.dictation.is_some() {
            macos_sheet::cancel_widget_dictation();
        }
        self.widget_composer.close();
    }

    fn handle_window_event(&mut self, event_loop: &ActiveEventLoop, event: WindowEvent) {
        let state = self.state.clone();

        match event {
            WindowEvent::CloseRequested => {
                event_loop.exit();
                return;
            },
            WindowEvent::DroppedFile(path) => {
                // A file dropped anywhere on the window opens in a new tab.
                if let Ok(url) = Url::from_file_path(&path) {
                    state.open_new_tab(url);
                }
                return;
            },
            WindowEvent::Resized(new_size) => {
                // The window was taken out of fullscreen from outside the
                // page, with the green button or the View menu: the page
                // follows.
                if state
                    .page_fullscreen
                    .get()
                    .is_some_and(|(_, window_was_fullscreen)| !window_was_fullscreen)
                    && state.window.fullscreen().is_none()
                {
                    state.leave_page_fullscreen();
                }
                if new_size.width == 0 || new_size.height == 0 {
                    return;
                }
                if state.window_rendering_context.size() != new_size {
                    state.window_rendering_context.resize(new_size);
                }
                let _ = self.egui_glow.on_window_event(&state.window, &event);
                // Asked for rather than drawn here. A live resize sends one of
                // these for every pixel the pointer moves, and drawing each
                // one waits on the GPU and commits a Core Animation
                // transaction; the system coalesces requests into one frame
                // per display refresh.
                state.window.request_redraw();
                return;
            },
            WindowEvent::RedrawRequested => {
                self.redraw();
                return;
            },
            WindowEvent::ScaleFactorChanged { scale_factor, .. } => {
                if let Some(webview) = state.active_webview() {
                    webview.set_hidpi_scale_factor(Scale::new(scale_factor as f32));
                }
                state.window.request_redraw();
                return;
            },
            WindowEvent::ThemeChanged(new_theme) => {
                #[cfg(target_os = "macos")]
                let dark = macos_appearance::system_is_dark()
                    .unwrap_or(new_theme == winit::window::Theme::Dark);
                #[cfg(all(unix, not(target_os = "macos")))]
                let dark = freedesktop::look()
                    .dark
                    .unwrap_or(new_theme == winit::window::Theme::Dark);
                #[cfg(not(unix))]
                let dark = matches!(new_theme, winit::window::Theme::Dark);
                self.update_system_theme(dark);
                return;
            },
            WindowEvent::ModifiersChanged(modifiers) => {
                self.modifiers = modifiers.state();
                let _ = self.egui_glow.on_window_event(&state.window, &event);
                return;
            },
            _ => {},
        }

        // The outermost points of the window are its frame on Linux: a resize
        // cursor over them, and a press there hands the resize to the
        // compositor rather than to the chrome or the page.
        #[cfg(all(unix, not(target_os = "macos")))]
        match &event {
            WindowEvent::CursorMoved { position, .. } => {
                let edge = window_buttons::edge(&state.window, *position);
                if edge != self.resize_edge {
                    self.resize_edge = edge;
                    state.window.set_cursor(
                        edge.map_or(winit::window::CursorIcon::Default, window_buttons::cursor),
                    );
                }
                if edge.is_some() {
                    return;
                }
            },
            WindowEvent::CursorLeft { .. } => self.resize_edge = None,
            WindowEvent::MouseInput {
                state: ElementState::Pressed,
                button: MouseButton::Left,
                ..
            } => {
                if let Some(direction) = self.resize_edge {
                    let _ = state.window.drag_resize_window(direction);
                    return;
                }
            },
            _ => {},
        }

        // Route the remaining (input) events: egui first, unless the cursor is
        // over the web content, in which case pointer events bypass the chrome.
        let previous_cursor = self.cursor;
        match &event {
            WindowEvent::CursorMoved { position, .. } => self.cursor = Some(*position),
            WindowEvent::CursorLeft { .. } => self.cursor = None,
            _ => {},
        }
        let scale = state.window.scale_factor() as f32 * self.egui_glow.egui_ctx.zoom_factor();
        let cursor_points = self.cursor_points(scale);
        let pointer_on_page = cursor_points.is_some_and(|point| self.pointer_hits_page(point));

        // Re-decided on every press rather than remembered indefinitely, so a
        // mouse-up we never see — AppKit swallows one whenever it runs its own
        // window-drag loop — cannot wedge either side on. Not cleared on
        // CursorLeft: leaving the window mid-drag is exactly when the owner
        // matters most.
        if matches!(
            &event,
            WindowEvent::MouseInput {
                state: ElementState::Pressed,
                ..
            }
        ) {
            self.pointer_owner = if pointer_on_page {
                PointerOwner::Page
            } else {
                PointerOwner::Chrome
            };
        }
        if let WindowEvent::Focused(focused) = &event {
            if !focused {
                self.pointer_owner = PointerOwner::Free;
                self.leave_webview();
                self.cancel_pull_refresh();
            }
            if let Some(webview) = state.active_webview() {
                webview.set_focused(*focused);
            }
        }
        if let WindowEvent::MouseWheel { delta, phase, .. } = &event
            && self.settings.gestures.enabled
        {
            let step = match delta {
                MouseScrollDelta::LineDelta(dx, dy) => egui::vec2(dx * 38.0, dy * 38.0),
                MouseScrollDelta::PixelDelta(pixels) => {
                    egui::vec2(pixels.x as f32, pixels.y as f32)
                },
            };
            // Fed in points, so the thresholds mean the same thing on a
            // Retina display as anywhere else.
            let scale = self.egui_glow.egui_ctx.pixels_per_point().max(0.1);
            let region = match cursor_points {
                _ if self.pointer_owner != PointerOwner::Free
                    || self.controls_open
                    || egui::Popup::is_any_open(&self.egui_glow.egui_ctx) =>
                {
                    gestures::Region::Blocked
                },
                Some(point)
                    if self
                        .sidebar_bounds
                        .is_some_and(|bounds| bounds.contains(point)) =>
                {
                    gestures::Region::Sidebar
                },
                Some(point) if point.y < self.content_rect_points.top() => {
                    gestures::Region::TopStrip
                },
                Some(_) => gestures::Region::Content,
                None => gestures::Region::Blocked,
            };
            let now = std::time::Instant::now();
            let previous_stroke = self.swipe.stroke_start();
            let previous_progress = self.swipe.pull_progress(now);
            let flick = self.swipe.feed(step / scale, *phase, now, region);
            self.update_pull_refresh(
                *phase,
                now,
                previous_stroke,
                previous_progress,
                pointer_on_page
                    && region == gestures::Region::Content
                    && matches!(delta, MouseScrollDelta::PixelDelta(_))
                    && self.modifiers.is_empty(),
                scale,
            );
            if let Some((direction, origin)) = flick
                && region != gestures::Region::Blocked
            {
                self.apply_gesture(self.settings.gestures.action(direction, origin));
            }
        }

        let over_content = match self.pointer_owner {
            PointerOwner::Chrome => false,
            PointerOwner::Page => true,
            PointerOwner::Free => pointer_on_page,
        };
        if matches!(
            &event,
            WindowEvent::MouseInput {
                state: ElementState::Released,
                ..
            }
        ) {
            // Cleared after the routing decision, so the release itself still
            // goes wherever the press went.
            self.pointer_owner = PointerOwner::Free;
        }

        let overlay_owns_keyboard =
            self.controls_open || egui::Popup::is_any_open(&self.egui_glow.egui_ctx);
        let chrome_has_focus = self
            .egui_glow
            .egui_ctx
            .memory(|memory| memory.focused().is_some());
        let keyboard_to_page =
            !overlay_owns_keyboard && state.active_webview().is_some() && !chrome_has_focus;
        // Keys bound for the chrome reach egui first, and a focused text
        // field takes every one of them. App shortcuts that are not text
        // editing are answered before egui sees them, so ⌘W still closes the
        // tab while the Settings search or the find bar has focus. Copy,
        // paste, select all, undo and the arrows stay with the text field.
        if !keyboard_to_page
            && let WindowEvent::KeyboardInput {
                event: key_event, ..
            } = &event
            && key_event.state == ElementState::Pressed
        {
            let keyboard_event = keyboard_event_from_winit(key_event, self.modifiers);
            if self.handle_intercepted_key_bindings(&keyboard_event, true) {
                state.window.request_redraw();
                return;
            }
        }
        let mut consumed = false;
        match &event {
            WindowEvent::CursorMoved { .. }
                if over_content
                    && pointer_on_page
                    && self.hovered_webview.is_some()
                    && self.sidebar_overlay.is_none()
                    && !self.controls_hover_rect.is_some_and(|rect| {
                        let in_controls = |p: PhysicalPosition<f64>| {
                            rect.contains(egui::pos2(p.x as f32, p.y as f32) / scale)
                        };
                        previous_cursor.is_some_and(in_controls)
                            || self.cursor.is_some_and(in_controls)
                    }) =>
            {
                // Update the adapter's click position, but leave the page's motion
                // out of egui's frame input. Processing PointerMoved there starts
                // egui's own repaint cycle even when no chrome widget is under it.
                let input_len = self.egui_glow.egui_winit.egui_input().events.len();
                let _ = self.egui_glow.on_window_event(&state.window, &event);
                self.egui_glow
                    .egui_winit
                    .egui_input_mut()
                    .events
                    .truncate(input_len);
            },
            WindowEvent::MouseWheel { .. } | WindowEvent::MouseInput { .. } if over_content => {
                // Clicks on the page take keyboard focus away from the chrome,
                // or the address bar would keep eating keystrokes.
                self.egui_glow.egui_ctx.memory_mut(|memory| {
                    if let Some(focused) = memory.focused() {
                        memory.surrender_focus(focused);
                    }
                });
            },
            WindowEvent::KeyboardInput { .. } | WindowEvent::Ime(..) if keyboard_to_page => {},
            event => {
                let response = self.egui_glow.on_window_event(&state.window, event);
                if response.repaint {
                    if matches!(event, WindowEvent::CursorMoved { .. }) {
                        // Preserve every motion event for hit testing and drags.
                        // Present the resulting hover state once per refresh.
                        self.request_animation_frame();
                    } else {
                        state.window.request_redraw();
                    }
                }
                // A move over chrome can still have to clear the page's hover.
                consumed = if matches!(event, WindowEvent::CursorMoved { .. }) {
                    false
                } else {
                    response.consumed
                        || (overlay_owns_keyboard
                            && matches!(
                                event,
                                WindowEvent::KeyboardInput { .. } | WindowEvent::Ime(..)
                            ))
                };
            },
        }
        if consumed {
            return;
        }

        match event {
            WindowEvent::CursorMoved { position, .. } if over_content => {
                let point = self.webview_point(position, scale);
                if let Some(webview) = state.active_webview()
                    && Rect::<f32, DevicePixel>::from(webview.size()).contains(point)
                {
                    if self.hovered_webview.as_ref() != Some(&webview) {
                        self.leave_webview();
                    }
                    webview.notify_input_event(InputEvent::MouseMove(MouseMoveEvent::new(
                        point.into(),
                    )));
                    self.hovered_webview = Some(webview);
                } else {
                    self.leave_webview();
                }
            },
            WindowEvent::CursorMoved { .. } | WindowEvent::CursorLeft { .. } => {
                self.leave_webview();
            },
            WindowEvent::Ime(ime) => {
                use servo::ImeEvent;
                use winit::event::Ime;

                if let Some(webview) = state.active_webview() {
                    match ime {
                        Ime::Enabled => {},
                        // winit sends an empty preedit just before each
                        // commit. Forwarding it would clear the composition
                        // the commit is about to insert.
                        Ime::Preedit(text, range) => {
                            if !text.is_empty() {
                                webview.notify_input_event(InputEvent::Ime(ImeEvent::Update(
                                    text, range,
                                )));
                            }
                        },
                        Ime::Commit(text) => {
                            webview.notify_input_event(InputEvent::Ime(ImeEvent::Commit(text)));
                        },
                        // Either the user dismissed the input method, or we
                        // withdrew it ourselves because focus moved. Only the
                        // first should reach the page: reporting the second
                        // blurs the element that has just been focused.
                        Ime::Disabled => {
                            if state.visible_input_method.take().is_some() {
                                webview.notify_input_event(InputEvent::Ime(ImeEvent::Dismissed));
                            }
                        },
                    }
                }
            },
            WindowEvent::MouseInput {
                state: element_state,
                button,
                ..
            } if over_content && let Some(position) = self.cursor => {
                let point = self.webview_point(position, scale);
                if let Some(webview) = state.active_webview() {
                    let rect: Rect<f32, DevicePixel> = webview.size().into();
                    if rect.contains(point) {
                        let mouse_button = match button {
                            // Servo names these the way the DOM does — a
                            // left-handed mouse swaps which physical button is
                            // "primary", and winit reports the logical one.
                            MouseButton::Left => ServoMouseButton::Primary,
                            MouseButton::Right => ServoMouseButton::Secondary,
                            MouseButton::Middle => ServoMouseButton::Auxiliary,
                            MouseButton::Back => ServoMouseButton::Back,
                            MouseButton::Forward => ServoMouseButton::Forward,
                            MouseButton::Other(value) => ServoMouseButton::Other(value),
                        };
                        let action = match element_state {
                            ElementState::Pressed => MouseButtonAction::Down,
                            ElementState::Released => MouseButtonAction::Up,
                        };
                        webview.notify_input_event(InputEvent::MouseButton(MouseButtonEvent::new(
                            action,
                            mouse_button,
                            point.into(),
                        )));
                    }
                }
            },
            WindowEvent::MouseWheel { delta, .. }
                if over_content && let Some(position) = self.cursor =>
            {
                if let Some(webview) = state.active_webview() {
                    let (delta_x, delta_y) = match delta {
                        MouseScrollDelta::LineDelta(dx, dy) => {
                            ((dx * 38.0) as f64, (dy * 38.0) as f64)
                        },
                        MouseScrollDelta::PixelDelta(delta) => (delta.x, delta.y),
                    };
                    webview.notify_input_event(InputEvent::Wheel(WheelEvent::new(
                        WheelDelta {
                            x: delta_x,
                            y: delta_y,
                            z: 0.0,
                            mode: WheelMode::DeltaPixel,
                        },
                        self.webview_point(position, scale).into(),
                        keyboard::keyboard_modifiers_from_winit_modifiers(self.modifiers),
                    )));
                }
            },
            WindowEvent::KeyboardInput {
                event: key_event, ..
            } => {
                self.handle_keyboard_input(key_event);
            },
            _ => {},
        }
    }

    fn cursor_points(&self, scale: f32) -> Option<egui::Pos2> {
        self.cursor
            .map(|position| egui::pos2(position.x as f32 / scale, position.y as f32 / scale))
    }

    fn pointer_hits_page(&self, point: egui::Pos2) -> bool {
        self.content_rect_points.contains(point)
            && !self.settings_open
            && !self.controls_open
            // Popup presses and outside dismissal belong to the chrome, even
            // when a menu opens beyond the sidebar over a live webpage.
            && !egui::Popup::is_any_open(&self.egui_glow.egui_ctx)
            && !self
                .sidebar_overlay
                .is_some_and(|rect| rect.contains(point))
            && (self.settings.layout.is_sidebar()
                || !ui::sidebar_trigger_contains(
                    self.egui_glow.egui_ctx.content_rect(),
                    &self.settings.appearance,
                    point,
                ))
            && self
                .egui_glow
                .egui_ctx
                .layer_id_at(point)
                .is_none_or(|layer| layer.order == egui::Order::Background)
    }

    fn leave_webview(&mut self) {
        if let Some(webview) = self.hovered_webview.take() {
            webview.notify_input_event(InputEvent::MouseLeftViewport(
                MouseLeftViewportEvent::default(),
            ));
        }
    }

    /// Window-space physical cursor position -> webview-relative DevicePixels.
    fn webview_point(
        &self,
        position: PhysicalPosition<f64>,
        scale: f32,
    ) -> Point2D<f32, DevicePixel> {
        Point2D::new(
            position.x as f32 - self.content_rect_points.min.x * scale,
            position.y as f32 - self.content_rect_points.min.y * scale,
        )
    }

    fn handle_keyboard_input(&mut self, winit_event: KeyEvent) {
        let keyboard_event = keyboard_event_from_winit(&winit_event, self.modifiers);
        if winit_event.state == ElementState::Pressed
            && self.handle_intercepted_key_bindings(&keyboard_event, false)
        {
            return;
        }
        let Some(webview) = self.state.active_webview() else {
            return;
        };
        let id = webview.notify_input_event(InputEvent::Keyboard(keyboard_event.clone()));
        self.state
            .pending_keyboard_events
            .borrow_mut()
            .insert(id, keyboard_event);
    }

    /// App shortcuts the page can never see or override.
    ///
    /// `to_chrome` says the key is on its way to the chrome rather than the
    /// page: a text field there may have focus, so the editing shortcuts
    /// (cut, copy, paste and the word and line movements) are left for it,
    /// and page zoom, which the page would otherwise answer first, is
    /// handled here.
    fn handle_intercepted_key_bindings(
        &mut self,
        key_event: &servo::KeyboardEvent,
        to_chrome: bool,
    ) -> bool {
        let state = self.state.clone();
        // Escape always leaves page fullscreen, and the page cannot stop it.
        if state.page_fullscreen.get().is_some()
            && key_event.event.key == Key::Named(NamedKey::Escape)
            && key_event.event.modifiers.is_empty()
        {
            state.leave_page_fullscreen();
            return true;
        }
        let active_webview = state.active_webview();
        let modifiers = key_event.event.modifiers
            & (keyboard_types::Modifiers::META
                | keyboard_types::Modifiers::CONTROL
                | keyboard_types::Modifiers::ALT
                | keyboard_types::Modifiers::SHIFT);
        let character = match &key_event.event.key {
            Key::Character(text) if text.chars().count() == 1 => text.chars().next(),
            _ => None,
        };
        // ⌘1 to ⌘8 pick that tab of the Space, ⌘9 the last one.
        if modifiers == CMD_OR_CONTROL
            && let Some(n) = character.and_then(|c| c.to_digit(10))
            && n >= 1
        {
            let tab = state.browser.borrow().nth_tab(n as usize);
            if let Some(tab) = tab {
                self.apply_action(UiAction::SelectTab(tab));
            }
            return true;
        }
        // Page zoom while the chrome has the keys. Keys going to the page let
        // the page answer first, then fall back to the same zoom in
        // `AppState`. Without a page this is left to egui.
        if to_chrome
            && let Some(webview) = &active_webview
            && (modifiers == CMD_OR_CONTROL || modifiers == CMD_OR_CONTROL_SHIFT)
        {
            let zoom = match character {
                Some('=' | '+') => Some(webview.page_zoom() + 0.1),
                Some('-' | '_') => Some(webview.page_zoom() - 0.1),
                Some('0') if modifiers == CMD_OR_CONTROL => Some(1.0),
                _ => None,
            };
            if let Some(zoom) = zoom {
                webview.set_page_zoom(zoom);
                return true;
            }
        }
        let mut handled = true;
        #[cfg_attr(not(target_os = "macos"), expect(unused_mut))]
        let mut matcher = ShortcutMatcher::from_event(key_event.event.clone())
            .shortcut(CMD_OR_CONTROL_SHIFT, 'T', || {
                self.apply_action(UiAction::ReopenClosedTab);
            })
            .shortcut(CMD_OR_CONTROL, 'T', || {
                self.apply_action(UiAction::OpenCommand(ui::CommandMode::NewTab));
            })
            .shortcut(CMD_OR_CONTROL, 'W', || {
                let active_tab = state.browser.borrow().active_tab;
                if let Some(tab_id) = active_tab {
                    self.apply_action(UiAction::CloseTab(tab_id));
                }
            })
            .shortcut(CMD_OR_CONTROL, 'Q', || {
                // Handled here rather than by AppKit: there is no menu bar to
                // carry the standard Quit item, and quitting has to go through
                // the event loop's exit so the engine is shut down properly and
                // gets to write its cookie jar out.
                state.quit_requested.set(true);
                state.window.request_redraw();
            })
            .shortcut(
                CMD_OR_CONTROL.union(keyboard_types::Modifiers::ALT),
                Key::Named(NamedKey::ArrowUp),
                || self.apply_gesture(gestures::GestureAction::PreviousWorkspace),
            )
            .shortcut(
                CMD_OR_CONTROL.union(keyboard_types::Modifiers::ALT),
                Key::Named(NamedKey::ArrowDown),
                || self.apply_gesture(gestures::GestureAction::NextWorkspace),
            )
            .shortcut(CMD_OR_CONTROL, ',', || {
                self.apply_action(UiAction::OpenSettings);
            })
            .shortcut(CMD_OR_CONTROL, 'R', || {
                // Advertised in two tooltips since the toolbar was written and
                // bound nowhere. It goes through the action rather than
                // straight to the webview so it does what the button does,
                // including on a trouble page, which has no webview and whose
                // reload means "try the site again".
                self.apply_action(UiAction::Reload);
            })
            .shortcut(CMD_OR_CONTROL, 'S', || {
                self.apply_action(UiAction::ToggleSidebar);
            })
            .shortcut(CMD_OR_CONTROL, 'L', || {
                self.apply_action(UiAction::OpenCommand(ui::CommandMode::CurrentTab));
            })
            .shortcut(CMD_OR_CONTROL_SHIFT, 'L', || {
                self.apply_action(UiAction::FillSavedLogin);
            })
            .shortcut(CMD_OR_CONTROL, 'F', || self.open_find())
            .shortcut(CMD_OR_CONTROL_SHIFT, 'G', || self.step_find(false))
            .shortcut(CMD_OR_CONTROL, 'G', || self.step_find(true))
            .shortcut(CMD_OR_CONTROL, 'D', || {
                self.apply_action(UiAction::ToggleFavourite);
            })
            // ⌘Y as in Safari. Elsewhere Control-Y is redo, so history is
            // Control-H, as in Chrome and Firefox.
            .shortcut(
                CMD_OR_CONTROL,
                if cfg!(target_os = "macos") { 'Y' } else { 'H' },
                || self.apply_action(UiAction::OpenHistory),
            )
            .shortcut(
                keyboard_types::Modifiers::CONTROL,
                Key::Named(NamedKey::Tab),
                || {
                    let next = state.browser.borrow().adjacent_tab(true);
                    if let Some(tab) = next {
                        self.apply_action(UiAction::SelectTab(tab));
                    }
                },
            )
            .shortcut(
                keyboard_types::Modifiers::CONTROL.union(keyboard_types::Modifiers::SHIFT),
                Key::Named(NamedKey::Tab),
                || {
                    let previous = state.browser.borrow().adjacent_tab(false);
                    if let Some(tab) = previous {
                        self.apply_action(UiAction::SelectTab(tab));
                    }
                },
            );
        // ⌘[ and ⌘] are Safari's back and forward. Elsewhere Alt with the
        // arrows does the job.
        #[cfg(target_os = "macos")]
        {
            matcher = matcher
                .shortcut(CMD_OR_CONTROL, '[', || self.apply_action(UiAction::Back))
                .shortcut(CMD_OR_CONTROL, ']', || self.apply_action(UiAction::Forward));
        }
        if to_chrome {
            matcher.otherwise(|| handled = false);
            return handled;
        }
        matcher
            .shortcut(CMD_OR_CONTROL, 'X', || {
                if let Some(webview) = &active_webview {
                    webview.notify_input_event(InputEvent::EditingAction(ClipboardAction::Cut));
                }
            })
            .shortcut(CMD_OR_CONTROL, 'C', || {
                if let Some(webview) = &active_webview {
                    webview.notify_input_event(InputEvent::EditingAction(ClipboardAction::Copy));
                }
            })
            .shortcut(CMD_OR_CONTROL, 'V', || {
                if let Some(webview) = &active_webview {
                    webview.notify_input_event(InputEvent::EditingAction(ClipboardAction::Paste));
                }
            })
            .shortcut(CMD_OR_ALT, Key::Named(NamedKey::ArrowLeft), || {
                if let Some(webview) = &active_webview
                    && webview.can_go_back()
                {
                    webview.go_back(1);
                }
            })
            .shortcut(CMD_OR_ALT, Key::Named(NamedKey::ArrowRight), || {
                if let Some(webview) = &active_webview
                    && webview.can_go_forward()
                {
                    webview.go_forward(1);
                }
            })
            .otherwise(|| handled = false);
        handled
    }

    fn redraw(&mut self) {
        let state = self.state.clone();
        let window_size = state.window.inner_size();
        if window_size.width == 0
            || window_size.height == 0
            || state.rendering_context.make_current().is_err()
        {
            return;
        }
        let gl = state.window_rendering_context.glow_gl_api();
        // Whether the window's corners are rounded this frame, decided before
        // anything is laid out against them.
        #[cfg(all(unix, not(target_os = "macos")))]
        let window_rounded = self.window_shadow.is_some()
            && !state.window.is_maximized()
            && state.window.fullscreen().is_none();
        #[cfg(all(unix, not(target_os = "macos")))]
        theme::set_linux_window_rounded(window_rounded);

        // One reading of the clock for the whole frame. What gets drawn and
        // what gets scheduled have to agree about what time it is, or a toast
        // that falls due between the two is painted and then never woken for.
        let frame_now = std::time::Instant::now();

        // Adopt popups, drop script-closed tabs, refresh tab titles/urls.
        state.sync();
        self.sleep_idle_tabs(frame_now);

        let changed_icons = state.favicons_dirty.take();
        if !changed_icons.is_empty() {
            self.refresh_favicons(changed_icons);
        }

        // Read once, before anything borrows the browser: the accent follows
        // the space when the reader has asked it to.
        {
            let browser = self.state.browser.borrow();
            self.space_colour =
                browser.space_colour(browser.active_workspace, self.settings.space_colour);
        }
        // A Space's colour can move the accent without any setting changing —
        // switching Spaces, or the first Space's colour picked at setup — and
        // egui's own widgets, the combo boxes and text fields, are styled from
        // it too, so they have to be restyled when it does.
        let accent = self.accent();
        if accent != self.applied_theme.1 {
            self.applied_theme.1 = accent;
            self.start_theme_fade();
        }

        let showing = state
            .browser
            .borrow()
            .active_tab()
            .map(|tab| (tab.id, tab.kind));
        let new_tab = matches!(showing, Some((_, TabKind::NewTab)));
        let photo_tab = showing
            .filter(|(_, kind)| *kind == TabKind::NewTab && self.settings.new_tab_show_widgets)
            .map(|(id, _)| id);
        self.photo_refresh.show(photo_tab);
        if photo_tab.is_some() {
            self.photo_refresh.start(
                &self.settings.new_tab_custom_widgets,
                self.animation_waker.0.clone(),
            );
        }

        let palette = self.palette();
        #[cfg(target_os = "macos")]
        macos_appearance::sync_dock_icon(palette.dark);
        #[cfg(target_os = "macos")]
        let (palette, native_available, reduce_transparency, window_glass) = {
            let (reduce_transparency, reduce_motion) = vibrancy::accessibility_preferences();
            let mut palette = if reduce_transparency {
                palette.with_translucency(theme::Translucency::Solid)
            } else {
                palette
            };
            if reduce_motion {
                palette.material.animation = 0.0;
            }
            let native_available = self._vibrancy.is_some() && !reduce_transparency;
            let material = if new_tab {
                self.settings.new_tab_background.material()
            } else {
                palette.translucency
            };
            let window_glass = native_available
                && material == theme::Translucency::LiquidGlass
                && self
                    ._vibrancy
                    .as_ref()
                    .is_some_and(vibrancy::Vibrancy::has_window_glass);
            (palette, native_available, reduce_transparency, window_glass)
        };
        #[cfg(not(target_os = "macos"))]
        let (native_available, reduce_transparency, window_glass) = (false, false, false);
        let new_tab_native_backdrop =
            new_tab && native_available && self.settings.new_tab_background.uses_window_backdrop();
        #[cfg(target_os = "macos")]
        let (window_controls, fullscreen) =
            self._vibrancy.as_ref().map_or((None, false), |backdrop| {
                backdrop.window_controls(self.egui_glow.egui_ctx.zoom_factor())
            });
        // The desktop's start-side buttons take the chrome's window-control
        // space at the top left; its end-side ones sit at the top right.
        #[cfg(all(unix, not(target_os = "macos")))]
        let (start_buttons, end_buttons) = window_buttons::buttons();
        #[cfg(all(unix, not(target_os = "macos")))]
        let window_width_points = state.window.inner_size().width as f32
            / (state.window.scale_factor() as f32 * self.egui_glow.egui_ctx.zoom_factor());
        #[cfg(all(unix, not(target_os = "macos")))]
        let window_controls = window_buttons::rect(
            &state.window,
            start_buttons.len(),
            false,
            window_width_points,
        );
        #[cfg(all(unix, not(target_os = "macos")))]
        let end_controls =
            window_buttons::rect(&state.window, end_buttons.len(), true, window_width_points);
        #[cfg(not(any(target_os = "macos", unix)))]
        let window_controls = None;
        if self.theme_fade.is_some() {
            // egui's own style has to follow the crossfade frame by frame:
            // stock widgets take their colors from there rather than from the
            // palette we hand to `draw`.
            theme::apply(&self.egui_glow.egui_ctx, &palette);
            let done = self
                .theme_fade
                .as_ref()
                .is_some_and(|(_, started)| started.elapsed() >= THEME_FADE);
            if done {
                self.theme_fade = None;
            } else {
                self.request_animation_frame();
            }
        }
        let active_webview = state.active_webview();
        let page_fullscreen = state.page_is_fullscreen();
        let device_pixels_per_css_pixel = active_webview.as_ref().map_or(1.0, |view| {
            view.page_zoom() * view.hidpi_scale_factor().get() * view.pinch_zoom()
        });
        let offscreen = state.rendering_context.clone();
        self.sync_find();
        let find_page = self.state.active_webview().map(|webview| webview.id());
        let find_open = self.find_showing(find_page);
        let mut find_command = None;
        let mut ui_output = None;

        #[cfg(target_os = "macos")]
        let native_overlays = self.glass_overlays.as_ref().is_some_and(|overlays| {
            let size = state.window.inner_size();
            let enabled = palette.translucency == theme::Translucency::LiquidGlass;
            overlays.prepare(&self.egui_glow.egui_ctx, [size.width, size.height], enabled)
        });
        #[cfg(not(target_os = "macos"))]
        let native_overlays = false;

        // Native overlays sample the live webpage directly. The software
        // copy still supplies portable overlays and the new-tab materials.
        let frosting = !native_overlays
            && !new_tab_native_backdrop
            && palette.translucency.is_translucent()
            && matches!(showing, Some((_, TabKind::NewTab | TabKind::Web)));
        let page_changed = self.frosted_for != showing;
        self.frosted_for = showing;
        if page_changed || !frosting {
            self.page_backdrop_texture = None;
        }
        // Consume the last frame's copy, discarding it if the tab has changed.
        if (frosting || page_changed)
            && let Ok(mut backdrop) = self.page_backdrop.lock()
            && let Some(image) = backdrop.take(palette.bg)
            && frosting
            && !page_changed
        {
            self.page_backdrop_texture = Some(theme::Frost::upload(
                &self.egui_glow.egui_ctx,
                "heion-page-backdrop",
                image,
                egui::TextureOptions::LINEAR,
            ));
        }
        let eraser = self.corner_eraser.clone();
        let translucent_window = self.translucent_window;
        // Defer the copy until the paint callback has the page's pixels.
        let capture = (frosting
            && self
                .page_backdrop
                .lock()
                .is_ok_and(|backdrop| backdrop.due()))
        .then(|| self.page_backdrop.clone());
        let palette = match &self.page_backdrop_texture {
            Some(frost) => palette.with_backdrop(Some(theme::Backdrop {
                texture: frost.id(),
                luma: frost.luma(),
                rect: self.page_rect_points,
                reach: 0.0,
                uv: egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                alpha: 1.0,
            })),
            _ => palette,
        };

        // Keep standard controls and their popups on the same appearance as
        // Heion's custom-painted chrome, even when the user overrides the OS.
        let widget_theme = if palette.dark {
            egui::Theme::Dark
        } else {
            egui::Theme::Light
        };
        if self.egui_glow.egui_ctx.theme() != widget_theme {
            self.egui_glow.egui_ctx.set_theme(widget_theme);
        }
        #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
        if let Some(tab) = self.widget_composer.tab
            && !state
                .browser
                .borrow()
                .active_tab()
                .is_some_and(|active| active.id == tab && active.kind == TabKind::NewTab)
        {
            self.close_widget_composer();
        }
        let pull_progress = self.visible_pull_progress(frame_now);
        #[cfg(servo_tooltip)]
        let page_cursor = self.cursor;
        state.sync_accessibility();
        let mut grafted = None;
        self.egui_glow.run(&state.window, |root| {
            #[cfg(servo_tooltip)]
            let page_pointer = page_cursor
                .map(|point| egui::pos2(point.x as f32, point.y as f32) / root.pixels_per_point());
            let settings = &mut self.settings;
            let mut browser = state.browser.borrow_mut();
            let mut controls = state.controls.borrow_mut();
            controls.set_active(active_webview.as_ref().map(WebView::id));
            let mut library = state.library.borrow_mut();
            let mut vault = state.vault.borrow_mut();
            let media = state.media.borrow().clone();
            // Cloned rather than borrowed across the pass: `ui.rs` holds four
            // `RefMut`s already, and a fifth live borrow is one more way to
            // meet the panic in `AppState::sync`.
            let status = state.status_text.borrow().clone();
            // Same reason: a snapshot rather than a `Ref` held across the pass.
            // Time is read here, once, rather than by the chrome — `ui.rs`
            // reads no clock, and the wake that brings us here was scheduled
            // off `next_deadline` below.
            let (toasts, toast_count, toasts_open) = {
                let held = state.toasts.borrow();
                // `frame_now` rather than a fresh reading: the wake scheduled
                // further down must agree with what was drawn here. Two
                // readings straddle the whole draw pass and the engine's paint,
                // so a toast that expires in between is painted and then never
                // woken for — and sits over the page until unrelated input.
                (held.view(frame_now), held.count(), held.is_open())
            };
            let mut chrome = ui::ChromeContext {
                page_fullscreen,
                browser: &mut browser,
                controls: &mut controls,
                library: &mut library,
                vault: &mut vault,
                media: &media,
                media_webview: state.media_webview.get(),
                settings,
                palette,
                window_controls,
                sidebar_presence: 0.0,
                device_pixels_per_css_pixel,
                #[cfg(servo_tooltip)]
                page_pointer,
                native_glass: ui::NativeGlass {
                    vibrancy_available: native_available,
                    reduce_transparency,
                    window_backdrop: window_glass,
                    new_tab_backdrop: new_tab_native_backdrop,
                    ..Default::default()
                },
                favicons: &self.favicons,
                saved_favicons: &self.saved_favicons,
                wallpaper: &self.wallpaper,
                #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
                widget_composer: &mut self.widget_composer,
                downloads: &self.downloads,
                updates: &self.update_snapshot,
                capture: capture.clone(),
                crossing: self.crossing.as_ref(),
                status: status.as_deref(),
                notifications: crate::notifications::View {
                    visible: &toasts,
                    count: toast_count,
                    open: toasts_open,
                },
            };
            let output = ui::draw(root, &mut chrome);
            #[cfg(all(unix, not(target_os = "macos")))]
            {
                if let Some(rect) = window_controls {
                    window_buttons::show(
                        root.ctx(),
                        &state.window,
                        &start_buttons,
                        rect,
                        &palette,
                        self.controls_opacity.get(),
                        &state.quit_requested,
                    );
                }
                // Always shown, over the page as well: GNOME keeps its close
                // button in sight.
                if let Some(rect) = end_controls {
                    window_buttons::show(
                        root.ctx(),
                        &state.window,
                        &end_buttons,
                        rect,
                        &palette,
                        1.0,
                        &state.quit_requested,
                    );
                }
            }
            #[cfg(all(unix, not(target_os = "macos")))]
            if window_rounded {
                window_outline(root.ctx());
            }
            pull_refresh::paint(root, output.content_rect, &palette, pull_progress);
            if find_open && !output.settings_open {
                find_command = find::show(root, output.content_rect, &palette, &mut self.find);
            }
            drop(browser);
            drop(controls);
            drop(library);
            drop(vault);

            let content_rect = output.content_rect;
            let scale = root.pixels_per_point();
            // Whether the page arrived as a blit, and so had its corners cut
            // out of the framebuffer. The masks that round them off are drawn
            // at the chrome's own tint now, which is right over the
            // transparency the cut leaves and wrong over anything else — an
            // internal page draws itself with rounded corners already, so
            // masking it would only lay a second tint over its own.
            let mut blitted = false;
            if !output.settings_open
                && let Some(webview) = &active_webview
            {
                let size = PhysicalSize::new(
                    (output.webview_size.x * scale).round().max(1.0) as u32,
                    (output.webview_size.y * scale).round().max(1.0) as u32,
                );
                let current_size = webview.size();
                let resized = size.width != current_size.width as u32
                    || size.height != current_size.height as u32;
                if resized {
                    // Also resizes the offscreen context, which must stay
                    // sized to exactly the content viewport.
                    webview.resize(size);
                }
                // Keep the last page texture during chrome-only animation.
                let frame_ready = state.page_frame_ready.replace(false);
                if frame_ready || resized || self.painted_webview != Some(webview.id()) {
                    webview.paint();
                    self.painted_webview = Some(webview.id());
                }

                // Blit the page under all chrome widgets. Only when a live
                // webview exists — otherwise the FBO holds a stale frame.
                offscreen.prepare_for_rendering();
                // SAFETY: Servo has bound the shared offscreen context's page FBO.
                // The page is copied during paint, before applying tab or resize actions.
                let page = unsafe { gl.get_parameter_framebuffer(glow::DRAW_FRAMEBUFFER_BINDING) };
                if let Some(page) = page {
                    root.layer_painter(LayerId::background())
                        .add(egui::PaintCallback {
                            rect: content_rect,
                            callback: Arc::new(CallbackFn::new(move |info, painter| {
                                let clip = info.viewport_in_pixels();
                                let x = clip.left_px;
                                let y = clip.from_bottom_px;
                                compositor::blit(
                                    painter.gl(),
                                    page,
                                    compositor::page_crop(
                                        size.height as i32,
                                        clip.width_px,
                                        clip.height_px,
                                    ),
                                    [x, y, x + clip.width_px, y + clip.height_px],
                                );
                            })),
                        });

                    // And immediately after it, while the page is the only
                    // thing on the framebuffer, take the blurred copy the
                    // chrome frosts itself against. Ordered here on
                    // purpose: a frame later and it would contain the
                    // cards, which would then be frosting against
                    // themselves.
                    // And the corners come out of it, so the chrome can
                    // be drawn back over transparency rather than over the
                    // page. Ordered after the copy so the copy is of the
                    // page as the engine drew it.
                    if let Some(capture) = &capture {
                        backdrop::capture_into(
                            &root.layer_painter(LayerId::background()),
                            content_rect,
                            capture,
                        );
                    }
                    // Only where a hole shows a backdrop. On an opaque window
                    // the destination-out pass takes the colour with it and
                    // leaves black, which is worse than the square corner it
                    // was cutting away — there, the mask below is drawn opaque
                    // over the page instead.
                    if translucent_window && !page_fullscreen {
                        backdrop::cut_corners_into(
                            &root.layer_painter(LayerId::background()),
                            content_rect,
                            // The eraser walks the framebuffer's own corners,
                            // whose origin is at the bottom left: south-west,
                            // south-east, north-west, north-east.
                            {
                                let [nw, ne, se, sw] = theme::content_corner_radii(&palette);
                                [sw, se, nw, ne]
                            },
                            &eraser,
                        );
                    }
                    blitted = true;
                }
            }
            // Rounded-corner masks and border, drawn over the blit.
            let new_tab_without_frame = new_tab_native_backdrop
                || (new_tab && ui::new_tab_fills_native_window(root, output.page_rect));
            // Where the card's round corners are the window's own, a rounded
            // Linux window erases them itself. An opaque mask there first
            // leaves its colour in the erase's antialiasing, a grey rim
            // round every corner.
            #[cfg(all(unix, not(target_os = "macos")))]
            let window_cuts_corners =
                window_rounded && (palette.fills_window || palette.appearance.seam.closes_gap());
            #[cfg(not(all(unix, not(target_os = "macos"))))]
            let window_cuts_corners = false;
            ui::finish_content_frame(
                root,
                content_rect,
                &palette,
                if !blitted || page_fullscreen || window_cuts_corners {
                    ui::Corners::NoMask
                } else if translucent_window {
                    ui::Corners::Cut
                } else {
                    ui::Corners::Masked
                },
                ui::CardFrame {
                    backdrop_tint: ui::window_chrome_tint(
                        &palette,
                        window_glass,
                        settings.sidebar_material,
                    ),
                    border: settings.content_border && !new_tab_without_frame && !page_fullscreen,
                    shadow: (settings.content_shadow && !new_tab_without_frame && !page_fullscreen)
                        .then_some(settings.content_shadow_amount),
                },
            );

            // The page's accessibility tree hangs from a node over the page,
            // which places its device-pixel bounds in the window.
            if let Some(webview) = &active_webview
                && let Some(tree_id) = webview.accesskit_tree_id()
                && !output.settings_open
            {
                let id = egui::Id::unique(("heion_page_accessibility", webview.id()));
                let rect = output.content_rect;
                root.interact(rect, id, egui::Sense::hover());
                let scale = f64::from(root.pixels_per_point()).recip();
                let built = root.ctx().accesskit_node_builder(id, |node| {
                    node.set_tree_id(tree_id);
                    node.set_transform(egui::accesskit::Affine::new([
                        scale,
                        0.0,
                        0.0,
                        scale,
                        f64::from(rect.min.x),
                        f64::from(rect.min.y),
                    ]));
                });
                grafted = built.map(|()| tree_id);
            }

            ui_output = Some(output);
        });
        // egui has handed AccessKit this pass's tree, graft included, so the
        // page's own updates can follow. Updates for any other tree belong to
        // a page no longer on screen, which nothing would graft: AccessKit
        // refuses those outright.
        let updates = std::mem::take(&mut *state.pending_accesskit_updates.borrow_mut());
        if let Some(adapter) = self.egui_glow.egui_winit.accesskit.as_mut() {
            for update in updates {
                if Some(update.tree_id) == grafted {
                    adapter.update_if_active(|| update);
                }
            }
        }

        use glow::HasContext as _;
        let size = [window_size.width, window_size.height];
        if self
            .composition
            .as_ref()
            .is_none_or(|frame| frame.size != size)
        {
            if let Some(old) = self.composition.take() {
                old.destroy(&gl);
            }
            self.composition = compositor::ColorTarget::new(&gl, size);
        }
        // With limited GPU memory the ordinary window target is still usable.
        state.window_rendering_context.prepare_for_rendering();
        // SAFETY: the rendering context is current. Both the clear and subsequent
        // paint callbacks target our private colour buffer when available.
        unsafe {
            if let Some(frame) = &self.composition {
                gl.bind_framebuffer(glow::FRAMEBUFFER, Some(frame.framebuffer));
            }
            gl.disable(glow::SCISSOR_TEST);
            gl.color_mask(true, true, true, true);
            gl.clear_color(0.0, 0.0, 0.0, 0.0);
            gl.clear(glow::COLOR_BUFFER_BIT);
        }
        self.egui_glow.paint(&state.window);

        // Downloads the user allowed in the pass just drawn. Started here
        // rather than inside it, because the UI pass holds `controls` borrowed
        // and starting one wants the browser state too.
        #[cfg(feature = "engine-downloads")]
        {
            let accepted = state.controls.borrow_mut().take_accepted();
            if !accepted.is_empty() {
                for mut offer in accepted {
                    self.downloads.accept_from_engine(
                        &mut offer.response,
                        &offer.filename,
                        self.animation_waker.0.clone(),
                    );
                }
                let tab_id = state.browser.borrow_mut().find_or_create_downloads_tab();
                state.activate_tab(tab_id);
            }
        }

        // Logins the user chose to save from the prompt after signing in.
        for login in state.controls.borrow_mut().take_saving() {
            let outcome =
                state
                    .vault
                    .borrow_mut()
                    .set(&login.host, &login.username, &login.password);
            if let Err(why) = outcome {
                log::warn!("could not save the login for {}: {why}", login.host);
            }
        }

        #[cfg(target_os = "macos")]
        let mut native_geometry = None;
        if let Some(output) = ui_output {
            self.content_rect_points = output.content_rect;
            self.page_rect_points = output.page_rect;
            self.sidebar_overlay = output.sidebar_overlay;
            self.sidebar_bounds = output.sidebar_bounds;
            self.controls_open = output.controls_open;
            self.settings_open = output.settings_open;
            let scale = self.egui_glow.egui_ctx.pixels_per_point();
            let cursor = self.cursor_points(scale);
            if self.hovered_webview.is_some()
                && (self.hovered_webview != active_webview
                    || (self.pointer_owner != PointerOwner::Page
                        && !cursor.is_some_and(|point| self.pointer_hits_page(point))))
            {
                self.leave_webview();
            }
            #[cfg(any(target_os = "macos", unix))]
            {
                #[cfg(not(target_os = "macos"))]
                let fullscreen = state.window.fullscreen().is_some();
                let ctx = &self.egui_glow.egui_ctx;
                let zoom = ctx.zoom_factor();
                let controls_over_page = !fullscreen
                    && !output.settings_open
                    && active_webview.is_some()
                    && window_controls.is_some_and(|rect| {
                        output.content_rect.intersects(rect)
                            && !output
                                .sidebar_overlay
                                .is_some_and(|sidebar| sidebar.contains_rect(rect))
                    });
                self.controls_hover_rect = window_controls
                    .filter(|_| controls_over_page)
                    .map(|rect| rect.expand(8.0 / zoom));
                let controls_hovered = self
                    .controls_hover_rect
                    .is_some_and(|rect| cursor.is_some_and(|point| rect.contains(point)));
                let opacity = ctx.animate_bool_with_time(
                    egui::Id::unique("native_window_controls_visible"),
                    !controls_over_page || controls_hovered,
                    palette.material.animation.min(0.16),
                );
                #[cfg(target_os = "macos")]
                {
                    native_geometry = Some((output.native_glass, zoom, opacity));
                }
                // Drawn by Heion on Linux, next frame, at this opacity.
                #[cfg(not(target_os = "macos"))]
                self.controls_opacity.set(opacity);
            }
            state
                .content_origin
                .set((output.content_rect.min.x, output.content_rect.min.y));
            // Debug-only, and only when asked: go somewhere so the picture at
            // the end of this frame lands in the middle of a page transition.
            // Here rather than at the top of the redraw, because *here* is
            // where a real action lands — after the pass that built this
            // frame's shapes, so the frame about to be painted is still the
            // page being left. Applying it any earlier photographs the page
            // that is arriving crossing over itself. See `shot.rs`.
            if let Some(shot) = &mut self.shot
                && let Some(url) = shot.navigate()
            {
                self.draining = true;
                self.apply_action(UiAction::Navigate(url));
                self.draining = false;
            }
            if self.shot.as_ref().is_some_and(crate::shot::Shot::cycle) {
                self.draining = true;
                self.apply_action(UiAction::ToggleSidebar);
                self.draining = false;
            }
            if self.shot.is_some()
                && let Some(section) = crate::shot::settings_section()
                    .and_then(|index| crate::state::SettingsSection::ALL.get(index))
            {
                self.state.browser.borrow_mut().settings_section = *section;
            }
            if self.shot.as_ref().is_some_and(crate::shot::Shot::new_space) {
                self.draining = true;
                self.apply_action(UiAction::NewWorkspace);
                self.draining = false;
            }
            self.draining = true;
            for action in output.actions {
                self.apply_action(action);
            }
            self.draining = false;
            if let Some(command) = find_command.take() {
                self.apply_find(command);
            }
        }
        // Nothing else will wake the loop when a notification's time is up, or
        // while one is still growing out of the bell.
        {
            let toasts = state.toasts.borrow();
            if palette.material.animation > 0.0 && toasts.morphing(frame_now) {
                self.request_animation_frame();
            }
            if let Some(deadline) = toasts.next_deadline(frame_now) {
                self.pending_repaint_at = Some(
                    self.pending_repaint_at
                        .map_or(deadline, |at| at.min(deadline)),
                );
            }
        }
        if !state.browser.borrow_mut().save_session() {
            self.repaint_at.request(std::time::Duration::from_secs(1));
        }
        if state.library.borrow().needs_save()
            && self.library_saved_at.elapsed() > std::time::Duration::from_secs(10)
        {
            state.library.borrow_mut().save();
            self.library_saved_at = std::time::Instant::now();
        }

        // Actions can re-enter the engine or open an AppKit panel. Rebind the
        // window after them and publish the whole composition in a single copy.
        if state.window_rendering_context.make_current().is_err() {
            return;
        }
        state.window_rendering_context.prepare_for_rendering();
        if let Some(frame) = &self.composition {
            let full = [0, 0, size[0] as i32, size[1] as i32];
            compositor::blit(&gl, frame.framebuffer, full, full);
        }
        #[cfg(all(unix, not(target_os = "macos")))]
        if self.window_shadow.is_some() {
            round_window_corners(
                &gl,
                &self.corner_eraser,
                size,
                window_rounded
                    .then(|| theme::LINUX_WINDOW_RADIUS * state.window.scale_factor() as f32),
            );
        }
        // The picture of a page on its way out, taken in the one moment it can
        // be: the chrome has just been painted, the framebuffer still holds the
        // page the reader is leaving, and the buffers have not swapped. The
        // action that starts a crossing was applied long before this, which is
        // why it only left a note.
        if let Some(wanted) = self.crossing_wanted.take() {
            // egui's, not the window's: `pixels_per_point` is
            // `zoom_factor * scale_factor`, and `was` is an egui rect in
            // points. Every other point-to-pixel conversion in this file
            // already uses it; with the raw scale factor a zoomed chrome
            // photographs the wrong rectangle.
            let scale = self.egui_glow.egui_ctx.pixels_per_point();
            let size = state.window.inner_size();
            let was = wanted.was;
            // GL's origin is the bottom left and egui's is the top, so the
            // rectangle has to be turned over before it is asked for.
            let top = (was.min.y * scale).round() as i32;
            let height = (was.height() * scale).round() as i32;
            let source = [
                (was.min.x * scale).round() as i32,
                (size.height as i32 - top - height).max(0),
                (was.width() * scale).round() as i32,
                height,
            ];
            // Only the dissolve wants a defocused page; the other three want
            // to be able to read theirs while it moves.
            self.crossing_copier
                .soften_by(transition::defocus(wanted.seam));
            self.crossing_copier.capture(
                state.window_rendering_context.glow_gl_api().as_ref(),
                source,
            );
            let ground = crate::theme::page_base(&self.palette());
            if let Some(image) = self.crossing_copier.take(ground) {
                let page = self.egui_glow.egui_ctx.load_texture(
                    "heion-crossing",
                    image,
                    egui::TextureOptions::LINEAR,
                );
                self.crossing = Some(transition::Crossing::new(
                    page,
                    was,
                    wanted.seen,
                    wanted.seam,
                    wanted.way,
                    wanted.motion,
                ));
            }
            state.window.request_redraw();
        }
        if self
            .crossing
            .as_ref()
            .is_some_and(transition::Crossing::done)
        {
            self.crossing = None;
            state.window.request_redraw();
        }
        // Before the swap: after it the back buffer holds whatever the driver
        // feels like, which here is the frame before last.
        if let Some(shot) = &mut self.shot {
            let size = state.window.inner_size();
            if shot.tick(
                state.window_rendering_context.glow_gl_api().as_ref(),
                (size.width, size.height),
            ) {
                state.quit_requested.set(true);
            }
            state.window.request_redraw();
        }
        // Submit the completed GL command stream before surfman publishes its
        // IOSurface. Core Animation samples that surface in a separate process.
        // Commit native glass and the framebuffer together so the effect
        // always samples the backdrop from the same frame.
        #[cfg(target_os = "macos")]
        {
            use objc2_quartz_core::CATransaction;
            // SAFETY: the window OpenGL context is still current.
            unsafe { gl.flush() };
            CATransaction::begin();
            CATransaction::setDisableActions(true);
            if let Some((ref native, zoom, _)) = native_geometry
                && let Some(backdrop) = &self._vibrancy
            {
                let shared_frost = native.new_tab_backdrop && !native.window_backdrop;
                backdrop.update_sidebar(
                    native
                        .sidebar
                        .filter(|_| !native.sidebar_captured && !shared_frost),
                    zoom,
                );
                backdrop.update_address(native.address, zoom);
            }
            if let Some(backdrop) = &self._vibrancy {
                backdrop.update_window_backdrop(
                    window_glass,
                    new_tab_native_backdrop,
                    self.settings.sidebar_material.is_glass(),
                    palette,
                );
            }
            if let Some(overlays) = &mut self.glass_overlays {
                overlays.present(&self.egui_glow.egui_ctx);
            }
            if let Some((_, _, opacity)) = native_geometry
                && let Some(backdrop) = &self._vibrancy
            {
                backdrop.update_window_controls(opacity);
            }
        }
        #[cfg(all(unix, not(target_os = "macos")))]
        if let Some(shadow) = &mut self.window_shadow {
            shadow.update(&state.window, window_rounded);
        }
        state.window.pre_present_notify();
        state.window_rendering_context.present();
        #[cfg(target_os = "macos")]
        {
            // Surfman's inner transaction swaps the surface and waits for vblank.
            // Its layer and our glass are still held by the outer transaction.
            // Finish any outstanding GPU writes before WindowServer can sample
            // either image, after allowing the GPU to work through that wait.
            // SAFETY: surfman leaves the same window GL context current.
            unsafe { gl.finish() };
            objc2_quartz_core::CATransaction::commit();
        }

        // Include repaint requests from native overlays made during painting.
        let egui_deadline = self.repaint_at.take();
        if self.egui_glow.egui_ctx.requested_repaint_last_pass()
            || egui_deadline.is_some_and(|deadline| deadline <= std::time::Instant::now())
        {
            self.request_animation_frame();
        } else if let Some(deadline) = egui_deadline {
            self.pending_repaint_at = Some(
                self.pending_repaint_at
                    .map_or(deadline, |at| at.min(deadline)),
            );
        }
    }

    /// Put to sleep the background tabs that have gone unseen for as long as
    /// the reader asked, checking once a minute, and wake for the next check.
    fn sleep_idle_tabs(&mut self, now: std::time::Instant) {
        const EVERY: std::time::Duration = std::time::Duration::from_secs(60);
        let minutes = self.settings.suspend_tabs_after;
        if minutes == 0 {
            return;
        }
        if now.saturating_duration_since(self.tabs_checked_at) >= EVERY {
            self.tabs_checked_at = now;
            let idle = self.state.browser.borrow().idle_tabs(
                std::time::Duration::from_secs(u64::from(minutes) * 60),
                now.saturating_duration_since(self.launched_at),
            );
            if !idle.is_empty() {
                self.state.suspend_tabs(&idle);
            }
        }
        let next = self.tabs_checked_at + EVERY;
        self.pending_repaint_at = Some(self.pending_repaint_at.map_or(next, |at| at.min(next)));
    }

    fn request_animation_frame(&mut self) {
        // Surfman already waits for the display's next swap interval when
        // presenting on macOS. A second display-link wait here halves the
        // number of frames an animation can present.
        if cfg!(target_os = "macos") {
            self.state.window.request_redraw();
            return;
        }
        if self.animation_pending {
            return;
        }
        if let Some(driver) = self.state.window_rendering_context.refresh_driver() {
            self.animation_pending = true;
            let proxy = self.animation_waker.0.clone();
            driver.observe_next_frame(Box::new(move || {
                let _ = proxy.send_event(WakerEvent::AnimationFrame);
            }));
        } else {
            self.state.window.request_redraw();
        }
    }

    /// Ask for a picture of the page on its way out.
    ///
    /// Recorded rather than taken: the only moment the framebuffer holds the
    /// departing page *and* still holds it is after the chrome has been painted
    /// and before the buffers are swapped, and actions are applied well before
    /// that. See `redraw`'s tail.
    fn want_crossing(&mut self, way: transition::Way) {
        // Only from inside the redraw's own action drain.
        //
        // The note is cashed at the end of a redraw, on the reasoning that the
        // frame just painted is still the page being left — which is true only
        // because the drain runs *after* the pass that built that frame's
        // shapes. An action applied from an event handler (a keyboard
        // shortcut, a swipe, an open-url from the platform) is applied before
        // any pass at all, so the next frame paints the page that has already
        // arrived and photographing it crosses a page over itself.
        //
        // A hard cut is the right answer there. It is what happened before any
        // of this existed, and it is a great deal better than a transition
        // that animates the wrong picture.
        if !self.draining {
            return;
        }
        // One at a time. A second crossing armed while one is in flight would
        // photograph the first one's own overlay — the copy is painted into
        // the very framebuffer the next copy is read from — and blend two
        // departing pages into one ghost. The second navigation cuts instead.
        if self.crossing.is_some() {
            self.crossing = None;
            return;
        }
        let palette = self.palette();
        if !self.animations_allowed()
            || !transition::Crossing::wanted(&palette)
            || self.page_rect_points.width() < 1.0
        {
            return;
        }
        self.crossing_wanted = Some(transition::Wanted {
            seam: palette.appearance.seam,
            way,
            was: self.page_rect_points,
            seen: self.content_rect_points,
            motion: palette.appearance.motion,
        });
    }

    fn apply_action(&mut self, action: UiAction) {
        let state = self.state.clone();
        // What is about to replace the page, and which way it is going. A
        // crossing is asked for once, here, rather than at the eight places
        // that can start one — and every one of them either loads something in
        // this tab or shows a different tab, which are the same thing from the
        // page's point of view.
        //
        // Gated on the navigation actually happening, not on the action's
        // name. Clicking the tab you are already on pushes `SelectTab`, the
        // back gesture pushes `Back` whether or not there is anything behind
        // you, and `Open*` on the page already open is a no-op — and a page
        // that slides out to reveal itself says "you went somewhere" when
        // nothing happened.
        let going = match &action {
            UiAction::Back | UiAction::Forward => {
                let forward = matches!(action, UiAction::Forward);
                state
                    .active_webview()
                    .is_some_and(|webview| {
                        if forward {
                            webview.can_go_forward()
                        } else {
                            webview.can_go_back()
                        }
                    })
                    .then_some(if forward {
                        transition::Way::On
                    } else {
                        transition::Way::Back
                    })
            },
            UiAction::SelectTab(id) => {
                (state.browser.borrow().active_tab != Some(*id)).then_some(transition::Way::On)
            },
            UiAction::OpenSettings
            | UiAction::OpenSettingsSection(_)
            | UiAction::OpenHistory
            | UiAction::OpenDownloads
            | UiAction::OpenUpdates
            | UiAction::OpenTabManager => {
                let kind = state.browser.borrow().active_tab().map(|tab| tab.kind);
                let already = match action {
                    UiAction::OpenSettings | UiAction::OpenSettingsSection(_) => {
                        Some(TabKind::Settings)
                    },
                    UiAction::OpenHistory => Some(TabKind::History),
                    UiAction::OpenDownloads => Some(TabKind::Downloads),
                    UiAction::OpenTabManager => Some(TabKind::Tabs),
                    _ => Some(TabKind::Updates),
                };
                (kind != already).then_some(transition::Way::On)
            },
            UiAction::OpenTrouble(trouble, _) => {
                let kind = state.browser.borrow().active_tab().map(|tab| tab.kind);
                (kind != Some(TabKind::Trouble(*trouble))).then_some(transition::Way::On)
            },
            UiAction::Navigate(_) | UiAction::OpenAddress(_) | UiAction::NewTab { .. } => {
                Some(transition::Way::On)
            },
            _ => None,
        };
        if let Some(way) = going {
            self.want_crossing(way);
        }
        match action {
            // A new tab is the new tab page first, with the address bar
            // growing out of the address field over it to type into. Typing
            // takes the page where it was asked to go; Escape leaves the new
            // tab page in front.
            UiAction::OpenCommand(ui::CommandMode::NewTab)
                if self.settings.new_tab_page == NewTabPage::HeionPage
                    && self.settings.seen_setup
                    && state.controls.borrow().is_empty() =>
            {
                self.want_crossing(transition::Way::On);
                let tab_id = {
                    let mut browser = state.browser.borrow_mut();
                    let workspace = browser.active_workspace;
                    browser.add_heion_page(workspace)
                };
                state.activate_tab(tab_id);
                let ctx = &self.egui_glow.egui_ctx;
                let origin = ui::address_pill_rect(ctx).unwrap_or_else(|| {
                    let screen = ctx.content_rect();
                    egui::Rect::from_center_size(
                        egui::pos2(screen.center().x, screen.top() + 40.0),
                        egui::vec2(240.0, 36.0),
                    )
                });
                state.browser.borrow_mut().command_bar = Some(ui::CommandBar::from_new_tab(origin));
                state.window.request_redraw();
            },
            UiAction::OpenCommand(_) | UiAction::OpenCommandFrom(_) => {
                if self.settings.seen_setup && state.controls.borrow().is_empty() {
                    let mut browser = state.browser.borrow_mut();
                    let bar = match action {
                        UiAction::OpenCommand(mode) => {
                            ui::CommandBar::new(mode, &browser.address_bar)
                        },
                        UiAction::OpenCommandFrom(rect) => ui::CommandBar::from_new_tab(rect),
                        _ => unreachable!(),
                    };
                    browser.command_bar = Some(bar);
                    state.window.request_redraw();
                }
            },
            UiAction::OpenAddress(address) => {
                if let Ok(url) = Url::parse(&address) {
                    if crate::state::is_internal_scheme(url.scheme()) {
                        self.apply_action(UiAction::Navigate(address));
                    } else {
                        let mut browser = state.browser.borrow_mut();
                        let workspace = browser.active_workspace;
                        let tab = browser.add_tab(workspace, address);
                        drop(browser);
                        state.open_tab(tab, url);
                    }
                }
            },
            UiAction::Navigate(address) => {
                let Ok(url) = Url::parse(&address) else {
                    return;
                };
                // Internal Heion URLs never go to the engine. All
                // four of them: every one is shown in the address bar, so
                // every one has to be something you can type back into it.
                // History and the new tab page both used to open Settings.
                if crate::state::is_internal_scheme(url.scheme()) {
                    let page = url.as_str();
                    // The four trouble pages first, and by their authority
                    // rather than by a substring: they carry a query, and
                    // `contains` on a whole address is a rule that quietly
                    // stops holding the moment one of them names a host.
                    if let Some(trouble) = crate::trouble::Trouble::from_url(page) {
                        self.apply_action(UiAction::OpenTrouble(trouble, page.to_owned()));
                    } else if url.host_str() == Some("tabs") {
                        self.apply_action(UiAction::OpenTabManager);
                    } else if url.host_str() == Some("updates") {
                        self.apply_action(UiAction::OpenUpdates);
                    } else if page.contains("downloads") {
                        self.apply_action(UiAction::OpenDownloads);
                    } else if page.contains("history") {
                        self.apply_action(UiAction::OpenHistory);
                    } else if page.contains("newtab") {
                        let workspace = state.browser.borrow().active_workspace;
                        self.apply_action(UiAction::NewTab { workspace });
                    } else {
                        self.apply_action(UiAction::OpenSettings);
                    }
                    return;
                }
                // No URL heuristic needed any more: the engine offers us any
                // response it cannot render, with the real Content-Disposition
                // filename, via notify_unsupported_response.
                // Navigating from the settings tab opens a new web tab; the
                // heion://newtab page navigates in place (open_tab converts it
                // to a web tab below).
                let active_is_settings = state
                    .browser
                    .borrow()
                    .active_tab()
                    .is_some_and(|tab| tab.kind == TabKind::Settings);
                if active_is_settings {
                    let workspace = state.browser.borrow().active_workspace;
                    let tab_id = state.browser.borrow_mut().add_tab(workspace, url.as_str());
                    state.open_tab(tab_id, url);
                    return;
                }
                // The tab's own webview, even under a page saying its last
                // load failed, so trying again keeps the tab's history.
                if let Some(webview) = state.active_tab_webview() {
                    webview.load(url);
                    return;
                }
                let active_tab = state.browser.borrow().active_tab;
                if let Some(tab_id) = active_tab {
                    state.open_tab(tab_id, url);
                }
            },
            UiAction::Back => {
                if let Some(webview) = state.active_tab_webview()
                    && webview.can_go_back()
                {
                    webview.go_back(1);
                }
            },
            UiAction::Forward => {
                if let Some(webview) = state.active_tab_webview()
                    && webview.can_go_forward()
                {
                    webview.go_forward(1);
                }
            },
            UiAction::Reload => {
                if let Some(webview) = state.active_tab_webview() {
                    webview.reload();
                    state.window.request_redraw();
                    return;
                }
                if state
                    .browser
                    .borrow()
                    .active_tab()
                    .is_some_and(|tab| tab.kind == TabKind::NewTab)
                {
                    self.photo_refresh.request();
                    state.window.request_redraw();
                    return;
                }
                // A trouble page has no webview to reload — it *is* what
                // happened instead of one. Reloading it means trying the site
                // again, which is the whole point of the page, so the address
                // it is carrying is where reload goes.
                let again = {
                    let browser = state.browser.borrow();
                    browser
                        .active_tab()
                        .filter(|tab| matches!(tab.kind, TabKind::Trouble(_)))
                        .and_then(|tab| crate::trouble::retry_target(&tab.url))
                };
                if let Some(url) = again {
                    self.apply_action(UiAction::Navigate(url));
                }
            },
            UiAction::SelectTab(tab_id) => {
                let webview_missing_url = {
                    let browser = state.browser.borrow();
                    browser
                        .tab(tab_id)
                        .filter(|tab| tab.kind == TabKind::Web && tab.webview.is_none())
                        .map(|tab| tab.url.clone())
                };
                match webview_missing_url {
                    Some(url) => {
                        let url = ui::normalize_url(&url, self.settings.search_engine);
                        if let Ok(url) = Url::parse(&url) {
                            state.open_tab(tab_id, url);
                        }
                    },
                    None => state.activate_tab(tab_id),
                }
            },
            UiAction::NewTab { workspace } => match self.settings.new_tab_page {
                NewTabPage::HeionPage => {
                    let tab_id = state.browser.borrow_mut().add_heion_page(workspace);
                    state.activate_tab(tab_id);
                },
                NewTabPage::Homepage => {
                    let page = self.settings.homepage.clone();
                    let tab_id = state.browser.borrow_mut().add_tab(workspace, page.as_str());
                    if let Ok(url) = Url::parse(&page) {
                        state.open_tab(tab_id, url);
                    }
                },
            },
            UiAction::ToggleSidebar => {
                self.settings.layout = self.settings.layout.toggled();
                self.settings.save();
                state.window.request_redraw();
            },
            UiAction::SavePassword => {
                let (site, username, password) = {
                    let browser = state.browser.borrow();
                    browser.password_draft.clone()
                };
                let outcome = state.vault.borrow_mut().set(&site, &username, &password);
                let mut browser = state.browser.borrow_mut();
                browser.password_notice = match outcome {
                    Ok(()) => {
                        browser.password_draft = Default::default();
                        l10n::message("password-saved", [("site", site.into())])
                    },
                    Err(why) => why,
                };
                state.window.request_redraw();
            },
            UiAction::RemovePassword(site, username) => {
                state.vault.borrow_mut().remove(&site, &username);
                state.window.request_redraw();
            },
            // Every password in plaintext: written only where the user
            // chooses, through the system's save dialog, which asks before
            // replacing anything.
            UiAction::ExportPasswords => {
                self.pick_save_path(Picked::PasswordExport, "heion-passwords.json");
            },
            UiAction::ImportWallpaper => {
                if !self.wallpaper.busy {
                    self.pick_file(Picked::Wallpaper);
                }
            },
            #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
            UiAction::GenerateWallpaper => {
                if !self.wallpaper.busy {
                    self.wallpaper.error = None;
                    self.wallpaper.busy =
                        macos_sheet::open_wallpaper(&state.window, self.animation_waker.0.clone());
                    if !self.wallpaper.busy {
                        self.wallpaper.error = Some(newtab_wallpaper::Error::Unavailable);
                    }
                }
                state.window.request_redraw();
            },
            #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
            UiAction::OpenWidgetComposer { speak } => {
                self.widget_composer.tab = state.browser.borrow().active_tab().map(|tab| tab.id);
                self.widget_composer.focus_prompt = !speak;
                if speak {
                    self.start_widget_dictation();
                }
                state.window.request_redraw();
            },
            #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
            UiAction::StartWidgetDictation => self.start_widget_dictation(),
            #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
            UiAction::StopWidgetDictation => {
                use widget_composer::Dictation;
                if self.widget_composer.dictation == Some(Dictation::Starting) {
                    macos_sheet::cancel_widget_dictation();
                    self.widget_composer.dictation = None;
                    self.widget_composer.ticket = self.widget_composer.ticket.wrapping_add(1);
                    self.widget_composer.focus_prompt = true;
                } else if self.widget_composer.dictation == Some(Dictation::Listening) {
                    self.widget_composer.dictation = Some(Dictation::Finishing);
                    macos_sheet::stop_widget_dictation();
                }
                state.window.request_redraw();
            },
            #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
            UiAction::GenerateWidget => {
                let composer = &mut self.widget_composer;
                if !composer.busy() {
                    composer.preview = None;
                    composer.issue = None;
                    composer.generation = macos_sheet::generate_widget(
                        composer.prompt.trim(),
                        composer.ticket,
                        self.animation_waker.0.clone(),
                    );
                    if !composer.generation {
                        composer.issue = Some("newtab-widget-generation-failed");
                    }
                }
                state.window.request_redraw();
            },
            #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
            UiAction::SaveCustomWidget => {
                if let Some(preview) = self.widget_composer.preview.as_ref() {
                    if let Some(id) = newtab_custom::insert(&mut self.settings, preview) {
                        self.settings.new_tab_show_widgets = true;
                        self.settings.save();
                        self.close_widget_composer();
                        newtab::reveal_created(&self.egui_glow.egui_ctx, id);
                    } else {
                        self.widget_composer.issue = Some("newtab-widget-creation-failed");
                    }
                }
                state.window.request_redraw();
            },
            #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
            UiAction::CloseWidgetComposer => {
                self.close_widget_composer();
                state.window.request_redraw();
            },
            UiAction::ImportPasswords => self.pick_file(Picked::Passwords),
            UiAction::ImportBookmarks => self.pick_file(Picked::Bookmarks),
            UiAction::ChooseDownloadsFolder => self.pick_folder(Picked::DownloadsFolder),
            UiAction::ChooseProfilePhoto(id) => {
                self.photo_for = Some(id);
                self.pick_file(Picked::ProfilePhoto);
            },
            UiAction::GenerateProfilePhoto(id) => {
                #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
                {
                    self.photo_for = Some(id);
                    macos_sheet::open_profile_photo(&state.window, self.animation_waker.0.clone());
                }
                #[cfg(not(all(target_os = "macos", target_arch = "aarch64")))]
                let _ = id;
            },
            UiAction::ResetDownloadsFolder => {
                self.settings.downloads_folder = None;
                downloads::set_folder(None);
                self.settings.save();
            },
            UiAction::ExportBookmarks => {
                let path =
                    downloads::unique_path(&downloads::downloads_dir(), "heion-bookmarks.html");
                let file = {
                    let browser = state.browser.borrow();
                    let library = state.library.borrow();
                    let root =
                        bookmarks::collect(&browser, &library, l10n::text("common-favourites"));
                    (bookmarks::count(&root), bookmarks::render(&root))
                };
                state.browser.borrow_mut().bookmark_notice = match std::fs::write(&path, file.1) {
                    Ok(()) => l10n::message(
                        "bookmarks-exported",
                        [
                            ("count", file.0.into()),
                            ("path", path.display().to_string().into()),
                        ],
                    ),
                    Err(error) => l10n::message(
                        "bookmarks-export-failed",
                        [
                            ("path", path.display().to_string().into()),
                            ("error", error.to_string().into()),
                        ],
                    ),
                };
                state.window.request_redraw();
            },
            UiAction::AddWidget(kind) => {
                let mut widget = dashboard::Placed::new(kind);
                if let Some(row) = dashboard::free_row(&self.settings.sidebar_widgets) {
                    widget.row = row;
                    self.settings.sidebar_widgets.push(widget);
                    self.settings.sidebar_shelf_height =
                        dashboard::open_height(&self.settings.sidebar_widgets);
                    self.settings.save();
                }
                state.window.request_redraw();
            },
            UiAction::RemoveWidget(index) => {
                if index < self.settings.sidebar_widgets.len() {
                    self.settings.sidebar_widgets.remove(index);
                    self.settings.save();
                }
                state.window.request_redraw();
            },
            UiAction::SwapWidgets(a, b) => {
                if dashboard::swap_widgets(&mut self.settings.sidebar_widgets, a, b) {
                    self.settings.save();
                }
                state.window.request_redraw();
            },
            UiAction::PlaceWidget { index, row } => {
                if let Some(widget) = self.settings.sidebar_widgets.get_mut(index) {
                    widget.row = row;
                    self.settings.save();
                }
                state.window.request_redraw();
            },
            UiAction::ResizeWidget(index, size) => {
                if dashboard::resize_widget(&mut self.settings.sidebar_widgets, index, size) {
                    self.settings.save();
                }
                state.window.request_redraw();
            },
            UiAction::MediaAction(action) => {
                if let Some(webview) = state.active_webview() {
                    webview.notify_media_session_action_event(action);
                }
            },
            UiAction::OpenHistory => {
                let tab_id = state.browser.borrow_mut().find_or_create_history_tab();
                state.activate_tab(tab_id);
            },
            UiAction::OpenTrouble(trouble, url) => {
                let tab_id = state
                    .browser
                    .borrow_mut()
                    .find_or_create_trouble_tab(trouble, url);
                state.activate_tab(tab_id);
            },
            UiAction::ToggleFavourite => {
                let (url, title) = state
                    .browser
                    .borrow()
                    .active_tab()
                    .map(|tab| (tab.url.clone(), tab.title.clone()))
                    .unwrap_or_default();
                if !url.is_empty() {
                    state.library.borrow_mut().toggle_favourite(&url, &title);
                }
                state.window.request_redraw();
            },
            UiAction::RenameFavourite(url, title) => {
                state.library.borrow_mut().rename_favourite(&url, &title);
                state.browser.borrow_mut().favourite_edit = None;
                state.window.request_redraw();
            },
            UiAction::RemoveFavourite(url) => {
                state.library.borrow_mut().remove_favourite(&url);
                state.window.request_redraw();
            },
            UiAction::ForgetVisit(index) => {
                state.library.borrow_mut().forget(index);
                state.window.request_redraw();
            },
            UiAction::ClearBrowsingData(selection) => {
                selection.clear(state.servo.site_data_manager());
                // Which sites' certificates were looked at is a record of
                // where you went, too.
                site_security::forget_all();
                let mut browser = state.browser.borrow_mut();
                browser.browsing_data_cleared = true;
                browser.site_data = None;
                state.window.request_redraw();
            },
            UiAction::LoadSiteData => {
                let sites = browsing_data::sites(state.servo.site_data_manager());
                state.browser.borrow_mut().site_data = Some(sites);
                state.window.request_redraw();
            },
            UiAction::ClearSite(name) => {
                let manager = state.servo.site_data_manager();
                browsing_data::clear_site(manager, &name);
                site_security::forget_all();
                state.browser.borrow_mut().site_data = Some(browsing_data::sites(manager));
                state.window.request_redraw();
            },
            UiAction::ClearHistory => {
                site_security::forget_all();
                let mut library = state.library.borrow_mut();
                library.clear_history();
                library.save();
                self.saved_favicons.clear();
                state.window.request_redraw();
            },
            UiAction::OpenDownloads => {
                let tab_id = state.browser.borrow_mut().find_or_create_downloads_tab();
                state.activate_tab(tab_id);
            },
            UiAction::OpenUpdates => {
                let tab_id = state.browser.borrow_mut().find_or_create_updates_tab();
                state.activate_tab(tab_id);
            },
            UiAction::OpenTabManager => {
                let tab_id = state.browser.borrow_mut().find_or_create_tab_manager();
                state.activate_tab(tab_id);
            },
            UiAction::SuspendTab(tab_id) => {
                state.suspend_tabs(&[tab_id]);
            },
            UiAction::SuspendIdleTabs => {
                let idle = state
                    .browser
                    .borrow()
                    .idle_tabs(std::time::Duration::ZERO, std::time::Duration::ZERO);
                state.suspend_tabs(&idle);
            },
            UiAction::WakeTab(tab_id) => {
                let (front, url) = {
                    let browser = state.browser.borrow();
                    (
                        browser.active_tab,
                        browser
                            .tab(tab_id)
                            .filter(|tab| tab.is_asleep())
                            .map(|tab| tab.url.clone()),
                    )
                };
                if let Some(url) = url {
                    let url = ui::normalize_url(&url, self.settings.search_engine);
                    if let Ok(url) = Url::parse(&url) {
                        state.open_tab(tab_id, url);
                        // Loaded behind the page that asked for it.
                        if let Some(front) = front.filter(|front| *front != tab_id) {
                            state.activate_tab(front);
                        }
                    }
                }
            },
            UiAction::CloseDuplicateTabs => {
                let duplicates = state.browser.borrow().duplicate_tabs();
                for tab_id in duplicates {
                    state.close_tab(tab_id);
                }
            },
            UiAction::SendTabToSpace { tab, workspace } => {
                let mut browser = state.browser.borrow_mut();
                if browser.active_tab != Some(tab) {
                    let end = browser
                        .workspaces
                        .get(workspace)
                        .map_or(0, |space| space.tabs.len());
                    browser.move_tab(tab, workspace, end, None);
                }
                drop(browser);
                state.window.request_redraw();
            },
            UiAction::CheckForUpdates =>
            {
                #[cfg(any(target_os = "macos", target_os = "linux"))]
                if let Some(updater) = &self.updater {
                    updater.check();
                }
            },
            UiAction::ConfigureUpdates(preference) => {
                #[cfg(any(target_os = "macos", target_os = "linux"))]
                if let Some(updater) = &self.updater {
                    updater.configure(preference);
                    if matches!(preference, updates::Preference::RemindTomorrow) {
                        state.toasts.borrow_mut().clear_update();
                    }
                }
                #[cfg(not(any(target_os = "macos", target_os = "linux")))]
                let _ = preference;
            },
            UiAction::InstallUpdate =>
            {
                #[cfg(target_os = "linux")]
                if let Some(updater) = &self.updater {
                    updater.install_now();
                }
            },
            UiAction::RestartToUpdate => {
                #[cfg(target_os = "linux")]
                if let Some(target) = self
                    .updater
                    .as_ref()
                    .and_then(updates::Updater::relaunch_target)
                {
                    reset::relaunch_path(&target);
                    state.quit_requested.set(true);
                    state.window.request_redraw();
                }
            },
            UiAction::CancelDownload(id) => {
                self.downloads.cancel(id);
                state.window.request_redraw();
            },
            UiAction::RemoveDownload(id) => {
                self.downloads.remove(id);
                state.window.request_redraw();
            },
            UiAction::RevealDownload(id) => {
                if let Some(item) = self.downloads.items.iter().find(|item| item.id == id) {
                    downloads::reveal(&item.path);
                }
            },
            UiAction::OpenDownload(id) => {
                if let Some(item) = self.downloads.items.iter().find(|item| item.id == id) {
                    downloads::open_file(&item.path);
                }
            },
            UiAction::ResetLayout => {
                let settings = &mut self.settings;
                settings.sidebar_widgets = dashboard::Placed::defaults();
                settings.reset_sidebar_sections();
                settings.sidebar_width = ui::SIDEBAR_DEFAULT_WIDTH;
                settings.save();
                // egui remembers the panel's width itself, and would otherwise
                // keep the old one until the next launch.
                self.egui_glow.egui_ctx.data_mut(|data| {
                    data.remove::<egui::PanelState>(egui::Id::unique(ui::SIDEBAR_ID));
                });
                state.window.request_redraw();
            },
            UiAction::RestartDownload(id) => {
                #[cfg(not(feature = "engine-downloads"))]
                let _ = id;
                #[cfg(feature = "engine-downloads")]
                if let Some(item) = self.downloads.items.iter().find(|item| item.id == id)
                    && item.can_retry
                    && item.state != downloads::DownloadState::Running
                    && let Ok(url) = Url::parse(&item.url)
                {
                    let request = servo::UrlRequest::new(url).download(item.filename.clone());
                    let source = state
                        .browser
                        .borrow()
                        .workspaces
                        .iter()
                        .flat_map(|workspace| &workspace.tabs)
                        .filter_map(|tab| tab.webview.as_ref())
                        .find(|view| view.id() == item.source)
                        .cloned();
                    if let Some(view) = source {
                        view.load_request(request);
                    } else {
                        let tab_id = {
                            let mut browser = state.browser.borrow_mut();
                            let workspace = browser.active_workspace;
                            browser.add_tab(workspace, item.url.as_str())
                        };
                        state.open_tab_request(tab_id, request);
                    }
                    state.window.request_redraw();
                }
            },
            UiAction::ClearDownloads => {
                self.downloads.clear_finished();
                state.window.request_redraw();
            },
            UiAction::CustomizeChrome => {
                state.browser.borrow_mut().settings_section =
                    crate::state::SettingsSection::Sidebar;
                self.apply_action(UiAction::OpenSettings);
            },
            #[cfg(target_os = "macos")]
            UiAction::OpenSystemAppearance => vibrancy::open_appearance_settings(),
            UiAction::OpenSettings => {
                let tab_id = state.browser.borrow_mut().find_or_create_settings_tab();
                state.activate_tab(tab_id);
            },
            UiAction::OpenSettingsSection(section) => {
                let tab_id = {
                    let mut browser = state.browser.borrow_mut();
                    browser.settings_section = section;
                    browser.settings_query.clear();
                    browser.find_or_create_settings_tab()
                };
                state.activate_tab(tab_id);
            },
            UiAction::DismissNotification(id) => {
                state.toasts.borrow_mut().dismiss(id);
                state.window.request_redraw();
            },
            UiAction::ToggleNotifications => {
                state.toasts.borrow_mut().toggle();
                state.window.request_redraw();
            },
            UiAction::ClearNotifications => {
                state.toasts.borrow_mut().clear();
                state.window.request_redraw();
            },
            UiAction::FillSavedLogin => {
                // The status line is where the eye already is, and it is
                // already ephemeral — the right place to say what happened
                // without stealing focus from the form being filled.
                let notice = match state.fill_saved_login() {
                    Ok(message) | Err(message) => message,
                };
                *state.status_text.borrow_mut() = Some(notice);
                state.window.request_redraw();
            },
            UiAction::FindInPage => {
                self.open_find();
                state.window.request_redraw();
            },
            UiAction::CloseTab(tab_id) => {
                self.favicons.remove(&tab_id);
                state.close_tab(tab_id);
            },
            UiAction::ReopenClosedTab => {
                let reopened = state.browser.borrow_mut().reopen_closed_tab();
                if let Some((tab_id, url)) = reopened {
                    match Url::parse(&url) {
                        Ok(url) => state.open_tab(tab_id, url),
                        Err(_) => state.activate_tab(tab_id),
                    }
                }
            },
            UiAction::TogglePin(tab_id) => {
                let mut browser = state.browser.borrow_mut();
                if let Some(tab) = browser
                    .tab_mut(tab_id)
                    .filter(|tab| tab.kind == TabKind::Web)
                {
                    tab.pinned = !tab.pinned;
                    tab.pin_anchor = tab.pinned.then(|| library::Favourite {
                        url: tab.url.clone(),
                        title: tab.title.clone(),
                    });
                    browser.mark_session_dirty();
                }
                state.window.request_redraw();
            },
            UiAction::MoveTab {
                tab,
                workspace,
                index,
                folder,
            } => {
                let moved = state
                    .browser
                    .borrow_mut()
                    .move_tab(tab, workspace, index, folder);
                if moved {
                    self.apply_action(UiAction::SelectTab(tab));
                }
            },
            UiAction::GroupTabs { onto, dragged } => {
                let grouped = {
                    let mut browser = state.browser.borrow_mut();
                    let grouped = browser.group_tabs(onto, dragged);
                    if let Some((folder, true)) = grouped {
                        ui::animate_folder_creation(&self.egui_glow.egui_ctx, folder);
                        browser.workspace_edit = None;
                        browser.folder_edit =
                            Some((folder, l10n::text("sidebar-new-folder").to_owned()));
                    }
                    grouped.is_some()
                };
                if grouped {
                    self.apply_action(UiAction::SelectTab(dragged));
                    state.window.request_redraw();
                }
            },
            UiAction::NewFolder(tab) => {
                let mut browser = state.browser.borrow_mut();
                let workspace = browser.active_workspace;
                let tabs = &browser.workspaces[workspace].tabs;
                if tab.is_some_and(|id| tabs.iter().all(|tab| tab.id != id)) {
                    return;
                }
                let index = tabs.len();
                let name = l10n::text("sidebar-new-folder").to_owned();
                let folder = browser.add_folder(workspace, name.clone());
                ui::animate_folder_creation(&self.egui_glow.egui_ctx, folder);
                if let Some(tab) = tab {
                    browser.move_tab(tab, workspace, index, Some(folder));
                }
                browser.workspace_edit = None;
                browser.folder_edit = Some((folder, name));
                state.window.request_redraw();
            },
            UiAction::RenameFolder(id, name) => {
                let mut browser = state.browser.borrow_mut();
                let name = name.trim();
                if !name.is_empty()
                    && let Some(folder) = browser.folder_mut(id)
                {
                    folder.name = name.to_owned();
                    browser.mark_session_dirty();
                    state.window.request_redraw();
                }
            },
            UiAction::ToggleFolder(id) => {
                let mut browser = state.browser.borrow_mut();
                if let Some(folder) = browser.folder_mut(id) {
                    folder.collapsed = !folder.collapsed;
                    browser.mark_session_dirty();
                    state.window.request_redraw();
                }
            },
            UiAction::RemoveFolder(id) => {
                let mut browser = state.browser.borrow_mut();
                if browser.remove_folder(id) {
                    browser.mark_session_dirty();
                    state.window.request_redraw();
                }
            },
            UiAction::RenameWorkspace(index, name) => {
                let mut browser = state.browser.borrow_mut();
                if let Some(workspace) = browser.workspaces.get_mut(index) {
                    let name = name.trim();
                    if !name.is_empty() {
                        workspace.name = name.to_owned();
                    }
                }
                browser.mark_session_dirty();
                state.window.request_redraw();
            },
            UiAction::RestoreDefaultSettings => {
                let language = self.settings.language.clone();
                self.settings = settings::defaults();
                self.apply_action(UiAction::ResetLayout);
                self.apply_action(UiAction::SettingsChanged);
                if self.settings.language != language {
                    self.apply_action(UiAction::ChangeLanguage);
                }
            },
            UiAction::EraseEverything => {
                if reset::schedule() {
                    reset::relaunch();
                    state.quit_requested.set(true);
                    state.window.request_redraw();
                }
            },
            UiAction::SwitchProfile(id) => {
                let mut registry = profiles::load();
                if id != profiles::active() && registry.get(&id).is_some() {
                    registry.active = id;
                    if profiles::save(&registry) {
                        reset::relaunch();
                        state.quit_requested.set(true);
                        state.window.request_redraw();
                    }
                }
            },
            UiAction::SetSpaceColour(index, colour) => {
                if state.browser.borrow_mut().set_space_colour(index, colour) {
                    state.window.request_redraw();
                }
            },
            UiAction::NewWorkspace => {
                let index = {
                    let mut browser = state.browser.borrow_mut();
                    let name = l10n::message(
                        "sidebar-new-space-name",
                        [("number", (browser.workspaces.len() + 1).into())],
                    );
                    let index = browser.add_workspace(&name);
                    browser.workspace_edit = Some((index, name));
                    browser.workspace_is_new = true;
                    index
                };
                self.apply_action(UiAction::SelectWorkspace(index));
            },
            UiAction::RemoveWorkspace(index) => {
                let selection = {
                    let mut browser = state.browser.borrow_mut();
                    browser
                        .remove_workspace(index)
                        .then_some(browser.active_workspace)
                };
                if let Some(index) = selection {
                    self.apply_action(UiAction::SelectWorkspace(index));
                }
            },
            UiAction::SelectWorkspace(index) => self.select_workspace(index, None),
            UiAction::CycleWorkspace { forward } => {
                let target = state.browser.borrow().adjacent_workspace(forward);
                if let Some(target) = target {
                    self.select_workspace(target, Some(forward));
                }
            },
            UiAction::DragWindow => {
                let _ = state.window.drag_window();
            },
            #[cfg(all(unix, not(target_os = "macos")))]
            UiAction::ToggleMaximize => {
                state.window.set_maximized(!state.window.is_maximized());
            },
            #[cfg(all(unix, not(target_os = "macos")))]
            UiAction::WindowMenu(point) => {
                let scale = self.egui_glow.egui_ctx.pixels_per_point();
                state.window.show_window_menu(PhysicalPosition::new(
                    f64::from(point.x * scale),
                    f64::from(point.y * scale),
                ));
            },
            UiAction::PersistSettings => {
                self.settings.save();
            },
            UiAction::ChangeLanguage => {
                l10n::select(&self.settings.language);
                state.browser.borrow_mut().refresh_internal_titles();
                self.settings.save();
                self.state.window.request_redraw();
            },
            UiAction::SettingsChanged => {
                self.settings.save();
                // Only redo the parts whose input actually changed — see the
                // note on `applied_theme`.
                let window_theme_changed = self.settings.theme != self.applied_theme.0;
                if window_theme_changed {
                    sync_window_theme(&state.window, self.settings.theme);
                    if self.settings.theme == theme::ThemeMode::Auto {
                        self.system_dark = system_is_dark(&state.window);
                    }
                }
                let look = (
                    self.settings.theme,
                    self.accent(),
                    self.system_dark,
                    self.settings.appearance.translucency,
                );
                if look != self.applied_theme {
                    self.applied_theme = look;
                    self.start_theme_fade();
                }
                // Everything else about the arrangement: egui's own widgets
                // take their metrics and their animation time from the
                // material, so they have to be restyled when it moves. No
                // crossfade and no platform call — this runs on every frame of
                // a slider drag, which is exactly what makes the specimen
                // follow the handle.
                if self.settings.appearance != self.applied_appearance {
                    self.applied_appearance = self.settings.appearance;
                    let palette = self.palette();
                    theme::apply(&self.egui_glow.egui_ctx, &palette);
                    self.state.window.request_redraw();
                }
                state.window.request_redraw();
            },
        }
    }

    fn select_workspace(&mut self, index: usize, forward: Option<bool>) {
        let state = self.state.clone();
        let (tab, previous) = {
            let mut browser = state.browser.borrow_mut();
            if index >= browser.workspaces.len() {
                return;
            }
            let previous = browser.active_workspace;
            let tab = browser
                .tab_for_workspace(index)
                .unwrap_or_else(|| browser.add_heion_page(index));
            (tab, previous)
        };
        if index != previous {
            ui::animate_workspace_switch(
                &self.egui_glow.egui_ctx,
                forward.unwrap_or(index > previous),
            );
        }
        self.apply_action(UiAction::SelectTab(tab));
    }

    /// Run a bound swipe. Dispatched from the event handler rather than from a
    /// frame, so unlike every other caller of these actions it has to ask for
    /// the repaint itself.
    fn apply_gesture(&mut self, action: gestures::GestureAction) {
        use gestures::GestureAction as Action;
        let state = self.state.clone();
        match action {
            Action::None => return,
            Action::Back => self.apply_action(ui::UiAction::Back),
            Action::Forward => self.apply_action(ui::UiAction::Forward),
            Action::ToggleSidebar => self.apply_action(ui::UiAction::ToggleSidebar),
            Action::NewTab => {
                let workspace = state.browser.borrow().active_workspace;
                self.apply_action(ui::UiAction::NewTab { workspace });
            },
            Action::NextWorkspace | Action::PreviousWorkspace => {
                self.apply_action(UiAction::CycleWorkspace {
                    forward: matches!(action, Action::NextWorkspace),
                });
            },
            Action::Reload => self.apply_action(UiAction::Reload),
        }
        state.window.request_redraw();
    }

    fn palette(&self) -> Palette {
        let target = self.target_palette();
        let Some((from, started)) = &self.theme_fade else {
            return target;
        };
        let t = started.elapsed().as_secs_f32() / THEME_FADE.as_secs_f32();
        if t >= 1.0 {
            target
        } else {
            theme::lerp(from, &target, glass::ease_out(t))
        }
    }

    /// The accent actually in force.
    ///
    /// One global choice, unless the reader has asked for the workspace to
    /// pick it — in which case `WORKSPACE_COLORS`, which used to be spent on a
    /// seven-point dot, becomes the colour of the whole window and a space
    /// stops being a filter over a tab list and starts being a place.
    fn accent(&self) -> theme::AccentColor {
        if !self.settings.appearance.workspace_accent {
            return self.settings.accent;
        }
        let colour = self.space_colour;
        theme::AccentColor::Custom(colour.r(), colour.g(), colour.b())
    }

    fn target_palette(&self) -> Palette {
        theme::resolve(
            self.settings.theme,
            self.system_dark,
            self.accent(),
            &self.settings.appearance,
        )
        // The layout, stamped on the same way the translucency setting is:
        // in full-page mode the page has the window to itself, so its corners
        // are the window's corners and there is no gap to hold.
        .filling_window(self.settings.layout == crate::settings::Layout::FullPage)
    }

    /// The desktop's light or dark, accent or interface font changed.
    #[cfg(all(unix, not(target_os = "macos")))]
    fn desktop_look_changed(&mut self) {
        let look = freedesktop::look();
        let accent_moved = theme::system_accent() != look.accent;
        theme::set_system_accent(look.accent);
        install_fonts(&self.egui_glow.egui_ctx);
        if let Some(dark) = look.dark {
            self.update_system_theme(dark);
        }
        if accent_moved && self.accent() == theme::AccentColor::System {
            self.start_theme_fade();
        }
        self.state.window.request_redraw();
    }

    fn update_system_theme(&mut self, dark: bool) {
        if self.settings.theme != theme::ThemeMode::Auto || self.system_dark == dark {
            return;
        }
        let from = self.palette();
        self.system_dark = dark;
        self.applied_theme.2 = dark;
        self.start_theme_fade_from(from);
    }

    /// Begin crossing to whatever the settings now say, from wherever the
    /// chrome currently is — so changing the theme twice in quick succession
    /// carries on from the middle rather than snapping back.
    fn start_theme_fade(&mut self) {
        self.start_theme_fade_from(self.palette());
    }

    /// Begin a theme crossfade from the palette that was visible before an
    /// external event changed the target. System appearance notifications need
    /// this separate form because `system_dark` has already changed by the
    /// time they reach the event loop.
    fn start_theme_fade_from(&mut self, from: Palette) {
        if self.animations_allowed() {
            self.theme_fade = Some((from, std::time::Instant::now()));
            self.apply_platform_theme();
        } else {
            self.theme_fade = None;
            self.apply_theme();
        }
        self.state.window.request_redraw();
    }

    fn animations_allowed(&self) -> bool {
        #[cfg(target_os = "macos")]
        if vibrancy::accessibility_preferences().1 {
            return false;
        }
        self.settings.appearance.motion > 0.0
    }

    /// Re-style the chrome and tell every webview the new prefers-color-scheme.
    fn apply_theme(&mut self) {
        theme::apply(&self.egui_glow.egui_ctx, &self.palette());
        self.apply_platform_theme();
    }

    /// Send the target colour scheme to all embedded webviews.
    fn apply_platform_theme(&mut self) {
        let target = self.target_palette();
        self.state.set_engine_theme(target.dark);
    }

    /// Cache each favicon when Servo publishes it for a live page.
    fn refresh_favicons(&mut self, changed: std::collections::HashSet<WebViewId>) {
        let browser = self.state.browser.borrow();
        self.favicons
            .retain(|id, _| browser.tab(*id).is_some_and(|tab| tab.webview.is_some()));
        for tab in browser.workspaces.iter().flat_map(|space| &space.tabs) {
            let Some(webview) = &tab.webview else {
                continue;
            };
            if !changed.contains(&webview.id()) {
                continue;
            }
            let Some(favicon) = webview.favicon() else {
                self.favicons.remove(&tab.id);
                continue;
            };
            let (width, height) = (favicon.width, favicon.height);
            let Some(length) = width
                .checked_mul(height)
                .and_then(|pixels| pixels.checked_mul(4))
            else {
                continue;
            };
            if length == 0 || length > 16 * 1024 * 1024 {
                continue;
            }
            let Some(bytes) = favicon.data().get(..length as usize) else {
                continue;
            };
            let rgba = match favicon.format {
                servo::PixelFormat::RGBA8 => bytes.to_vec(),
                servo::PixelFormat::BGRA8 => bytes
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .flat_map(|px| [px[2], px[1], px[0], px[3]])
                    .collect(),
                _ => continue,
            };
            drop(favicon);
            let Some(image) = favicons::thumbnail(width, height, rgba) else {
                continue;
            };
            let texture = favicons::upload(&self.egui_glow.egui_ctx, &image);
            if let Some(url) = webview.url()
                && let Some(icon) = favicons::LiveIcon::new(url.as_str(), texture.clone())
            {
                self.saved_favicons.remember(url.as_str(), &image, texture);
                self.favicons.insert(tab.id, icon);
            }
        }
    }
}

/// Keep the OS window appearance (titlebar material, traffic lights) in sync
/// with the app theme. Auto releases the override so AppKit takes over.
fn sync_window_theme(window: &Window, mode: theme::ThemeMode) {
    let override_theme = match mode {
        theme::ThemeMode::Auto => None,
        theme::ThemeMode::Light => Some(winit::window::Theme::Light),
        theme::ThemeMode::Dark => Some(winit::window::Theme::Dark),
    };
    window.set_theme(override_theme);
}

/// The icon for X11 window managers, which read it off the window. Wayland
/// compositors take the icon from the desktop file instead.
#[cfg(all(unix, not(target_os = "macos")))]
fn linux_window_icon() -> Option<winit::window::Icon> {
    let image = image::load_from_memory(include_bytes!("../assets/icon/heion-128.png"))
        .ok()?
        .into_rgba8();
    let (width, height) = image.dimensions();
    winit::window::Icon::from_rgba(image.into_raw(), width, height).ok()
}

fn system_is_dark(window: &Window) -> bool {
    #[cfg(target_os = "macos")]
    if let Some(dark) = macos_appearance::system_is_dark() {
        return dark;
    }
    // The portal's colour scheme is what GNOME's and Plasma's own apps
    // follow; winit's guess is only for desktops that publish none.
    #[cfg(all(unix, not(target_os = "macos")))]
    if let Some(dark) = freedesktop::look().dark {
        return dark;
    }
    window.theme() == Some(winit::window::Theme::Dark)
}

/// Use the macOS system fonts — SF Pro for text, SF Mono for readings —
/// falling back to egui's bundled fonts where they are unavailable.
///
/// Families are assembled in order: the text faces first, then the Phosphor
/// icon font, then Noto Sans JP for CJK. Since egui 0.38 the default
/// definitions can start empty, and an icon font at the head of a family
/// answers for Latin letters with blank glyphs.
fn install_fonts(ctx: &egui::Context) {
    use egui::FontFamily::{Monospace, Proportional};

    let mut fonts = egui::FontDefinitions::default();
    // Register a face and place it in each family, first or last.
    fn add(
        fonts: &mut egui::FontDefinitions,
        name: &str,
        data: egui::FontData,
        families: &[(egui::FontFamily, bool)],
    ) {
        fonts.font_data.insert(name.to_owned(), Arc::new(data));
        for (family, front) in families {
            let list = fonts.families.entry(family.clone()).or_default();
            list.retain(|existing| existing != name);
            if *front {
                list.insert(0, name.to_owned());
            } else {
                list.push(name.to_owned());
            }
        }
    }

    #[cfg(target_os = "macos")]
    {
        if let Ok(bytes) = std::fs::read("/System/Library/Fonts/SFNS.ttf") {
            // A reading in a face that is missing a letter falls back to the
            // text face rather than to an icon.
            add(
                &mut fonts,
                "SF Pro",
                egui::FontData::from_owned(bytes),
                &[(Proportional, true), (Monospace, false)],
            );
        }
        if let Ok(bytes) = std::fs::read("/System/Library/Fonts/SFNSMono.ttf") {
            add(
                &mut fonts,
                "SF Mono",
                egui::FontData::from_owned(bytes),
                &[(Monospace, true)],
            );
        }
    }

    // The desktop's interface font — Adwaita Sans or Cantarell on GNOME,
    // Noto Sans on Plasma — found through fontconfig, as GTK and Qt find it.
    // Heion keeps its own sizes, which the whole layout is drawn against.
    #[cfg(all(unix, not(target_os = "macos")))]
    if let Some((family, _size)) = freedesktop::look().font
        && let Some(path) = freedesktop::font_file(&family)
        && let Ok(bytes) = std::fs::read(&path)
    {
        add(
            &mut fonts,
            "Desktop",
            egui::FontData::from_owned(bytes),
            &[(Proportional, true), (Monospace, false)],
        );
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    if let Some(path) = freedesktop::font_file("monospace")
        && let Ok(bytes) = std::fs::read(&path)
    {
        add(
            &mut fonts,
            "Desktop Mono",
            egui::FontData::from_owned(bytes),
            &[(Monospace, true)],
        );
    }

    // Phosphor icon set, vendored — registered as its own family so icons are
    // drawn as text (crisp at any DPI) rather than hand-traced paths, and as a
    // fallback on the text families, after the text faces, so an icon glyph
    // inline in a label still resolves.
    add(
        &mut fonts,
        "phosphor",
        egui::FontData::from_static(include_bytes!("../assets/fonts/Phosphor.ttf")),
        &[
            (egui::FontFamily::Name(icons::PHOSPHOR_FAMILY.into()), true),
            (Proportional, false),
            (Monospace, false),
        ],
    );

    // Egui supplies no CJK glyphs in its default fonts. Register a fallback
    // for Japanese translations and page titles on all three platforms.
    add(
        &mut fonts,
        "Noto Sans JP",
        egui::FontData::from_static(include_bytes!("../assets/fonts/NotoSansJP.ttf")),
        &[(Proportional, false), (Monospace, false)],
    );

    ctx.set_fonts(fonts);
}

/// Make the window opaque, then take its corners away.
///
/// The window is transparent on Wayland only so that its corners can be: the
/// chrome was composed for an opaque window, with translucent tints laid over
/// nothing, and the compositor used to ignore the alpha that left. Setting it
/// back to one everywhere shows exactly what that did; the four corners are
/// then erased to GNOME's radius, with a pixel of antialiasing, unless the
/// window is maximized or fullscreen and has square corners.
#[cfg(all(unix, not(target_os = "macos")))]
fn round_window_corners(
    gl: &glow::Context,
    eraser: &Arc<Mutex<backdrop::Eraser>>,
    size: [u32; 2],
    radius_px: Option<f32>,
) {
    use glow::HasContext as _;
    // SAFETY: the window's context is current and its framebuffer bound, as
    // the blit before this left them; the state changed is put back.
    unsafe {
        let scissor = gl.is_enabled(glow::SCISSOR_TEST);
        gl.disable(glow::SCISSOR_TEST);
        gl.color_mask(false, false, false, true);
        gl.clear_color(0.0, 0.0, 0.0, 1.0);
        gl.clear(glow::COLOR_BUFFER_BIT);
        gl.color_mask(true, true, true, true);
        gl.viewport(0, 0, size[0] as i32, size[1] as i32);
        if scissor {
            gl.enable(glow::SCISSOR_TEST);
        }
    }
    if let Some(radius) = radius_px
        && let Ok(mut eraser) = eraser.lock()
    {
        eraser.cut_corners(gl, [0, 0, size[0] as i32, size[1] as i32], [radius; 4]);
    }
}

/// libadwaita's window outline, a hairline of white just inside the edge,
/// which keeps a dark window's edge from melting into a dark desktop.
#[cfg(all(unix, not(target_os = "macos")))]
fn window_outline(ctx: &egui::Context) {
    let rect = ctx.content_rect();
    let painter = ctx.layer_painter(egui::LayerId::new(
        egui::Order::Debug,
        egui::Id::unique("heion_window_outline"),
    ));
    // In points, which the reader's zoom scales; the window's corners are not.
    painter.rect_stroke(
        rect,
        theme::LINUX_WINDOW_RADIUS / ctx.zoom_factor(),
        egui::Stroke::new(1.0 / ctx.zoom_factor(), egui::Color32::from_white_alpha(18)),
        egui::StrokeKind::Inside,
    );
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
    /// A file chosen for one of the settings page's imports, or none.
    FilePicked(Picked, Option<std::path::PathBuf>),
    #[cfg(feature = "engine-downloads")]
    Download(downloads::Event),
    PullRefreshChecked {
        stroke: std::time::Instant,
        at_top: bool,
    },
    /// A find-in-page search has come back from the page.
    FindResult {
        ticket: u64,
        found: Option<find::Found>,
    },
    WallpaperLoaded {
        result: Result<image::RgbaImage, newtab_wallpaper::Error>,
        select: bool,
    },
    #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
    WallpaperGenerated(Result<Option<Vec<u8>>, newtab_wallpaper::Error>),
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
    /// The window's display is ready for the next animation frame.
    AnimationFrame,
    /// AppKit's application appearance changed.
    #[cfg(target_os = "macos")]
    SystemAppearanceChanged,
    /// macOS asked Heion to open links or files; `macos_open::take` has them.
    #[cfg(target_os = "macos")]
    OpenedFromSystem,
    #[cfg(any(target_os = "macos", target_os = "linux"))]
    UpdaterChanged,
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

/// Pin the bookmarks in the file at `path`, and say what happened.
fn import_bookmarks(state: &app::AppState, path: &std::path::Path) -> String {
    use std::io::Read;

    /// Far past any real bookmarks file; a larger one is something else.
    const LIMIT: u64 = 64 * 1024 * 1024;
    let described = path.display().to_string();
    let mut bytes = Vec::new();
    if let Err(error) =
        std::fs::File::open(path).and_then(|file| file.take(LIMIT + 1).read_to_end(&mut bytes))
    {
        return l10n::message(
            "bookmarks-import-failed",
            [
                ("path", described.into()),
                ("error", error.to_string().into()),
            ],
        );
    }
    let root = bookmarks::parse(&String::from_utf8_lossy(&bytes));
    if bytes.len() as u64 > LIMIT || bookmarks::count(&root) == 0 {
        return l10n::text("bookmarks-import-empty").to_owned();
    }
    let outcome = bookmarks::import(
        &mut state.browser.borrow_mut(),
        &mut state.library.borrow_mut(),
        &root,
        &bookmarks::Names {
            untitled: l10n::text("bookmarks-untitled-folder"),
            loose: l10n::text("bookmarks-loose-folder"),
        },
    );
    let mut notice = l10n::message("bookmarks-imported", [("count", outcome.added.into())]);
    if outcome.skipped > 0 {
        notice.push(' ');
        notice.push_str(&l10n::message(
            "bookmarks-skipped",
            [("count", outcome.skipped.into())],
        ));
    }
    notice
}

/// What a file is being chosen for.
#[derive(Clone, Copy, Debug)]
enum Picked {
    Wallpaper,
    ProfilePhoto,
    Passwords,
    PasswordExport,
    Bookmarks,
    DownloadsFolder,
}
