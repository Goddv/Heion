//! Engine glue: owns the Servo instance, the rendering contexts, and the tab
//! collection, and implements `WebViewDelegate` for all tabs. Follows
//! servoshell's architecture: one shared delegate, one `WindowRenderingContext`
//! per window wrapped in an `OffscreenRenderingContext` so the egui chrome can
//! composite around the web content; tab switching is show/focus + hide/blur.

use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::rc::Rc;

use euclid::Scale;
use servo::{
    InputEventId, InputEventResult, KeyboardEvent, LoadStatus, OffscreenRenderingContext, Servo,
    UrlRequest, UserContentManager, UserScript, WebView, WebViewBuilder, WindowRenderingContext,
};
use url::Url;
use winit::window::Window;

use crate::controls::Controls;
use crate::keyboard::CMD_OR_CONTROL;
use crate::library::Library;
use crate::passwords::Vault;
use crate::state::{BrowserState, TabId, TabKind};

/// Unix seconds, for history timestamps.
pub fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|since| since.as_secs() as i64)
        .unwrap_or_default()
}

/// Whether nothing more is coming: the page has loaded, or its load was given
/// up, as when a link turns out to be a download.
pub(crate) fn load_settled(status: LoadStatus) -> bool {
    match status {
        LoadStatus::Complete | LoadStatus::Stopped => true,
        LoadStatus::Started | LoadStatus::HeadParsed => false,
    }
}

/// Whether media is playing, and whether it can be heard. A position update or
/// a title change says nothing about playback.
fn playback_change(event: servo::MediaSessionEvent) -> Option<(bool, bool)> {
    use servo::MediaSessionPlaybackState::{None_, Paused, Playing};
    match event {
        // Silent playback has a state of its own, which only Heion's engine
        // knows, so it is told from the others by what it is not.
        servo::MediaSessionEvent::PlaybackStateChange(state) => {
            Some((!matches!(state, None_ | Paused), matches!(state, Playing)))
        },
        _ => None,
    }
}

fn engine_theme(dark: bool) -> servo::Theme {
    if dark {
        servo::Theme::Dark
    } else {
        servo::Theme::Light
    }
}
pub struct AppState {
    pub servo: Servo,
    pub web_compatibility: Rc<UserContentManager>,
    /// Renders to the OS window; egui paints into this.
    pub window_rendering_context: Rc<WindowRenderingContext>,
    /// Webviews render here, sized to the content rect; blitted under the chrome.
    pub rendering_context: Rc<OffscreenRenderingContext>,
    /// A fresh frame is available for the visible webview.
    pub page_frame_ready: Cell<bool>,
    pub browser: RefCell<BrowserState>,
    /// Popups created by script (window.open) waiting to be adopted as tabs,
    /// and whether each stays behind the tab in front.
    pub pending_popups: RefCell<Vec<(servo::WebViewId, WebView, bool)>>,
    /// Whether a page opened by the last click or key press in a page stays
    /// behind the tab in front (see [`crate::events::opens_behind`]).
    pub opens_behind: Cell<bool>,
    /// Webviews closed by script (window.close) waiting for tab removal.
    pub pending_closes: RefCell<Vec<WebView>>,
    /// In-flight keyboard events, so page-overridable shortcuts can run after
    /// the page had its chance to preventDefault.
    pub pending_keyboard_events: RefCell<HashMap<InputEventId, KeyboardEvent>>,
    /// Whether the chrome (and therefore the page prefers-color-scheme) is dark.
    pub dark_theme: Cell<bool>,
    /// Set when any tab's favicon changed; the UI reloads textures on redraw.
    pub favicons_dirty: RefCell<HashSet<servo::WebViewId>>,
    /// Pages' own `cursor: url(…)` images, made into window cursors. Only the
    /// event loop can make one, so a new image waits in `pending` until it
    /// next runs; `made` keeps them until Servo says a page let them go.
    pub custom_cursors: RefCell<CustomCursors>,
    /// ⌘Q was pressed; the event loop exits once the current event is done.
    pub quit_requested: Cell<bool>,
    /// Page-initiated UI (dialogs, pickers, context menus) awaiting an answer.
    pub controls: RefCell<Controls>,
    /// Favourites and history.
    pub library: RefCell<Library>,
    /// Saved logins. The passwords themselves live in the OS credential store.
    pub vault: RefCell<Vault>,
    /// Shared rules, site exceptions and session counts.
    pub blocking: RefCell<crate::blocking::Blocker>,
    pub extensions: RefCell<crate::extensions::Extensions>,
    /// What each site was allowed or blocked from.
    pub site_permissions: RefCell<crate::site_permissions::SitePermissions>,
    /// The zoom each site was left at.
    pub site_zoom: RefCell<crate::site_zoom::SiteZoom>,
    /// Sites that open links of a scheme, such as `mailto:`.
    pub protocol_handlers: RefCell<crate::protocol_handlers::ProtocolHandlers>,
    /// What each site is told this browser is, where the reader chose.
    pub site_compat: RefCell<crate::site_compat::SiteCompat>,
    /// The input method interface Servo currently wants shown, if any. Only a
    /// dismissal of one we asked for should be reported back, or changing focus
    /// blurs the element that just gained it.
    pub visible_input_method: Cell<Option<servo::EmbedderControlId>>,
    /// Top-left of the content card in window points, so positions the engine
    /// reports relative to the webview can be placed on screen.
    pub content_origin: Cell<(f32, f32)>,
    /// What the page says the pointer is over — a link's target, mostly.
    /// `None` when it is over nothing in particular.
    pub status_text: RefCell<Option<String>>,
    /// Notifications raised by pages, waiting to be drawn over the content.
    pub toasts: RefCell<crate::notifications::Toasts>,
    /// The pages shown in Quiet Mode. A page leaves it when it loads again.
    pub quiet: RefCell<std::collections::HashSet<servo::WebViewId>>,
    /// Servo's DevTools server, when Settings turned it on at launch.
    pub devtools: crate::devtools::Devtools,
    /// Whether this launch asked for the DevTools server.
    pub developer_tools: bool,
    /// The profiles the chrome shows, with their photos decoded.
    pub profiles: RefCell<crate::profiles::Shown>,
    /// Last title pushed to the OS window, to avoid redundant sets.
    pub last_window_title: RefCell<Option<String>>,
    /// The page shown fullscreen through the Fullscreen API, and whether the
    /// window was already fullscreen before it asked, so leaving puts the
    /// window back as it was.
    pub page_fullscreen: Cell<Option<(servo::WebViewId, bool)>>,
    /// An assistive technology such as VoiceOver is reading the window.
    pub accessibility_active: Cell<bool>,
    /// Page accessibility updates waiting for the pass that grafts their
    /// tree into the window's, which AccessKit needs to have seen first.
    pub pending_accesskit_updates: RefCell<Vec<egui::accesskit::TreeUpdate>>,
    /// Where the Mac is, for pages the user allowed to ask.
    #[cfg(target_os = "macos")]
    pub location: Option<Rc<crate::macos_location::Location>>,
    /// Declared last so the rendering contexts are torn down while the OS
    /// window still exists (see servo/servo#36711).
    pub window: Window,
}

/// A step of page zoom.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ZoomStep {
    In,
    Out,
    /// Back to actual size, which also undoes a pinch.
    Reset,
}

/// Zoom the page one step. Page zoom lays the page out again at the new
/// size; a pinch only magnifies it, so the reset undoes that too.
fn zoom_step(webview: &WebView, step: ZoomStep) {
    match step {
        ZoomStep::In => webview.set_page_zoom(webview.page_zoom() + 0.1),
        ZoomStep::Out => webview.set_page_zoom(webview.page_zoom() - 0.1),
        ZoomStep::Reset => zoom_to(webview, 1.0),
    }
}

/// Zoom the page to `level` exactly, 1.0 being actual size: any pinch is
/// undone and the rest is page zoom.
fn zoom_to(webview: &WebView, level: f32) {
    webview.set_page_zoom(level);
    let pinch = webview.pinch_zoom();
    if pinch > 0.0 && (pinch - 1.0).abs() > f32::EPSILON {
        let size = webview.size();
        webview.adjust_pinch_zoom(
            1.0 / pinch,
            servo::DevicePoint::new(size.width / 2.0, size.height / 2.0),
        );
    }
}

impl AppState {
    /// Zoom the page one step, and its site with it.
    pub fn zoom_page(&self, webview: &WebView, step: ZoomStep) {
        zoom_step(webview, step);
        self.keep_zoom(webview);
    }

    /// Zoom the page to `level`, and its site with it.
    pub fn set_zoom(&self, webview: &WebView, level: f32) {
        zoom_to(webview, level);
        self.keep_zoom(webview);
    }

    /// Keep the page's zoom for its site, and give it to the site's other
    /// tabs.
    fn keep_zoom(&self, webview: &WebView) {
        let Some(url) = webview.url() else {
            return;
        };
        let private = self.webview_is_private(webview);
        self.site_zoom
            .borrow_mut()
            .keep(url.as_str(), webview.page_zoom(), private);
        let Some(site) = crate::site_compat::site_of(url.as_str()) else {
            return;
        };
        // Collected first: zooming a view can call back into the browser.
        let others: Vec<(WebView, Url)> = self
            .browser
            .borrow()
            .workspaces
            .iter()
            .filter(|space| space.private == private)
            .flat_map(|space| &space.tabs)
            .filter_map(|tab| tab.webview.clone())
            .filter(|other| other.id() != webview.id())
            .filter_map(|other| other.url().map(|url| (other, url)))
            .filter(|(_, url)| crate::site_compat::site_of(url.as_str()).as_ref() == Some(&site))
            .collect();
        for (other, url) in others {
            self.restore_zoom(&other, url.as_str());
        }
    }

    /// Show the page at `url` at its site's zoom.
    fn restore_zoom(&self, webview: &WebView, url: &str) {
        let private = self.webview_is_private(webview);
        let level = self.site_zoom.borrow().level(url, private);
        if let Some(level) = level
            && !crate::site_zoom::same(webview.page_zoom(), level)
        {
            webview.set_page_zoom(level);
        }
    }

    pub fn web_compatibility(servo: &Servo) -> Rc<UserContentManager> {
        const ANIMATIONS: &str = include_str!("../assets/web/web-animations-2.3.2.min.js");
        let manager = Rc::new(UserContentManager::new(servo));
        // Servo exposes Element.animate before implementing playback controls.
        // Keep a complete native implementation when one becomes available.
        let script = format!(
            "if (typeof globalThis.Animation?.prototype.pause !== 'function' || \
             typeof globalThis.Animation?.prototype.play !== 'function' || \
             typeof globalThis.Animation?.prototype.cancel !== 'function') {{\n{ANIMATIONS}\n}}"
        );
        manager.add_script(Rc::new(UserScript::new(
            script,
            Some(PathBuf::from("heion-web-animations.js")),
        )));
        manager.add_script(Rc::new(UserScript::new(
            include_str!("../assets/web/github-signup.js").to_owned(),
            Some(PathBuf::from("heion-github-signup.js")),
        )));
        manager
    }

    pub fn hidpi_scale_factor(
        &self,
    ) -> Scale<f32, servo::DeviceIndependentPixel, servo::DevicePixel> {
        Scale::new(self.window.scale_factor() as f32)
    }

    /// Fill the saved login for this page into whatever form it has (⌘⇧L).
    ///
    /// Deliberately narrow. It runs only when asked, only for a host with a
    /// login saved for that very host (`www.` aside; see
    /// [`crate::passwords::Vault::for_fill`]), and the values reach the page as JSON literals
    /// rather than spliced into source — a password containing a quote or a
    /// newline is data, not syntax.
    ///
    /// The page may hold its sign-in form in a frame, such as a payment or
    /// single-sign-on frame from another site. Each document the tab shows is
    /// tried in turn, the top-level one first, with the login saved for that
    /// document's own host, until one has a sign-in field. What happened goes
    /// in the status line once the engine has answered.
    pub fn fill_saved_login(self: &Rc<Self>) {
        let Some(webview) = self.active_webview() else {
            return;
        };
        let state = Rc::downgrade(self);
        let page = webview.clone();
        webview.frames(move |frames| {
            let Some(state) = state.upgrade() else {
                return;
            };
            let top_host = frames.first().and_then(|frame| fill_host(&frame.url));
            let documents: std::collections::VecDeque<(servo::PipelineId, String)> = frames
                .iter()
                .filter_map(|frame| Some((frame.id, fill_host(&frame.url)?)))
                .filter(|(_, host)| state.vault.borrow().for_fill(host).is_some())
                .collect();
            if documents.is_empty() {
                let notice = match top_host {
                    Some(host) => crate::l10n::message(
                        "password-fill-no-login",
                        [("host", host.as_str().into())],
                    ),
                    None => crate::l10n::text("password-fill-https-only").to_owned(),
                };
                state.say_fill_outcome(notice);
                return;
            }
            state.fill_in_documents(page, documents);
        });
    }

    /// Fill the first of `documents` that has a sign-in field, trying the
    /// next whenever one answers that it has none.
    fn fill_in_documents(
        self: &Rc<Self>,
        webview: WebView,
        mut documents: std::collections::VecDeque<(servo::PipelineId, String)>,
    ) {
        let Some((frame, host)) = documents.pop_front() else {
            return;
        };
        let secret = {
            let vault = self.vault.borrow();
            vault
                .for_fill(&host)
                .and_then(|login| Some((vault.secret(&login)?, login)))
        };
        let Some((password, login)) = secret else {
            self.say_fill_outcome(crate::l10n::text("password-fill-secret-unavailable").to_owned());
            return;
        };
        let (Ok(username), Ok(password)) = (
            serde_json::to_string(&login.username),
            serde_json::to_string(&password),
        ) else {
            return;
        };
        // The first sign-in form's password field, and the username from the
        // same form, so a page with several forms fills the one that actually
        // asks for a password rather than the newsletter box at the bottom.
        let script = crate::passwords::fill_script(&username, &password, false);
        let state = Rc::downgrade(self);
        let page = webview.clone();
        webview.evaluate_javascript_in_frame(frame, script, move |result| {
            let Some(state) = state.upgrade() else {
                return;
            };
            match &result {
                Ok(value) => log::info!("filled the saved login for {host}: {value:?}"),
                Err(error) => log::warn!("could not fill the login for {host}: {error:?}"),
            }
            let none_here = matches!(
                &result,
                Ok(servo::JSValue::String(answer)) if answer == "no sign-in field"
            );
            if none_here && !documents.is_empty() {
                state.fill_in_documents(page, documents);
                return;
            }
            state.say_fill_outcome(crate::l10n::message(
                "password-fill-success",
                [("host", host.into())],
            ));
        });
    }

    /// Say in the status line what ⌘⇧L did. The status line is where the
    /// eye already is, and it is already ephemeral: the right place to say
    /// what happened without stealing focus from the form being filled.
    fn say_fill_outcome(&self, notice: String) {
        *self.status_text.borrow_mut() = Some(notice);
        self.window.request_redraw();
    }

    /// The webview showing in the active tab: none while a page saying its
    /// last load failed covers it, so that page is what gets painted and
    /// what the pointer and keyboard reach.
    pub fn active_webview(&self) -> Option<WebView> {
        self.browser
            .borrow()
            .active_tab()
            .filter(|tab| !matches!(tab.kind, crate::state::TabKind::Trouble(_)))
            .and_then(|tab| tab.webview.clone())
    }

    /// The active tab's webview, covered or not: what going back, going
    /// forward, reloading and loading an address act on.
    pub fn active_tab_webview(&self) -> Option<WebView> {
        self.browser
            .borrow()
            .active_tab()
            .and_then(|tab| tab.webview.clone())
    }

    /// Create the engine view for a tab and make it the active one.
    /// Internal Heion tabs never get a webview.
    pub fn open_tab(self: &Rc<Self>, tab_id: TabId, url: Url) {
        if crate::state::is_internal_scheme(url.scheme()) {
            self.activate_tab(tab_id);
            return;
        }
        self.open_tab_request(tab_id, UrlRequest::new(url));
    }

    /// Give the active tab's page an accessibility tree while an assistive
    /// technology is listening, and take it from every other tab, so what
    /// is read is always the page on screen.
    pub fn sync_accessibility(&self) {
        let listening = self.accessibility_active.get();
        let active = self.active_webview().map(|webview| webview.id());
        // A redraw normally changes no accessibility trees. Clone only the
        // views that need an update, and release the model before callbacks.
        let changes: Vec<_> = self
            .browser
            .borrow()
            .workspaces
            .iter()
            .flat_map(|workspace| &workspace.tabs)
            .filter_map(|tab| tab.webview.as_ref())
            .filter_map(|view| {
                let wanted = listening && Some(view.id()) == active;
                (wanted != view.accesskit_tree_id().is_some()).then(|| (view.clone(), wanted))
            })
            .collect();
        for (view, wanted) in changes {
            view.set_accessibility_active(wanted);
        }
    }

    /// Show `other` beside the active tab, giving it a webview first if it
    /// has none yet.
    pub fn start_split(self: &Rc<Self>, other: TabId) -> bool {
        let Some(active) = self.browser.borrow().active_tab else {
            return false;
        };
        if !self.browser.borrow_mut().start_split(other) {
            return false;
        }
        let missing = self
            .browser
            .borrow()
            .tab(other)
            .filter(|tab| tab.webview.is_none())
            .map(|tab| tab.url.clone());
        if let Some(url) = missing.and_then(|url| Url::parse(&url).ok()) {
            self.open_tab(other, url);
        }
        self.activate_tab(active);
        true
    }

    /// Whether `webview` is the page of a tab in a private Space, whose
    /// visits and icons Heion does not keep.
    pub fn webview_is_private(&self, webview: &WebView) -> bool {
        // A popup can notify us before it is adopted, and a closing page can
        // still post a callback. Neither has a safe place in regular history.
        let browser = self.browser.borrow();
        browser
            .tab_for_webview(webview)
            .is_none_or(|tab| browser.tab_is_private(tab.id))
    }

    pub fn active_space_is_private(&self) -> bool {
        let browser = self.browser.borrow();
        browser.workspaces[browser.active_workspace].private
    }

    pub fn stop_loading(&self) {
        let browser = self.browser.borrow();
        if let Some(view) = browser
            .active_tab()
            .filter(|tab| tab.loading)
            .and_then(|tab| tab.webview.as_ref())
        {
            view.stop();
        }
    }

    /// Close a private Space and its tabs. With the last of them gone, the
    /// private session's cookies and storage go too.
    pub fn close_private_space(self: &Rc<Self>, index: usize) {
        let closing_active = self.browser.borrow().active_workspace == index;
        if closing_active
            && self
                .browser
                .borrow()
                .workspaces
                .get(index)
                .is_some_and(|space| space.private)
        {
            self.leave_page_fullscreen();
        }
        let closed = self.browser.borrow_mut().remove_private_workspace(index);
        let Some(webviews) = closed else {
            return;
        };
        for webview in &webviews {
            self.forget_view(webview.id());
        }
        drop(webviews);
        if !self.browser.borrow().has_private_space() {
            self.servo.site_data_manager().clear_private_data();
            self.site_zoom.borrow_mut().forget_private();
        }
        if closing_active {
            let next = {
                let mut browser = self.browser.borrow_mut();
                let index = browser.active_workspace;
                browser
                    .tab_for_workspace(index)
                    .unwrap_or_else(|| browser.add_heion_page(index))
            };
            self.restore_or_activate(next);
        }
        self.window.request_redraw();
    }

    /// Back to one page: the active tab's.
    pub fn end_split(&self) {
        let active = {
            let mut browser = self.browser.borrow_mut();
            browser.split = None;
            browser.active_tab
        };
        if let Some(active) = active {
            self.activate_tab(active);
        }
    }

    /// Whether the active tab's page is fullscreen, which hides the chrome.
    pub fn page_is_fullscreen(&self) -> bool {
        self.page_fullscreen.get().is_some_and(|(id, _)| {
            self.active_webview()
                .is_some_and(|webview| webview.id() == id)
        })
    }

    /// Take the page out of fullscreen and put the window back as it was.
    /// For Escape, switching or closing the tab, and the window leaving
    /// fullscreen. The page's own notice that it left comes later and finds
    /// nothing left to do.
    pub fn leave_page_fullscreen(&self) {
        let Some((id, window_was_fullscreen)) = self.page_fullscreen.take() else {
            return;
        };
        if let Some(webview) = self.webview_by_id(id) {
            webview.exit_fullscreen();
        }
        if !window_was_fullscreen {
            self.window.set_fullscreen(None);
        }
        self.sync_visible_pages();
        self.window.request_redraw();
    }

    /// Open an address in a new tab of the active Space and show it.
    pub fn open_new_tab(self: &Rc<Self>, url: Url) {
        let tab_id = {
            let mut browser = self.browser.borrow_mut();
            let workspace = browser.active_workspace;
            browser.add_tab(workspace, url.as_str())
        };
        self.open_tab(tab_id, url);
    }

    /// Give a web view the Mac's location source, where there is one.
    fn with_location(&self, builder: WebViewBuilder) -> WebViewBuilder {
        #[cfg(target_os = "macos")]
        if let Some(location) = &self.location {
            return builder.geolocation_delegate(location.clone());
        }
        builder
    }

    pub fn open_tab_request(self: &Rc<Self>, tab_id: TabId, request: UrlRequest) {
        let address = request.url.to_string();
        log::debug!("HEION open_tab tab={tab_id:?} url={address}");
        let private = self.browser.borrow().tab_is_private(tab_id);
        let builder = WebViewBuilder::new(&self.servo, self.rendering_context.clone())
            .private(private)
            .url_request(request)
            .user_content_manager(self.web_compatibility.clone())
            .hidpi_scale_factor(self.hidpi_scale_factor())
            .delegate(self.clone());
        let webview = self.with_location(builder).build();
        #[cfg(servo_tab_volume)]
        if let Some(tab) = self.browser.borrow().tab(tab_id) {
            webview.set_volume(tab.sound.gain());
        }
        webview.notify_theme_change(engine_theme(self.dark_theme.get()));
        {
            let mut browser = self.browser.borrow_mut();
            if let Some(tab) = browser.tab_mut(tab_id) {
                tab.webview = Some(webview);
                // A tab with an engine view is a web tab, whatever it was before.
                tab.kind = crate::state::TabKind::Web;
                if tab.url != address {
                    tab.url = address;
                    tab.title = tab.url.clone();
                }
                browser.mark_session_dirty();
            }
        }
        self.activate_tab(tab_id);
    }

    /// Release everything that keeps the engine alive, so the `Servo` handle is
    /// dropped and its `Drop` tells the constellation to exit — which is what
    /// makes Servo write the cookie jar, auth cache and HSTS list out to
    /// `config_dir`. The webviews each hold a clone of the shared delegate,
    /// which is an `Rc` back to this state, so without clearing them the cycle
    /// keeps the engine alive until the process dies and nothing is saved.
    ///
    /// Open questions go first. A page's script waits inside `alert()` for its
    /// answer, and the engine waits for the script before it exits. Dropping
    /// a question answers it.
    pub fn shutdown(&self) {
        self.controls.take();
        self.library.borrow_mut().save();
        {
            let mut browser = self.browser.borrow_mut();
            browser.save_session();
            for workspace in &mut browser.workspaces {
                for tab in &mut workspace.tabs {
                    tab.webview = None;
                }
            }
        }
        self.pending_popups.borrow_mut().clear();
        self.pending_closes.borrow_mut().clear();
    }

    /// Propagate a chrome theme change to every live webview so pages see the
    /// matching prefers-color-scheme.
    pub fn set_engine_theme(&self, dark: bool) {
        self.dark_theme.set(dark);
        let browser = self.browser.borrow();
        for workspace in &browser.workspaces {
            for tab in &workspace.tabs {
                if let Some(webview) = &tab.webview {
                    webview.notify_theme_change(engine_theme(dark));
                }
            }
        }
    }

    /// Show the tab a clicked notification came from, if it is still open.
    pub fn show_notified_tab(self: &Rc<Self>, tab: TabId) {
        if self.browser.borrow().tab(tab).is_some() {
            self.restore_or_activate(tab);
        }
    }

    /// Hand a page's notification to the system's notification centre.
    fn send_system_notification(&self, tab: TabId, notification: &servo::Notification) {
        use crate::system_notifications::{Outgoing, picture};
        let outgoing = Outgoing {
            tab,
            title: notification.title.clone(),
            body: notification.body.clone(),
            tag: notification.tag.clone(),
            silent: notification.silent == Some(true),
            icon: picture!(notification.icon_resource),
            image: picture!(notification.image_resource),
        };
        #[cfg(any(target_os = "macos", target_os = "windows"))]
        crate::system_notifications::show(outgoing);
        #[cfg(all(unix, not(target_os = "macos")))]
        crate::freedesktop::notify(outgoing);
    }

    /// Show the selected tab and hide the others. Servo throttles hidden views.
    pub fn activate_tab(&self, tab_id: TabId) {
        let leaving_fullscreen = self.page_fullscreen.get().is_some_and(|(id, _)| {
            self.browser
                .borrow()
                .tab(tab_id)
                .and_then(|tab| tab.webview.as_ref())
                .is_none_or(|webview| webview.id() != id)
        });
        if leaving_fullscreen {
            self.leave_page_fullscreen();
        }
        if !self.browser.borrow_mut().select_tab(tab_id) {
            return;
        }
        self.status_text.borrow_mut().take();
        self.sync_visible_pages();
        self.window.request_redraw();
    }

    // Both panes share a rendering context. Hide the companion before the
    // fullscreen resize, then restore it without changing tab recency.
    fn sync_visible_pages(&self) {
        let browser = self.browser.borrow();
        let beside = browser
            .split_beside()
            .filter(|_| self.page_fullscreen.get().is_none())
            .map(|(other, _)| other);
        for workspace in &browser.workspaces {
            for tab in &workspace.tabs {
                let Some(webview) = &tab.webview else {
                    continue;
                };
                let active = Some(tab.id) == browser.active_tab;
                webview.set_focused(active && self.window.has_focus());
                if active || Some(tab.id) == beside {
                    webview.show();
                } else {
                    webview.hide();
                }
            }
        }
    }

    /// Close, sleep and crash all retire the same per-view state. Schedule
    /// favicon cleanup even if no remaining page ever publishes a new icon.
    fn forget_view(&self, id: servo::WebViewId) {
        self.quiet.borrow_mut().remove(&id);
        self.favicons_dirty.borrow_mut().insert(id);
        self.controls.borrow_mut().forget(id, false);
    }

    /// Release background views and recreate them when their tabs are chosen.
    pub fn suspend_tabs(&self, tabs: &[TabId]) -> usize {
        let released: Vec<WebView> = {
            let mut browser = self.browser.borrow_mut();
            tabs.iter()
                .filter_map(|id| browser.suspend_tab(*id))
                .collect()
        };
        // Dropped outside the model borrow, as closing a tab does: releasing
        // a view can call back into the delegate.
        for webview in &released {
            self.forget_view(webview.id());
        }
        let count = released.len();
        drop(released);
        self.window.request_redraw();
        count
    }

    pub fn close_tab(self: &Rc<Self>, tab_id: TabId) {
        log::debug!("HEION close_tab tab={tab_id:?}");
        let closing_fullscreen = self.page_fullscreen.get().is_some_and(|(id, _)| {
            self.browser
                .borrow()
                .tab(tab_id)
                .and_then(|tab| tab.webview.as_ref())
                .is_some_and(|webview| webview.id() == id)
        });
        if closing_fullscreen {
            self.leave_page_fullscreen();
        }
        let (closing, next) = {
            let mut browser = self.browser.borrow_mut();
            let was_active = browser.active_tab == Some(tab_id);
            if browser.split.is_some_and(|pair| pair.contains(&tab_id)) {
                browser.split = None;
            }
            if was_active {
                browser.command_bar = None;
            }
            let Some(tab) = browser.tab_mut(tab_id) else {
                return;
            };
            let closing = if let Some(pin) = &tab.pin_anchor {
                tab.url.clone_from(&pin.url);
                tab.title.clone_from(&pin.title);
                tab.clear_playback();
                tab.loading = false;
                tab.can_go_back = false;
                tab.can_go_forward = false;
                let webview = tab.webview.take();
                if was_active {
                    browser.active_tab = browser.workspaces[browser.active_workspace]
                        .tabs
                        .iter()
                        .rev()
                        .find(|tab| tab.id != tab_id && !tab.pinned)
                        .map(|tab| tab.id);
                }
                webview
            } else {
                browser.remove_tab(tab_id)
            };
            let next = was_active.then(|| {
                browser.active_tab.unwrap_or_else(|| {
                    let workspace = browser.active_workspace;
                    browser.add_heion_page(workspace)
                })
            });
            browser.mark_session_dirty();
            (closing, next)
        };
        // Release the engine view after leaving the model borrow, and with it
        // whatever its page was still asking.
        if let Some(webview) = &closing {
            self.forget_view(webview.id());
        }
        drop(closing);
        if let Some(next) = next {
            self.restore_or_activate(next);
        }
        self.window.request_redraw();
    }

    /// Sleeping and restored web tabs have a URL but no engine view yet.
    fn restore_or_activate(self: &Rc<Self>, next: TabId) {
        let restored = self
            .browser
            .borrow()
            .tab(next)
            .filter(|tab| tab.kind == crate::state::TabKind::Web && tab.webview.is_none())
            .and_then(|tab| Url::parse(&tab.url).ok());
        if let Some(url) = restored {
            self.open_tab(next, url);
        } else {
            self.activate_tab(next);
        }
    }

    /// Adopt script-created popups as tabs, drop script-closed webviews, and
    /// refresh per-tab UI state from the engine's cached values. Called once
    /// per event-loop turn, after `spin_event_loop`.
    pub fn sync(self: &Rc<Self>) {
        // Take both queues before iterating. A `drain` iterator holds the `RefMut` for the whole
        // body, and the body re-enters the engine: adopting a popup focuses a
        // webview, and closing a tab drops the last handle to one. Either can
        // dispatch a delegate callback that pushes onto the very queue being
        // drained -- `request_create_new` and `notify_closed` below both do --
        // and that second borrow_mut panics. This is the hazard the
        // queue-and-drain note in docs/ARCHITECTURE.md warns about; taking the queue
        // first is what avoids it.
        let popups = std::mem::take(&mut *self.pending_popups.borrow_mut());
        for (opener, webview, behind) in popups {
            // Servo inherits the opener's storage session. Never assign its
            // popup to a Space that happened to be active at the next redraw.
            let owner = self
                .browser
                .borrow()
                .workspaces
                .iter()
                .enumerate()
                .find_map(|(index, space)| {
                    space
                        .tabs
                        .iter()
                        .find(|tab| tab.webview.as_ref().is_some_and(|view| view.id() == opener))
                        .map(|tab| (index, tab.id))
                });
            let Some((workspace, parent)) = owner else {
                self.forget_view(webview.id());
                continue;
            };
            webview.set_hidpi_scale_factor(self.hidpi_scale_factor());
            webview.notify_theme_change(engine_theme(self.dark_theme.get()));
            let mut browser = self.browser.borrow_mut();
            let show = !behind && browser.active_tab == Some(parent);
            let url = webview.url().map(|u| u.to_string()).unwrap_or_default();
            let id = browser.add_tab(workspace, url.as_str());
            if let Some(tab) = browser.tab_mut(id) {
                // A popup can publish its title before adoption. Start the
                // idle timer here, even when it opens in the background.
                if let Some(title) = webview.page_title().filter(|title| !title.is_empty()) {
                    tab.title = title;
                }
                tab.last_seen = Some(std::time::Instant::now());
                tab.webview = Some(webview.clone());
            }
            drop(browser);
            self.restore_zoom(&webview, &url);
            if !show {
                webview.set_focused(false);
                webview.hide();
            } else {
                self.activate_tab(id);
            }
        }

        let closes = self.pending_closes.take();
        for webview in closes {
            let tab_id = self
                .browser
                .borrow_mut()
                .tab_for_webview_mut(&webview)
                .map(|tab| tab.id);
            if let Some(tab_id) = tab_id {
                self.close_tab(tab_id);
            }
        }

        // Title and URL notifications carry owned strings. Polling both for
        // every tab cloned them all on every frame. Keep only the cheap flags
        // here: reload() can change load_status without a delegate notification.
        let mut browser = self.browser.borrow_mut();
        for tab in browser
            .workspaces
            .iter_mut()
            .flat_map(|space| &mut space.tabs)
        {
            if let Some(view) = &tab.webview {
                tab.loading = !load_settled(view.load_status());
                tab.can_go_back = view.can_go_back();
                tab.can_go_forward = view.can_go_forward();
            }
        }

        let title = browser.active_tab().map_or("", |tab| tab.title.as_str());
        if self.last_window_title.borrow().as_deref() == Some(title) {
            return;
        }
        *self.last_window_title.borrow_mut() = Some(title.to_owned());
        let title = if title.is_empty() {
            heion_core::APP_NAME.to_owned()
        } else {
            format!("{title} — {}", heion_core::APP_NAME)
        };
        drop(browser);
        self.window.set_title(&title);
    }
}

impl AppState {
    /// The webview with this id, in any tab of any Space.
    pub fn webview_by_id(&self, id: servo::WebViewId) -> Option<WebView> {
        self.browser
            .borrow()
            .workspaces
            .iter()
            .flat_map(|workspace| workspace.tabs.iter())
            .filter_map(|tab| tab.webview.as_ref())
            .find(|webview| webview.id() == id)
            .cloned()
    }

    /// A login picked from the list under a sign-in field: fill it into
    /// that field's form. The engine runs the script only if the field's
    /// document is still the one shown there, so a frame or page that has
    /// moved on meanwhile gets nothing.
    pub fn fill_picked_login(&self, fill: crate::controls::Fill) {
        let Some(webview) = self.webview_by_id(fill.webview) else {
            return;
        };
        let Some(password) = self.vault.borrow().secret(&fill.login) else {
            self.toasts.borrow_mut().raise(
                crate::l10n::text("password-fill-secret-unavailable").to_owned(),
                String::new(),
                "heion-password-fill".to_owned(),
                false,
                std::time::Instant::now(),
            );
            self.window.request_redraw();
            return;
        };
        let (Ok(username), Ok(password)) = (
            serde_json::to_string(&fill.login.username),
            serde_json::to_string(&password),
        ) else {
            return;
        };
        let host = fill.host;
        webview.evaluate_javascript_in_frame(
            fill.frame,
            crate::passwords::fill_script(&username, &password, true),
            move |result| match result {
                Ok(value) => log::info!("filled a saved login for {host}: {value:?}"),
                Err(error) => log::warn!("could not fill the login for {host}: {error:?}"),
            },
        );
    }

    /// A text-like field got focus: note it, for the engine to be asked
    /// which document it is in (the page's or a frame's) and, if logins are
    /// saved for that document's host, for the document to be asked whether
    /// the field is for signing in.
    fn consider_login_offer(&self, webview: &WebView, control: &servo::InputMethodControl) {
        use servo::InputMethodType;
        if !matches!(
            control.input_method_type(),
            InputMethodType::Password
                | InputMethodType::Text
                | InputMethodType::Email
                | InputMethodType::Tel
        ) {
            return;
        }
        if self.vault.borrow().is_empty() {
            return;
        }
        self.controls
            .borrow_mut()
            .focus_login_field(crate::controls::LoginField {
                webview: webview.id(),
                control: control.id(),
                position: control.position(),
                frame: None,
                host: String::new(),
                logins: Vec::new(),
            });
    }

    fn show_input_method(&self, control: servo::InputMethodControl) {
        use winit::dpi::{LogicalPosition, LogicalSize};

        self.visible_input_method.set(Some(control.id()));
        let position = control.position();
        let scale = self.window.scale_factor() as f32;
        let (left, top) = self.content_origin.get();
        self.window.set_ime_allowed(true);
        self.window.set_ime_cursor_area(
            LogicalPosition::new(
                left + position.min.x as f32 / scale,
                top + position.min.y as f32 / scale,
            ),
            LogicalSize::new(
                (position.max.x - position.min.x) as f32 / scale,
                (position.max.y - position.min.y) as f32 / scale,
            ),
        );
    }

    /// Ask for one file, for the settings page's imports, and hand the
    /// answer to `done` once the user has chosen or cancelled.
    #[cfg(target_os = "macos")]
    pub fn pick_file(&self, done: impl FnOnce(Option<std::path::PathBuf>) + 'static) {
        self.open_panel(false, move |paths| done(paths.into_iter().next()));
    }

    /// The desktop's own file chooser, through its portal: GTK's on GNOME,
    /// Plasma's on KDE.
    #[cfg(all(unix, not(target_os = "macos")))]
    pub fn pick_file(&self, done: impl FnOnce(Option<std::path::PathBuf>) + 'static) {
        crate::freedesktop::choose(crate::freedesktop::Choose::File, move |paths| {
            done(paths.into_iter().next());
        });
    }

    #[cfg(target_os = "windows")]
    pub fn pick_file(&self, done: impl FnOnce(Option<std::path::PathBuf>) + 'static) {
        done(crate::platform::pick_file());
    }

    /// Ask for one folder, for where downloads are saved.
    #[cfg(target_os = "macos")]
    pub fn pick_folder(&self, done: impl FnOnce(Option<std::path::PathBuf>) + 'static) {
        self.panel(false, true, move |paths| done(paths.into_iter().next()));
    }

    #[cfg(all(unix, not(target_os = "macos")))]
    pub fn pick_folder(&self, done: impl FnOnce(Option<std::path::PathBuf>) + 'static) {
        crate::freedesktop::choose(crate::freedesktop::Choose::Folder, move |paths| {
            done(paths.into_iter().next());
        });
    }

    #[cfg(target_os = "windows")]
    pub fn pick_folder(&self, done: impl FnOnce(Option<std::path::PathBuf>) + 'static) {
        done(crate::platform::pick_folder());
    }

    /// Ask where to save a new file, suggesting `name`: the system save panel
    /// as a sheet on the window. It asks before replacing a file. `done`
    /// gets `None` if the user cancelled.
    #[cfg(target_os = "macos")]
    pub fn pick_save_path(
        &self,
        name: &str,
        done: impl FnOnce(Option<std::path::PathBuf>) + 'static,
    ) {
        use std::cell::Cell;
        use std::path::PathBuf;

        use block2::RcBlock;
        use objc2::MainThreadMarker;
        use objc2_app_kit::{NSModalResponse, NSModalResponseOK, NSSavePanel};
        use objc2_foundation::NSString;

        let window = crate::vibrancy::content_view(&self.window).and_then(|view| view.window());
        let (Some(mtm), Some(window)) = (MainThreadMarker::new(), window) else {
            done(None);
            return;
        };
        let panel = NSSavePanel::savePanel(mtm);
        panel.setNameFieldStringValue(&NSString::from_str(name));
        panel.setCanCreateDirectories(true);
        let chosen = panel.clone();
        let done = Cell::new(Some(done));
        let handler = RcBlock::new(move |response: NSModalResponse| {
            let path = (response == NSModalResponseOK)
                .then(|| chosen.URL())
                .flatten()
                .and_then(|url| url.path())
                .map(|path| PathBuf::from(path.to_string()));
            if let Some(done) = done.take() {
                done(path);
            }
        });
        panel.beginSheetModalForWindow_completionHandler(&window, &handler);
    }

    #[cfg(all(unix, not(target_os = "macos")))]
    pub fn pick_save_path(
        &self,
        name: &str,
        done: impl FnOnce(Option<std::path::PathBuf>) + 'static,
    ) {
        crate::freedesktop::save(name, done);
    }

    #[cfg(target_os = "windows")]
    pub fn pick_save_path(
        &self,
        name: &str,
        done: impl FnOnce(Option<std::path::PathBuf>) + 'static,
    ) {
        done(crate::platform::pick_save_path(name));
    }

    /// Show the system open panel as a sheet on the window, and hand `done`
    /// the chosen files, none if cancelled, once the user is finished.
    ///
    /// A sheet and not `runModal`: a modal panel runs the event loop inside
    /// the winit event being handled, and winit aborts Heion the moment one
    /// of the panel's own events reaches it there.
    #[cfg(target_os = "macos")]
    fn open_panel(&self, multiple: bool, done: impl FnOnce(Vec<std::path::PathBuf>) + 'static) {
        self.panel(multiple, false, done);
    }

    /// The open panel, for files or, with `folders`, for folders only.
    #[cfg(target_os = "macos")]
    fn panel(
        &self,
        multiple: bool,
        folders: bool,
        done: impl FnOnce(Vec<std::path::PathBuf>) + 'static,
    ) {
        use std::cell::Cell;
        use std::path::PathBuf;

        use block2::RcBlock;
        use objc2::MainThreadMarker;
        use objc2_app_kit::{NSModalResponse, NSModalResponseOK, NSOpenPanel};

        let window = crate::vibrancy::content_view(&self.window).and_then(|view| view.window());
        let (Some(mtm), Some(window)) = (MainThreadMarker::new(), window) else {
            done(Vec::new());
            return;
        };
        let panel = NSOpenPanel::openPanel(mtm);
        panel.setCanChooseFiles(!folders);
        panel.setCanChooseDirectories(folders);
        if folders {
            panel.setCanCreateDirectories(true);
        }
        panel.setAllowsMultipleSelection(multiple);
        let chosen = panel.clone();
        // AppKit calls the handler once; the cell lets a one-shot closure
        // live in a block it could in principle call again.
        let done = Cell::new(Some(done));
        let handler = RcBlock::new(move |response: NSModalResponse| {
            let paths = if response == NSModalResponseOK {
                chosen
                    .URLs()
                    .iter()
                    .filter_map(|url| url.path())
                    .map(|path| PathBuf::from(path.to_string()))
                    .collect()
            } else {
                Vec::new()
            };
            if let Some(done) = done.take() {
                done(paths);
            }
        });
        panel.beginSheetModalForWindow_completionHandler(&window, &handler);
    }

    /// Answer a `<input type=file>` request with the system open panel.
    #[cfg(target_os = "macos")]
    fn run_file_picker(&self, mut picker: servo::FilePicker) {
        let multiple = picker.allow_select_multiple();
        self.open_panel(multiple, move |paths| {
            if paths.is_empty() {
                picker.dismiss();
            } else {
                picker.select(&paths);
                picker.submit();
            }
        });
    }

    /// Answer a `<input type=file>` request with the desktop's file chooser.
    /// The page waits while the chooser is open; the window does not.
    #[cfg(all(unix, not(target_os = "macos")))]
    fn run_file_picker(&self, mut picker: servo::FilePicker) {
        let what = if picker.allow_select_multiple() {
            crate::freedesktop::Choose::Files
        } else {
            crate::freedesktop::Choose::File
        };
        crate::freedesktop::choose(what, move |paths| {
            if paths.is_empty() {
                picker.dismiss();
            } else {
                picker.select(&paths);
                picker.submit();
            }
        });
    }

    /// Windows asks its own dialog, through PowerShell.
    #[cfg(target_os = "windows")]
    fn run_file_picker(&self, mut picker: servo::FilePicker) {
        let paths = crate::platform::pick_files(picker.allow_select_multiple());
        if paths.is_empty() {
            picker.dismiss();
            return;
        }
        picker.select(&paths);
        picker.submit();
    }
}

impl servo::WebViewDelegate for AppState {
    /// Report the real display and window geometry.
    ///
    /// Without this `window.screen` is 0x0, and sites that size themselves
    /// against the screen rather than the viewport — Google's search results
    /// among them — decide they are on a tiny device and serve their mobile
    /// layout into a desktop window.
    fn screen_geometry(&self, _webview: WebView) -> Option<servo::ScreenGeometry> {
        // On Wayland a window is on no monitor until its surface first
        // enters one, and there is no primary monitor at all, so a page that
        // reads `screen` as it loads would get 0 × 0. Any monitor is a better
        // answer than none, and the right one replaces it a moment later.
        let monitor = self
            .window
            .current_monitor()
            .or_else(|| self.window.primary_monitor())
            .or_else(|| self.window.available_monitors().next())?;
        let monitor_size = monitor.size();
        let size = servo::DeviceIntSize::new(monitor_size.width as i32, monitor_size.height as i32);

        let outer = self.window.outer_size();
        let position = self.window.outer_position().unwrap_or_default();
        // What is left of the screen once the menu bar, the Dock, taskbars
        // and panels are taken out, which is what `screen.availWidth` and
        // `screen.availHeight` promise.
        let available_size =
            crate::work_area::available_size(&self.window, &monitor).unwrap_or(size);
        Some(servo::ScreenGeometry {
            size,
            available_size,
            window_rect: servo::DeviceIntRect::from_origin_and_size(
                servo::DeviceIntPoint::new(position.x, position.y),
                servo::DeviceIntSize::new(outer.width as i32, outer.height as i32),
            ),
        })
    }

    fn notify_new_frame_ready(&self, webview: WebView) {
        // Only for the tab that is actually on screen.
        //
        // The engine signals this at the display's refresh rate, and it does so
        // whether or not the frame it just produced is one anybody can see. On
        // an internal page — `heion://newtab`, Settings, downloads — the active
        // tab has no webview at all and the engine's output is not composited,
        // yet every one of those signals asked for a full chrome repaint: the
        // whole UI re-run, tessellated and uploaded, a hundred and twelve times
        // a second, for a page that is a still image. That is the "idle CPU
        // near zero" line in docs/TESTING.md, and it had never been true on the
        // new tab page.
        //
        // A frame from a background tab is likewise not worth a repaint; the
        // tab is hidden and throttled, and switching to it asks for one anyway.
        let showing = {
            let browser = self.browser.borrow();
            let shows = |tab: Option<&crate::state::Tab>| {
                tab.and_then(|tab| tab.webview.as_ref())
                    .is_some_and(|shown| shown.id() == webview.id())
            };
            shows(browser.active_tab())
                || (self.page_fullscreen.get().is_none()
                    && browser
                        .split_beside()
                        .is_some_and(|(other, _)| shows(browser.tab(other))))
        };
        if !showing {
            return;
        }
        if !self.page_frame_ready.replace(true) {
            self.window.request_redraw();
        }
    }

    /// Servo reports the URL for same-document navigation too, which is the
    /// only signal for a `pushState` route change — and the reason the address
    /// bar used to go stale on sites that use them.
    fn notify_url_changed(&self, webview: WebView, url: Url) {
        let tab = self
            .browser
            .borrow()
            .tab_for_webview(&webview)
            .map(|tab| tab.id.get());
        let mut extensions = self.extensions.borrow_mut();
        extensions.navigating(&webview, tab);
        extensions.page_load(&webview, webview.load_status());
        drop(extensions);
        // A page that failed is not a visit, and the address bar keeps the
        // address of the page explaining why.
        if self
            .browser
            .borrow_mut()
            .tab_for_webview_mut(&webview)
            .is_some_and(|tab| matches!(tab.kind, crate::state::TabKind::Trouble(_)))
        {
            return;
        }
        self.restore_zoom(&webview, url.as_str());
        let title = webview.page_title().unwrap_or_default();
        if !self.webview_is_private(&webview) {
            self.library
                .borrow_mut()
                .record(url.as_str(), &title, now());
        }
        let mut browser = self.browser.borrow_mut();
        if let Some(tab) = browser.tab_for_webview_mut(&webview)
            && tab.url != url.as_str()
        {
            tab.url = url.into();
            // Same-document navigation may keep the existing document title.
            tab.title = if title.is_empty() {
                tab.url.clone()
            } else {
                title
            };
            browser.mark_session_dirty();
        }
        drop(browser);
        self.window.request_redraw();
    }

    fn notify_page_title_changed(&self, webview: WebView, title: Option<String>) {
        let title = title.filter(|title| !title.is_empty());
        if let Some(title) = &title
            && !self.webview_is_private(&webview)
            && let Some(url) = webview.url()
        {
            self.library.borrow_mut().update_title(url.as_str(), title);
        }
        let mut browser = self.browser.borrow_mut();
        if let Some(tab) = browser.tab_for_webview_mut(&webview)
            && !matches!(tab.kind, TabKind::Trouble(_))
            && tab.title != title.as_deref().unwrap_or(&tab.url)
        {
            tab.title = title.unwrap_or_else(|| tab.url.clone());
            browser.mark_session_dirty();
        }
        drop(browser);
        self.window.request_redraw();
    }

    /// The page reports what the pointer is over. This is the link-target
    /// overlay every browser has in the bottom-left, and it is a security
    /// feature as much as a convenience: it is how somebody checks where a
    /// link actually goes before clicking it.
    fn notify_status_text_changed(&self, webview: WebView, status: Option<String>) {
        if self
            .active_webview()
            .is_none_or(|active| active.id() != webview.id())
            || *self.status_text.borrow() == status
        {
            return;
        }
        *self.status_text.borrow_mut() = status;
        self.window.request_redraw();
    }

    /// A page ran `beforeunload` and wants to ask before navigating away.
    ///
    /// Dropping the request allows it, which is the wrong default for the one
    /// dialog whose entire purpose is to stop you losing a half-filled form —
    /// so it is queued and asked like any other page-initiated dialog.
    /// A page raised a notification.
    ///
    /// It is shown over the page as a toast, and kept behind the bell. When
    /// Heion is not the window in front it goes to the system's notification
    /// centre as well, with the page's icon and image where the platform
    /// shows them; clicking either brings back the tab that raised it.
    fn show_notification(&self, webview: WebView, notification: servo::Notification) {
        let Some(tab) = self
            .browser
            .borrow()
            .tab_for_webview(&webview)
            .map(|tab| tab.id)
        else {
            // A view with no tab of its own still gets its toast.
            self.toasts.borrow_mut().raise(
                notification.title,
                notification.body,
                notification.tag,
                notification.require_interaction,
                std::time::Instant::now(),
            );
            self.window.request_redraw();
            return;
        };
        let delivery = crate::system_notifications::delivery(self.window.has_focus());
        if delivery == crate::system_notifications::Delivery::WindowAndSystem {
            self.send_system_notification(tab, &notification);
        }
        self.toasts.borrow_mut().raise_from_page(
            crate::notifications::Raised {
                tab,
                title: notification.title,
                body: notification.body,
                tag: notification.tag,
                sticky: notification.require_interaction,
            },
            std::time::Instant::now(),
        );
        self.window.request_redraw();
    }

    fn request_unload(&self, webview: WebView, unload_request: servo::AllowOrDenyRequest) {
        self.controls
            .borrow_mut()
            .push_unload(webview.id(), unload_request);
        self.window.request_redraw();
    }

    /// A page offering to open links of a scheme, or taking that back.
    /// Servo has already checked the scheme and that the handler address is
    /// on the page's own origin.
    fn request_protocol_handler(
        &self,
        webview: WebView,
        registration: servo::protocol_handler::ProtocolHandlerRegistration,
        request: servo::AllowOrDenyRequest,
    ) {
        // Even unregistering would change the regular profile.
        if self.webview_is_private(&webview) {
            return request.deny();
        }
        let scheme = registration.scheme;
        let template = registration.url.to_string();
        if registration.register_or_unregister == servo::RegisterOrUnregister::Unregister {
            self.protocol_handlers
                .borrow_mut()
                .unregister(&scheme, &template);
            return request.allow();
        }
        // Answered already: a site is not asked twice.
        match self.protocol_handlers.borrow().decision(&scheme, &template) {
            Some(crate::protocol_handlers::Decision::Allow) => return request.allow(),
            Some(crate::protocol_handlers::Decision::Block) => return request.deny(),
            Some(crate::protocol_handlers::Decision::Ask) | None => {},
        }
        let this_page = || crate::l10n::text("dialog-this-page").to_owned();
        let host = registration
            .url
            .host_str()
            .map_or_else(this_page, str::to_owned);
        let top = webview
            .url()
            .and_then(|url| url.host_str().map(str::to_owned))
            .unwrap_or_else(this_page);
        self.controls.borrow_mut().push_handler_offer(
            webview.id(),
            request,
            scheme,
            template,
            host,
            top,
        );
        self.window.request_redraw();
    }

    /// A link whose scheme a site handles opens on that site, in the same
    /// tab. One the engine cannot load, such as `mailto:`, is offered to the
    /// system's app for it. Everything else goes ahead.
    fn request_navigation(&self, webview: WebView, request: servo::NavigationRequest) {
        let destination = self.protocol_handlers.borrow().destination(&request.url);
        if let Some(destination) = destination {
            request.deny();
            webview.load(destination);
            return;
        }
        if crate::external_links::engine_loads(&request.url) {
            return request.allow();
        }
        let url = request.url.clone();
        request.deny();
        let app = crate::external_links::default_app(&url);
        if app == Some(None) {
            *self.status_text.borrow_mut() = Some(crate::l10n::message(
                "dialog-open-elsewhere-no-app",
                [("scheme", url.scheme().to_owned().into())],
            ));
            self.window.request_redraw();
            return;
        }
        let host = webview
            .url()
            .and_then(|url| url.host_str().map(str::to_owned))
            .unwrap_or_else(|| crate::l10n::text("dialog-this-page").to_owned());
        self.controls
            .borrow_mut()
            .push_external(webview.id(), url, host, app.flatten());
        self.window.request_redraw();
    }

    /// A page asked for a capability that needs the user's say-so.
    ///
    fn request_permission(&self, webview: WebView, request: servo::PermissionRequest) {
        use crate::site_permissions::Kind;
        let kind = Kind::of(request.feature());
        let private = self.webview_is_private(&webview);
        let capture = matches!(kind, Some(Kind::Camera | Kind::Microphone));
        let page = webview.url();
        let requester = request.requesting_origin();
        let top_origin = page.as_ref().map(|url| url.origin().ascii_serialization());
        let same_origin = requester != "null" && top_origin.as_deref() == Some(requester);
        if capture {
            let active = self
                .active_webview()
                .is_some_and(|view| view.id() == webview.id());
            if crate::site_permissions::capture_origin(page.as_ref(), requester, active).is_none() {
                return request.deny();
            }
        }
        let remembered = kind
            .filter(|_| !private && same_origin)
            .and_then(|kind| self.site_permissions.borrow().decision(requester, kind));
        match remembered {
            Some(crate::site_permissions::Decision::Allow) => {
                return self
                    .controls
                    .borrow_mut()
                    .allow_permission(webview.id(), request);
            },
            Some(crate::site_permissions::Decision::Block) => return request.deny(),
            Some(crate::site_permissions::Decision::Ask) | None => {},
        }
        // Named by the document that asked, which for a frame is not the
        // page in the address bar. An opaque origin has no name to give.
        let this_page = || crate::l10n::text("dialog-this-page").to_owned();
        let host = if requester == "null" {
            this_page()
        } else {
            requester.to_owned()
        };
        let top = top_origin
            .filter(|url| url != "null")
            .unwrap_or_else(this_page);
        self.controls.borrow_mut().push_permission(
            webview.id(),
            request,
            host,
            top,
            private || !same_origin,
        );
        self.window.request_redraw();
    }

    fn notify_history_changed(&self, _webview: WebView, _entries: Vec<Url>, _current: usize) {
        self.window.request_redraw();
    }

    fn load_web_resource(&self, webview: WebView, load: servo::WebResourceLoad) {
        let request = load.request();
        if request.is_for_main_frame || !crate::blocking::web(request.url.as_url()) {
            return;
        }
        let Some(page) = webview.url().filter(crate::blocking::web) else {
            return;
        };
        let private = self.webview_is_private(&webview);
        if self.blocking.borrow_mut().blocks(&page, request, private)
            || self
                .extensions
                .borrow()
                .blocks(&page, request.url.as_url(), private)
        {
            let response = servo::WebResourceResponse::new(request.url.as_url().clone());
            load.intercept(response).cancel();
        }
    }

    fn notify_load_status_changed(&self, webview: WebView, status: LoadStatus) {
        let mut extensions = self.extensions.borrow_mut();
        if status == LoadStatus::Started {
            let tab = self
                .browser
                .borrow()
                .tab_for_webview(&webview)
                .map(|tab| tab.id.get());
            extensions.navigating(&webview, tab);
        } else {
            extensions.page_load(&webview, status);
        }
        drop(extensions);
        if matches!(status, LoadStatus::HeadParsed | LoadStatus::Complete)
            && let Some(page) = webview.url().filter(crate::blocking::web)
        {
            let private = self.webview_is_private(&webview);
            let blocker = self.blocking.borrow();
            if status == LoadStatus::HeadParsed {
                let mut css = self.extensions.borrow().css_for(&page, private);
                css.push_str(&blocker.site_css(&page, private));
                crate::blocking::apply_styles(&webview, &page, &css);
            } else {
                blocker.hide_placeholders(&webview, &page, private);
            }
        }

        // A new load in a tab covered by a failed one — trying again, going
        // back, following a typed address — uncovers the webview. If it fails
        // too, `notify_load_failed` covers it again.
        if status == LoadStatus::Started {
            self.quiet.borrow_mut().remove(&webview.id());
            // What the leaving page asked is no longer anyone's to answer.
            self.controls.borrow_mut().forget(webview.id(), true);
            let mut browser = self.browser.borrow_mut();
            if let Some(tab) = browser.tab_for_webview_mut(&webview)
                && matches!(tab.kind, crate::state::TabKind::Trouble(_))
            {
                tab.kind = crate::state::TabKind::Web;
                if let Some(url) = webview.url() {
                    tab.url = url.to_string();
                }
                browser.mark_session_dirty();
            }
        }
        // The new document has replaced the old one. A download or a
        // same-document route change can leave the old player running.
        if status == LoadStatus::HeadParsed
            && let Some(tab) = self.browser.borrow_mut().tab_for_webview_mut(&webview)
        {
            tab.clear_playback();
            // A script in the new head can already be using the devices.
            // There won't be another start event when the body arrives.
            #[cfg(servo_capture)]
            {
                let (camera, microphone) = webview.capture_devices();
                tab.capture = crate::state::Capture::from_devices(camera, microphone);
            }
        }
        if load_settled(status) {
            let vault = self.vault.borrow();
            self.controls
                .borrow_mut()
                .loaded(webview.id(), |host, username| {
                    vault.contains(host, username)
                });
        }
        self.window.request_redraw();
    }

    fn request_create_new(&self, parent_webview: WebView, request: servo::CreateNewWebViewRequest) {
        log::debug!(
            "HEION request_create_new from parent {:?}",
            parent_webview.id()
        );
        let builder = request
            .builder(self.rendering_context.clone())
            .user_content_manager(self.web_compatibility.clone())
            .hidpi_scale_factor(parent_webview.hidpi_scale_factor())
            .delegate(parent_webview.delegate());
        let webview = self.with_location(builder).build();
        // Adopted as a tab, and brought to the front unless it stays behind,
        // in the next `sync`.
        self.pending_popups.borrow_mut().push((
            parent_webview.id(),
            webview,
            self.opens_behind.replace(false),
        ));
        self.window.request_redraw();
    }

    fn notify_closed(&self, webview: WebView) {
        log::debug!("HEION notify_closed webview {:?}", webview.id());
        self.pending_closes.borrow_mut().push(webview);
        self.window.request_redraw();
    }

    /// Servo hit a response it cannot display. Accepting hands us the bytes;
    /// the engine keeps doing the transfer, so cookies, auth and redirects
    /// all still apply.
    #[cfg(feature = "engine-downloads")]
    fn notify_unsupported_response(&self, webview: WebView, response: servo::UnsupportedResponse) {
        // Not accepted here. `accept()` used to be called inline, before
        // anything reached the screen — and since the engine offers the
        // embedder every response carrying `Content-Disposition: attachment`,
        // that let any page write a file of any size into the downloads folder
        // with no interaction whatsoever. The offer goes on screen instead, and
        // `Controls` accepts it if the user says so.
        let filename = if response.default_filename.trim().is_empty() {
            crate::downloads::filename_from_url(&response.url.to_string())
        } else {
            crate::downloads::sanitize_public(&response.default_filename)
        };
        self.controls.borrow_mut().push_offer(
            webview.id(),
            response,
            filename,
            self.webview_is_private(&webview),
        );
        self.window.request_redraw();
    }

    fn notify_favicon_changed(&self, webview: WebView) {
        self.favicons_dirty.borrow_mut().insert(webview.id());
        self.window.request_redraw();
    }

    fn notify_cursor_changed(&self, _webview: WebView, cursor: servo::Cursor) {
        let cursor = match cursor {
            servo::Cursor::Named(cursor) => {
                self.custom_cursors.borrow_mut().pending = None;
                named_cursor(cursor)
            },
            servo::Cursor::Image(image) => {
                let mut cursors = self.custom_cursors.borrow_mut();
                if let Some(made) = cursors.made.get(&image.id()).cloned() {
                    cursors.pending = None;
                    Some(made.into())
                } else {
                    let picture = image.image();
                    let (x, y) = image.metadata().hotspot;
                    match custom_cursor_source(
                        cursor_pixels(picture.format, picture.data(), || picture.unmultiply_data()),
                        (picture.width, picture.height),
                        (x, y),
                    ) {
                        Some(source) => {
                            cursors.pending = Some((image.id(), source));
                            // Woken so the event loop makes it promptly.
                            self.window.request_redraw();
                            None
                        },
                        None => named_cursor(servo::NamedCursor::Default),
                    }
                }
            },
        };
        if let Some(cursor) = cursor {
            self.window.set_cursor(cursor);
        }
    }

    fn notify_custom_cursors_removed(&self, _webview: WebView, cursors: &[servo::CursorId]) {
        let mut custom = self.custom_cursors.borrow_mut();
        for id in cursors {
            custom.made.remove(id);
            if custom
                .pending
                .as_ref()
                .is_some_and(|(pending, _)| pending == id)
            {
                custom.pending = None;
            }
        }
    }

    /// Page-overridable shortcuts: run only when the page didn't preventDefault.
    fn notify_input_event_handled(
        &self,
        webview: WebView,
        event_id: InputEventId,
        result: InputEventResult,
    ) {
        let Some(keyboard_event) = self.pending_keyboard_events.borrow_mut().remove(&event_id)
        else {
            return;
        };
        if result.intersects(InputEventResult::DefaultPrevented | InputEventResult::Consumed) {
            return;
        }
        if keyboard_event.event.key == keyboard_types::Key::Named(keyboard_types::NamedKey::Escape)
            && keyboard_event.event.modifiers.is_empty()
            && keyboard_event.event.state == keyboard_types::KeyState::Down
            && self
                .active_webview()
                .is_some_and(|active| active.id() == webview.id())
        {
            self.stop_loading();
            return;
        }
        keyboard_types::ShortcutMatcher::from_event(keyboard_event.event)
            .shortcut(CMD_OR_CONTROL, 'R', || webview.reload())
            .shortcut(CMD_OR_CONTROL, '=', || {
                self.zoom_page(&webview, ZoomStep::In);
            })
            .shortcut(CMD_OR_CONTROL, '-', || {
                self.zoom_page(&webview, ZoomStep::Out);
            })
            .shortcut(CMD_OR_CONTROL, '0', || {
                self.zoom_page(&webview, ZoomStep::Reset);
            });
        // The zoom pill reads the new figure.
        self.window.request_redraw();
    }

    fn show_embedder_control(&self, _webview: WebView, control: servo::EmbedderControl) {
        match control {
            // The file picker is the one control the OS draws better than we
            // can, and it has to be answered synchronously anyway.
            servo::EmbedderControl::FilePicker(picker) => self.run_file_picker(picker),
            // Nothing to draw for an input method: it asks the OS for one, and
            // the composition comes back as winit `Ime` events.
            servo::EmbedderControl::InputMethod(control) => {
                self.consider_login_offer(&_webview, &control);
                self.show_input_method(control);
            },
            #[cfg(servo_tooltip)]
            servo::EmbedderControl::Tooltip(tooltip) => {
                self.controls
                    .borrow_mut()
                    .show_tooltip(_webview.id(), tooltip);
            },
            control => self.controls.borrow_mut().push(control),
        }
        self.window.request_redraw();
    }

    /// Page console output. Heion has no devtools, so the terminal is the only
    /// place it can go, and having it go nowhere at all makes debugging a page
    /// in Heion much harder than it needs to be.
    /// HTTP authentication. This is the one place the engine asks the embedder
    /// for credentials, so it is the one place a saved login can be used.
    fn request_authentication(&self, webview: WebView, request: servo::AuthenticationRequest) {
        // Dropping the request cancels, which is the safe answer to every case
        // below that does not reach the prompt.
        let url = request.url().clone();
        let host = url.host_str().unwrap_or_default().to_owned();

        // HTTP Basic puts the password on the wire in base64, which is not
        // encryption. This used to read the host and discard the scheme, so any
        // page anywhere could embed `<img src="http://saved-site/x">`, take the
        // 401, and have the password sent in the clear to a host the user never
        // chose. A saved login is for the secure version of a site or it is for
        // nothing.
        //
        // Without a saved login to send, the reader can type one. The engine
        // only asks for pages being navigated to, never for a subresource,
        // so the prompt names a site the reader is going to. Over plain HTTP
        // it says the password travels readable.
        let insecure = url.scheme() != "https";
        let saved = if insecure {
            None
        } else {
            self.vault.borrow().for_host(&host)
        };
        let Some(login) = saved else {
            if request.for_proxy() {
                log::info!("no saved login for proxy {host}; not authenticating");
                return;
            }
            self.controls
                .borrow_mut()
                .push_auth_entry(webview.id(), request, host, insecure);
            self.window.request_redraw();
            return;
        };

        // Queued, not answered. Sending a stored credential is not something to
        // do on a page's say-so — the challenge is unsolicited, it can come
        // from a subresource the user never navigated to, and a login saved for
        // a domain covers every host under it. So it goes on screen, naming the
        // host asking and the login being offered, and waits.
        self.controls
            .borrow_mut()
            .push_auth(webview.id(), request, host, login);
        self.window.request_redraw();
    }

    fn notify_accessibility_tree_update(
        &self,
        _webview: WebView,
        tree_update: egui::accesskit::TreeUpdate,
    ) {
        self.pending_accesskit_updates
            .borrow_mut()
            .push(tree_update);
        self.window.request_redraw();
    }

    fn notify_fullscreen_state_changed(&self, webview: WebView, fullscreen: bool) {
        if fullscreen {
            if self
                .active_webview()
                .is_none_or(|active| active.id() != webview.id())
            {
                webview.exit_fullscreen();
                return;
            }
            let window_was_fullscreen = match self.page_fullscreen.get() {
                Some((_, was)) => was,
                None => self.window.fullscreen().is_some(),
            };
            self.page_fullscreen
                .set(Some((webview.id(), window_was_fullscreen)));
            self.sync_visible_pages();
            if !window_was_fullscreen {
                self.window
                    .set_fullscreen(Some(winit::window::Fullscreen::Borderless(None)));
            }
        } else if let Some((id, window_was_fullscreen)) = self.page_fullscreen.get()
            && id == webview.id()
        {
            self.page_fullscreen.set(None);
            self.sync_visible_pages();
            if !window_was_fullscreen {
                self.window.set_fullscreen(None);
            }
        }
        self.window.request_redraw();
    }

    fn notify_crashed(&self, webview: WebView, reason: String, backtrace: Option<String>) {
        // The backtrace is for the log, not for the page. Somebody whose tab
        // just died needs to know what to do, and a Rust backtrace tells them
        // nothing they can act on.
        log::error!(
            "HEION content process crashed: {reason}{}",
            backtrace
                .map(|trace| format!("\n{trace}"))
                .unwrap_or_default()
        );
        self.forget_view(webview.id());
        let mut browser = self.browser.borrow_mut();
        let Some(tab) = browser.tab_for_webview_mut(&webview) else {
            drop(browser);
            self.window.request_redraw();
            return;
        };
        // Rewritten in place rather than replaced: the tab keeps its id, its
        // position and whether it is pinned. A second tab beside it would leave
        // the dead one sitting there looking perfectly well.
        let host = crate::ui::host_of(&tab.url);
        let failed = tab.url.clone();
        tab.url =
            crate::trouble::address(crate::trouble::Trouble::Crashed, &host, &reason, &failed);
        tab.kind = crate::state::TabKind::Trouble(crate::trouble::Trouble::Crashed);
        tab.title = crate::trouble::Trouble::Crashed.title().to_owned();
        // The engine's handle goes with the process it was talking to. Holding
        // it would leave the blit drawing the last frame the dead page painted,
        // straight over the page that explains it is dead.
        tab.webview = None;
        tab.clear_playback();
        tab.loading = false;
        tab.can_go_back = false;
        tab.can_go_forward = false;
        let id = tab.id;
        if browser.split.is_some_and(|pair| pair.contains(&id)) {
            browser.split = None;
        }
        browser.mark_session_dirty();
        drop(browser);
        // The dead process cannot answer an exit-fullscreen request.
        if self
            .page_fullscreen
            .get()
            .is_some_and(|(owner, _)| owner == webview.id())
        {
            self.leave_page_fullscreen();
        } else {
            self.sync_visible_pages();
        }
        self.window.request_redraw();
    }

    /// A page's own sign-in form is being sent with a filled password: offer
    /// to save the login, or to update a saved one, once the site has had the
    /// chance to accept it (see [`crate::controls::Controls::push_form_login`]).
    ///
    /// Not for a private tab, which keeps nothing; not from a page on plain
    /// http elsewhere, nor one sending the password to plain http, since Heion
    /// only ever sends a saved password over https; and not when the vault
    /// already holds this exact login.
    fn notify_form_submitted(&self, webview: WebView, submission: servo::FormSubmission) {
        use heion_core::form_login::{Field, SentForm, credentials, keeps_logins_from};
        if self.webview_is_private(&webview) {
            return;
        }
        let page = &submission.document_url;
        let Some(host) = page.host_str().map(str::to_owned) else {
            return;
        };
        let sent_securely = submission.action_url.as_ref().is_none_or(|action| {
            keeps_logins_from(action.scheme(), action.host_str().unwrap_or_default())
        });
        if !keeps_logins_from(page.scheme(), &host) || !sent_securely {
            return;
        }
        let fields: Vec<Field> = submission
            .fields
            .iter()
            .map(|field| Field {
                kind: field.kind.clone(),
                name: field.name.clone(),
                id: field.id.clone(),
                autocomplete: field.autocomplete.clone(),
                value: field.value.clone(),
            })
            .collect();
        let Some(login) = credentials(&fields) else {
            return;
        };
        let update = {
            let vault = self.vault.borrow();
            if !vault.contains(&host, &login.username) {
                false
            } else if vault.saved_password(&host, &login.username).as_deref()
                == Some(login.password.as_str())
            {
                return;
            } else {
                true
            }
        };
        self.controls.borrow_mut().push_form_login(
            webview.id(),
            host,
            login.username,
            login.password,
            SentForm::new(
                submission.action_url.as_ref().unwrap_or(page).as_str(),
                &fields,
            ),
            update,
        );
        self.window.request_redraw();
    }

    /// The page did not load. The engine shows a bare page of its own in its
    /// place; the tab shows the Heion page for what went wrong instead, over
    /// the webview it keeps, so going back still works and trying again loads
    /// the same tab. Nothing here gets past a certificate the engine refused.
    fn notify_load_failed(&self, webview: WebView, url: Url, failure: servo::LoadFailure) {
        use crate::trouble::Trouble;
        use servo::LoadFailure;
        log::warn!("HEION load failed for {url}: {failure:?}");
        let offline = || crate::trouble::network_is_down();
        let (trouble, detail) = match &failure {
            LoadFailure::Certificate(reason) => {
                let reason = reason.to_ascii_lowercase();
                let kind = if reason.contains("expired") || reason.contains("not yet valid") {
                    "expired"
                } else if reason.contains("unknownissuer")
                    || reason.contains("not trusted")
                    || reason.contains("self signed")
                    || reason.contains("self-signed")
                {
                    "untrusted"
                } else {
                    ""
                };
                (Trouble::Certificate, kind.to_owned())
            },
            LoadFailure::HostNotFound(_) if offline() => (Trouble::Offline, String::new()),
            LoadFailure::HostNotFound(_) => (Trouble::NotFound, String::new()),
            LoadFailure::TimedOut(_) | LoadFailure::ConnectionFailed(_) if offline() => {
                (Trouble::Offline, String::new())
            },
            LoadFailure::TimedOut(_) => (Trouble::Unreachable, "timeout".to_owned()),
            LoadFailure::ConnectionFailed(_) => (Trouble::Unreachable, "refused".to_owned()),
            LoadFailure::Other(reason) => (Trouble::Unreachable, reason.clone()),
        };
        let mut browser = self.browser.borrow_mut();
        let Some(tab) = browser.tab_for_webview_mut(&webview) else {
            return;
        };
        let host = url.host_str().unwrap_or_default().to_owned();
        tab.url = crate::trouble::address(trouble, &host, &detail, url.as_str());
        tab.kind = crate::state::TabKind::Trouble(trouble);
        tab.title = trouble.title().to_owned();
        tab.clear_playback();
        tab.loading = false;
        browser.mark_session_dirty();
        drop(browser);
        self.window.request_redraw();
    }

    #[cfg(servo_capture)]
    fn notify_capture_changed(&self, webview: WebView) {
        let (camera, microphone) = webview.capture_devices();
        let capture = crate::state::Capture::from_devices(camera, microphone);
        if let Some(tab) = self.browser.borrow_mut().tab_for_webview_mut(&webview)
            && tab.capture != capture
        {
            tab.capture = capture;
            self.window.request_redraw();
        }
    }

    fn notify_media_session_event(&self, webview: WebView, event: servo::MediaSessionEvent) {
        if let Some(playback) = playback_change(event)
            && let Some(tab) = self.browser.borrow_mut().tab_for_webview_mut(&webview)
            && tab.kind == TabKind::Web
            && (tab.playing, tab.audible) != playback
        {
            (tab.playing, tab.audible) = playback;
            self.window.request_redraw();
        }
    }

    fn show_console_message(
        &self,
        _webview: WebView,
        level: servo::ConsoleLogLevel,
        message: String,
    ) {
        use servo::ConsoleLogLevel;
        match level {
            ConsoleLogLevel::Error => log::error!(target: "console", "{message}"),
            ConsoleLogLevel::Warn => log::warn!(target: "console", "{message}"),
            ConsoleLogLevel::Debug | ConsoleLogLevel::Trace => {
                log::debug!(target: "console", "{message}");
            },
            _ => log::info!(target: "console", "{message}"),
        }
    }

    fn hide_embedder_control(&self, _webview: WebView, control_id: servo::EmbedderControlId) {
        if self.visible_input_method.get() == Some(control_id) {
            self.visible_input_method.set(None);
            self.window.set_ime_allowed(false);
        }
        self.controls.borrow_mut().hide(control_id);
        self.window.request_redraw();
    }
}

/// Pages' cursor images made into window cursors, and the one waiting to be.
#[derive(Default)]
pub struct CustomCursors {
    pub pending: Option<(servo::CursorId, winit::window::CustomCursorSource)>,
    pub made: HashMap<servo::CursorId, winit::window::CustomCursor>,
}

impl AppState {
    /// Makes the cursor image a page asked for, now the event loop can.
    pub fn make_pending_cursor(&self, event_loop: &winit::event_loop::ActiveEventLoop) {
        let Some((id, source)) = self.custom_cursors.borrow_mut().pending.take() else {
            return;
        };
        let cursor = event_loop.create_custom_cursor(source);
        self.custom_cursors
            .borrow_mut()
            .made
            .insert(id, cursor.clone());
        self.window.set_cursor(cursor);
    }
}

/// A page's cursor pixels, which Servo keeps premultiplied, as RGBA in the
/// form winit's platform passes on. On macOS that copy goes straight into an
/// AppKit bitmap, which is premultiplied too: straight alpha there turns every
/// soft edge pixel solid and the image's outline jagged. Elsewhere winit
/// takes straight alpha.
fn cursor_pixels(
    format: servo::PixelFormat,
    premultiplied: &[u8],
    unmultiplied: impl FnOnce() -> Vec<u8>,
) -> Vec<u8> {
    let mut pixels = if cfg!(target_os = "macos") {
        premultiplied.to_vec()
    } else {
        unmultiplied()
    };
    if format == servo::PixelFormat::BGRA8 {
        for [blue, _, red, _] in pixels.as_chunks_mut::<4>().0 {
            std::mem::swap(blue, red);
        }
    }
    pixels
}

/// A page's cursor image as winit takes it, with its hotspot.
fn custom_cursor_source(
    rgba: Vec<u8>,
    (width, height): (u32, u32),
    (x, y): (u32, u32),
) -> Option<winit::window::CustomCursorSource> {
    let clamp = |value: u32| value.min(u32::from(u16::MAX)) as u16;
    match winit::window::CustomCursor::from_rgba(
        rgba,
        clamp(width),
        clamp(height),
        clamp(x),
        clamp(y),
    ) {
        Ok(source) => Some(source),
        Err(error) => {
            log::warn!("could not use a page's cursor image: {error}");
            None
        },
    }
}

/// The window's cursor for one of CSS's named cursors; `None` for `none`.
fn named_cursor(cursor: servo::NamedCursor) -> Option<winit::window::Cursor> {
    use servo::NamedCursor as Cursor;
    use winit::window::CursorIcon;
    let icon = match cursor {
        Cursor::Default => CursorIcon::Default,
        Cursor::Pointer => CursorIcon::Pointer,
        Cursor::ContextMenu => CursorIcon::ContextMenu,
        Cursor::Help => CursorIcon::Help,
        Cursor::Progress => CursorIcon::Progress,
        Cursor::Wait => CursorIcon::Wait,
        Cursor::Cell => CursorIcon::Cell,
        Cursor::Crosshair => CursorIcon::Crosshair,
        Cursor::Text => CursorIcon::Text,
        Cursor::VerticalText => CursorIcon::VerticalText,
        Cursor::Alias => CursorIcon::Alias,
        Cursor::Copy => CursorIcon::Copy,
        Cursor::Move => CursorIcon::Move,
        Cursor::NoDrop => CursorIcon::NoDrop,
        Cursor::NotAllowed => CursorIcon::NotAllowed,
        Cursor::Grab => CursorIcon::Grab,
        Cursor::Grabbing => CursorIcon::Grabbing,
        Cursor::EResize => CursorIcon::EResize,
        Cursor::NResize => CursorIcon::NResize,
        Cursor::NeResize => CursorIcon::NeResize,
        Cursor::NwResize => CursorIcon::NwResize,
        Cursor::SResize => CursorIcon::SResize,
        Cursor::SeResize => CursorIcon::SeResize,
        Cursor::SwResize => CursorIcon::SwResize,
        Cursor::WResize => CursorIcon::WResize,
        Cursor::EwResize => CursorIcon::EwResize,
        Cursor::NsResize => CursorIcon::NsResize,
        Cursor::NeswResize => CursorIcon::NeswResize,
        Cursor::NwseResize => CursorIcon::NwseResize,
        Cursor::ColResize => CursorIcon::ColResize,
        Cursor::RowResize => CursorIcon::RowResize,
        Cursor::AllScroll => CursorIcon::AllScroll,
        Cursor::ZoomIn => CursorIcon::ZoomIn,
        Cursor::ZoomOut => CursorIcon::ZoomOut,
        Cursor::None => return None,
    };
    Some(icon.into())
}

/// The host a saved login may be filled into in a document at `url`: its
/// own, and only over HTTPS, as for the authentication prompt. For a frame
/// this is the frame's host, not the page's.
pub fn fill_host(url: &url::Url) -> Option<String> {
    (url.scheme() == "https")
        .then(|| url.host_str().map(str::to_owned))
        .flatten()
}

#[cfg(test)]
mod tests {
    use super::playback_change;
    use servo::MediaSessionEvent::{PlaybackStateChange, SetMetadata, SetPositionState};
    use servo::MediaSessionPlaybackState::{None_, Paused, Playing};
    use servo::{MediaMetadata, MediaPositionState};

    #[test]
    fn only_playback_changes_affect_the_speaker() {
        for (state, playback) in [
            (Playing, (true, true)),
            (Paused, (false, false)),
            (None_, (false, false)),
        ] {
            assert_eq!(playback_change(PlaybackStateChange(state)), Some(playback));
        }
        assert_eq!(
            playback_change(SetMetadata(MediaMetadata::new("Track".into()))),
            None
        );
        let position = MediaPositionState::new(60., 1., 12.);
        assert_eq!(playback_change(SetPositionState(position)), None);
    }
}
