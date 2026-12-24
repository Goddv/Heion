//! Page-initiated UI.
//!
//! Servo hands the embedder an [`EmbedderControl`] for everything a page asks
//! for that the engine cannot draw itself: `<select>` popups, `alert`,
//! `confirm`, `prompt`, the colour picker, the context menu, file pickers.
//!
//! Every control must be answered or dropped, and dropping one takes its safe
//! default, which is "the user cancelled". That makes ignoring them look like
//! nothing happening: a `<select>` that never opens, a `confirm()` that is
//! always false, a right-click that does nothing.
//!
//! Dialogs carry messages written by the page, so they are drawn in a way that
//! cannot be mistaken for Heion's own UI: labelled with the origin that raised
//! them, and confined to the content card rather than floating over the chrome.

use std::time::{Duration, Instant};

use crate::l10n::text as tr;
use egui::{
    Align2, Color32, CursorIcon, FontId, Id, Rect, Sense, Stroke, StrokeKind, TextEdit, Ui, pos2,
    vec2,
};
use servo::{
    AllowOrDenyRequest, AuthenticationRequest, ContextMenuAction, ContextMenuItem, EmbedderControl,
    EmbedderControlId, RgbColor, SelectElementOptionOrOptgroup, SimpleDialog, WebViewId,
};

use crate::glass::{self, Glass};
use crate::theme::{Palette, Tier};

/// An HTTP authentication challenge that a saved login matches.
///
/// Held rather than answered, because answering it sends the password. The
/// challenge is unsolicited — any subresource can provoke one — and a login
/// saved for a domain covers every host beneath it, so which of those two
/// facts applies is a question only the person sitting there can settle.
struct Auth {
    webview: WebViewId,
    request: AuthenticationRequest,
    /// The host that raised the challenge.
    host: String,
    /// The saved login on offer. Its `site` may be a parent domain of `host` —
    /// which is exactly why the prompt shows both. `None` asks for a username
    /// and password to be typed instead.
    login: Option<crate::passwords::Login>,
    /// What has been typed so far, when there is no saved login.
    username: String,
    password: String,
    /// The challenge came over plain HTTP, where a typed password travels
    /// readable by anyone on the way.
    insecure: bool,
}

/// A username and password typed into the sign-in prompt for an https site,
/// or submitted through a page's own sign-in form. Held until the page they
/// were sent for has loaded without asking again, which is the only sign Heion
/// gets that the site accepted them; then offered for saving.
pub struct TypedLogin {
    webview: WebViewId,
    pub host: String,
    pub username: String,
    pub password: String,
    /// When a page's own form sent it. A page that signs in with `fetch()`
    /// loads nothing afterwards, so a form login is offered after
    /// [`FORM_LOGIN_GRACE`] even without a load. `None` for the HTTP prompt.
    submitted: Option<Instant>,
    /// When the tab finished loading after a form login was sent.
    loaded: Option<Instant>,
    /// The form that sent it, to recognise if the page shows it again. Empty
    /// for the HTTP prompt.
    sent: heion_core::form_login::SentForm,
    /// The page has been asked whether it shows its sign-in form again.
    checking: bool,
    /// The page moved on from its sign-in form: offer it once nothing else
    /// is being offered.
    passed: bool,
    /// The vault already holds this username for the host, with another
    /// password: the offer is to update it.
    pub update: bool,
}

/// How long a login sent by a page's own form waits for a page load before it
/// is offered anyway: long enough for a sign-in that navigates to get there
/// first, short enough to still read as the answer to pressing Sign in.
const FORM_LOGIN_GRACE: Duration = Duration::from_secs(3);

/// How long after its page loads a form login waits before the page is asked
/// whether it shows the sign-in form again: time for a page that draws its
/// form with script, or says "wrong password" with script, to have done so.
const FORM_LOGIN_SETTLE: Duration = Duration::from_millis(600);

/// The longest a form login waits for a tab that is still loading. A page that
/// never finishes loading is checked as it stands.
const FORM_LOGIN_LIMIT: Duration = Duration::from_secs(15);

/// What a form login waiting to be offered needs next.
pub enum FormLoginDue {
    /// Nothing yet: wake after this long.
    Wait(Duration),
    /// Ask this tab whether it shows this sign-in form again, and hand the
    /// answer to [`Controls::form_login_checked`].
    /// The host is the one the login was sent from, which may be a frame's.
    Check(WebViewId, String, heion_core::form_login::SentForm),
}

/// A response Servo cannot render, offered to the user before a byte of it is
/// written anywhere.
///
/// Accepting used to happen inline, in the delegate callback, before anything
/// appeared on screen. Since the engine offers the embedder anything carrying
/// `Content-Disposition: attachment`, that let any page put a file of any size
/// into the downloads folder with no interaction at all.
#[cfg(feature = "engine-downloads")]
struct Offer {
    webview: WebViewId,
    private: bool,
    response: servo::UnsupportedResponse,
    host: String,
    filename: String,
}

/// An offer the user accepted, waiting for the download manager to pick it up.
#[cfg(feature = "engine-downloads")]
pub struct Accepted {
    /// None while a one-off destination still needs to be chosen.
    pub directory: Option<std::path::PathBuf>,
    pub private: bool,
    pub response: servo::UnsupportedResponse,
    pub filename: String,
}

/// A `beforeunload` the page wants confirmed before it is navigated away from.
struct Unload {
    webview: WebViewId,
    request: AllowOrDenyRequest,
}

/// A capability a page asked for: the tab it belongs to, the host of the
/// document that asked, and the host of the tab's page when that is a
/// different one, as it is for a frame.
struct Permission {
    webview: WebViewId,
    request: servo::PermissionRequest,
    host: String,
    top: Option<String>,
}

/// A site offering to open links of a scheme, from a page in `webview`.
struct HandlerOffer {
    webview: WebViewId,
    request: AllowOrDenyRequest,
    scheme: String,
    template: String,
    host: String,
    /// The tab's page, when a frame on it made the offer.
    top: Option<String>,
}

/// A link a page followed that the engine cannot load, waiting for the
/// person to say whether the system's app for it may have it.
struct ExternalOpen {
    webview: WebViewId,
    url: url::Url,
    /// The host of the page that followed it.
    host: String,
    /// The app the system opens it with, where the platform says.
    app: Option<String>,
}

/// An answer to a handler offer, to keep.
pub struct HandlerDecided {
    pub scheme: String,
    pub template: String,
    pub decision: crate::site_permissions::Decision,
}

/// An answer to a permission prompt, to keep for the origin that asked.
pub struct Decided {
    /// The page that asked, so a private Space's answers can be left out.
    pub webview: WebViewId,
    pub origin: String,
    pub kind: crate::site_permissions::Kind,
    pub decision: crate::site_permissions::Decision,
}

/// A focused text or password field on a page with saved logins.
pub struct LoginField {
    pub webview: WebViewId,
    /// The engine's input method control for the field: it is withdrawn when
    /// the field loses focus.
    pub control: EmbedderControlId,
    /// The field, in device pixels from the page's corner.
    pub position: servo::DeviceIntRect,
    /// The document the field is in, the top-level one or a frame's, and
    /// its host and saved logins: unknown until the engine has said which
    /// document that is.
    pub frame: Option<servo::PipelineId>,
    pub host: String,
    pub logins: Vec<crate::passwords::Login>,
}

/// What the page said the focused field is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SignInField {
    Username,
    Password,
}

struct LoginOffer {
    field: LoginField,
    /// The row the arrow keys are on.
    highlighted: Option<usize>,
    /// The frame it opened on: the press that focused the field may still be
    /// in egui's input, and must not count as a click outside.
    settled: bool,
}

/// A saved login to fill into the field it was offered under.
pub struct Fill {
    pub webview: WebViewId,
    /// The document the field was in.
    pub frame: servo::PipelineId,
    pub host: String,
    pub login: crate::passwords::Login,
}

/// A key the offer answers while the page keeps the keyboard.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OfferKey {
    Down,
    Up,
    Enter,
    Escape,
}

pub struct PageCoordinates {
    pub bounds: Rect,
    pub points_per_device_pixel: f32,
    pub points_per_css_pixel: f32,
    #[cfg(servo_tooltip)]
    pub webview: Option<servo::WebViewId>,
    #[cfg(servo_tooltip)]
    pub pointer: Option<egui::Pos2>,
}

impl PageCoordinates {
    fn to_window(&self, anchor: servo::DeviceIntRect, points_per_pixel: f32) -> Rect {
        Rect::from_min_max(
            self.bounds.min + vec2(anchor.min.x as f32, anchor.min.y as f32) * points_per_pixel,
            self.bounds.min + vec2(anchor.max.x as f32, anchor.max.y as f32) * points_per_pixel,
        )
    }
}

/// Controls waiting for the user, oldest first.
#[derive(Default)]
pub struct Controls {
    /// The tab on screen. Every prompt belongs to the tab that raised it and
    /// shows only over that tab; the others wait until it is shown again.
    active: Option<WebViewId>,
    pending: Vec<EmbedderControl>,
    #[cfg(servo_tooltip)]
    tooltip: Option<PageTooltip>,
    /// Authentication challenges, oldest first. Each tab shows its own,
    /// one at a time; a challenge in one tab never displaces another's.
    auth: Vec<Auth>,
    /// A login typed into the sign-in prompt, waiting for its page to load.
    typed: Option<TypedLogin>,
    /// A typed login the site accepted, offered for saving.
    save: Option<TypedLogin>,
    /// Logins the user chose to save, for `main.rs` to store.
    saving: Vec<TypedLogin>,
    /// `beforeunload` confirmations, at most one per tab.
    unload: Vec<Unload>,
    /// Permissions pages asked for, oldest first, one shown at a time.
    permissions: Vec<Permission>,
    /// Answers to remember, for `main.rs` to store.
    decided: Vec<Decided>,
    /// Sites offering to open links, oldest first, one shown at a time.
    handler_offers: Vec<HandlerOffer>,
    /// Answers to those, for `redraw.rs` to store.
    handler_decided: Vec<HandlerDecided>,
    /// Links for another app, at most one per tab.
    external: Vec<ExternalOpen>,
    /// Downloads waiting to be allowed, oldest first.
    #[cfg(feature = "engine-downloads")]
    offer: Vec<Offer>,
    /// Downloads the user allowed, for `main.rs` to start.
    #[cfg(feature = "engine-downloads")]
    accepted: Vec<Accepted>,
    /// The page's focused text field, while it has focus and may be one a
    /// saved login goes into.
    login_field: Option<LoginField>,
    /// That field, waiting for `redraw.rs` to ask the page what it is.
    login_field_due: bool,
    /// Saved logins offered under the field, once the page said it is for
    /// signing in.
    login_offer: Option<LoginOffer>,
    /// Where the offer was drawn on the last frame: the chrome's, not the
    /// page's, for the pointer.
    login_offer_rect: Option<Rect>,
    /// Logins the user picked from the offer, for `redraw.rs` to fill.
    filling: Vec<Fill>,
    /// The control drawn on the previous frame. A popup must survive its own
    /// opening click: the press that asked for a context menu can still be in
    /// egui's input when the menu first appears, and would dismiss it as a
    /// click outside on the very frame it opened.
    drawn: Option<EmbedderControlId>,
}

#[cfg(servo_tooltip)]
struct PageTooltip {
    webview: servo::WebViewId,
    control: servo::TooltipControl,
    shown_at: std::time::Instant,
}

/// What the user did with the control on screen.
enum Resolution {
    /// OK, Submit, or a chosen option.
    Accept,
    /// Cancel, Escape, or a click outside.
    Cancel,
    /// A context menu entry.
    Menu(ContextMenuAction),
}

impl Controls {
    /// Say which tab is on screen, before drawing.
    pub fn set_active(&mut self, webview: Option<WebViewId>) {
        self.active = webview;
    }

    fn shows(&self, webview: WebViewId) -> bool {
        self.active == Some(webview)
    }

    /// The oldest of `items` that belongs to the tab on screen.
    fn first_shown<T>(&self, items: &[T], webview: impl Fn(&T) -> WebViewId) -> Option<usize> {
        first_for(self.active, items, webview)
    }

    /// The tab closed, or its page went: whatever it asked goes too.
    /// Dropping a request answers it the safe way: cancelled or denied.
    ///
    /// `navigated` means a new document has started loading. An
    /// authentication challenge still waiting then belongs to a load that
    /// lost to this one, so it goes too. `beforeunload` and a typed login are
    /// about the page arriving, so `navigated` keeps those.
    pub fn forget(&mut self, webview: WebViewId, navigated: bool) {
        if self
            .login_field
            .as_ref()
            .is_some_and(|field| field.webview == webview)
        {
            self.login_field = None;
        }
        if self
            .login_offer
            .as_ref()
            .is_some_and(|offer| offer.field.webview == webview)
        {
            self.dismiss_login_offer();
        }
        self.pending
            .retain(|control| control.id().webview_id != webview);
        self.permissions
            .retain(|permission| permission.webview != webview);
        self.handler_offers.retain(|offer| offer.webview != webview);
        self.external.retain(|external| external.webview != webview);
        self.auth.retain(|auth| auth.webview != webview);
        if navigated {
            return;
        }
        if self
            .typed
            .as_ref()
            .is_some_and(|typed| typed.webview == webview)
        {
            self.typed = None;
        }
        if self
            .save
            .as_ref()
            .is_some_and(|save| save.webview == webview)
        {
            self.save = None;
        }
        self.unload.retain(|unload| unload.webview != webview);
        #[cfg(feature = "engine-downloads")]
        self.offer.retain(|offer| offer.webview != webview);
    }

    /// A text-like field got focus on a page with logins saved for its host.
    /// Nothing is shown until the page says the field is for signing in.
    pub fn focus_login_field(&mut self, field: LoginField) {
        log::debug!("field {:?} focused", field.control);
        self.login_offer = None;
        self.login_field = Some(field);
        self.login_field_due = true;
    }

    /// The field to ask the page about, once.
    pub fn take_login_field_check(&mut self) -> Option<(WebViewId, EmbedderControlId)> {
        if !std::mem::take(&mut self.login_field_due) {
            return None;
        }
        self.login_field
            .as_ref()
            .map(|field| (field.webview, field.control))
    }

    /// The engine said which document the focused field is in: note it,
    /// with its host and the logins saved for it, before that document is
    /// asked about the field. `false` when the field has gone, or nothing is
    /// saved for the host.
    pub fn locate_login_field(
        &mut self,
        control: EmbedderControlId,
        frame: servo::PipelineId,
        host: String,
        logins: Vec<crate::passwords::Login>,
    ) -> bool {
        let Some(field) = self
            .login_field
            .as_mut()
            .filter(|field| field.control == control)
        else {
            return false;
        };
        if logins.is_empty() {
            self.login_field = None;
            return false;
        }
        field.frame = Some(frame);
        field.host = host;
        field.logins = logins;
        true
    }

    /// The page answered: offer the logins under the field if it is a
    /// sign-in field and still has focus.
    pub fn login_field_checked(&mut self, control: EmbedderControlId, kind: Option<SignInField>) {
        log::debug!("focused field {control:?} is {kind:?}");
        if kind.is_none()
            || self
                .login_field
                .as_ref()
                .is_none_or(|field| field.control != control)
        {
            return;
        }
        if let Some(field) = self.login_field.take() {
            self.login_offer = Some(LoginOffer {
                field,
                highlighted: None,
                settled: false,
            });
        }
    }

    /// Put the offer away: the page scrolled, or the user typed past it.
    pub fn dismiss_login_offer(&mut self) {
        self.login_offer = None;
        self.login_offer_rect = None;
    }

    /// Whether the offer is up over the tab on screen.
    pub fn login_offer_shown(&self) -> bool {
        self.login_offer
            .as_ref()
            .is_some_and(|offer| self.shows(offer.field.webview))
    }

    /// The offer's rectangle on the last frame, which the chrome takes the
    /// pointer over.
    pub fn login_offer_rect(&self) -> Option<Rect> {
        self.login_offer_rect.filter(|_| self.login_offer_shown())
    }

    /// The arrow keys move through the offer, Enter picks the highlighted
    /// login and Escape puts it away. Returns whether the key was the
    /// offer's; every other key, and Enter with nothing highlighted, stays
    /// the page's.
    pub fn login_offer_key(&mut self, key: OfferKey) -> bool {
        if !self.login_offer_shown() {
            return false;
        }
        let Some(offer) = self.login_offer.as_mut() else {
            return false;
        };
        let count = offer.field.logins.len();
        match key {
            OfferKey::Down => {
                offer.highlighted = Some(offer.highlighted.map_or(0, |row| (row + 1) % count));
            },
            OfferKey::Up => {
                offer.highlighted = Some(
                    offer
                        .highlighted
                        .map_or(count - 1, |row| (row + count - 1) % count),
                );
            },
            OfferKey::Enter => {
                let Some(row) = offer.highlighted else {
                    return false;
                };
                self.pick_login(row);
            },
            OfferKey::Escape => self.dismiss_login_offer(),
        }
        true
    }

    fn pick_login(&mut self, row: usize) {
        let Some(offer) = self.login_offer.take() else {
            return;
        };
        self.login_offer_rect = None;
        if let (Some(login), Some(frame)) = (offer.field.logins.get(row), offer.field.frame) {
            self.filling.push(Fill {
                webview: offer.field.webview,
                frame,
                host: offer.field.host.clone(),
                login: login.clone(),
            });
        }
    }

    /// Logins picked from the offer, to fill.
    pub fn take_filling(&mut self) -> Vec<Fill> {
        std::mem::take(&mut self.filling)
    }

    pub fn push(&mut self, control: EmbedderControl) {
        self.pending.push(control);
    }

    /// Offer a saved login for a challenge, once the caller has established
    /// that the connection is worth sending one over.
    pub fn push_auth(
        &mut self,
        webview: WebViewId,
        request: AuthenticationRequest,
        host: String,
        login: crate::passwords::Login,
    ) {
        // Queued behind any other challenge. Each tab answers its own in
        // turn; nothing is sent until the prompt is answered.
        self.auth.push(Auth {
            webview,
            request,
            host,
            login: Some(login),
            username: String::new(),
            password: String::new(),
            insecure: false,
        });
    }

    /// Ask for a username and password for a challenge no saved login
    /// answers. Only for a page being navigated to, which the engine
    /// guarantees: it asks for nothing else.
    pub fn push_auth_entry(
        &mut self,
        webview: WebViewId,
        request: AuthenticationRequest,
        host: String,
        insecure: bool,
    ) {
        // Asking again for the same page means the login just typed was
        // turned down: it is not one to offer for saving.
        if self
            .typed
            .as_ref()
            .is_some_and(|typed| typed.webview == webview)
        {
            self.typed = None;
        }
        self.auth.push(Auth {
            webview,
            request,
            host,
            login: None,
            username: String::new(),
            password: String::new(),
            insecure,
        });
    }

    /// A tab finished loading. A login typed for it, which the site has not
    /// asked for again, worked: offer to save it, unless `saved` says the
    /// vault already holds that username for that host. A form login was
    /// checked against the vault when it was sent.
    pub fn loaded(&mut self, webview: WebViewId, saved: impl FnOnce(&str, &str) -> bool) {
        if !self
            .typed
            .as_ref()
            .is_some_and(|typed| typed.webview == webview)
        {
            return;
        }
        // A form login is offered only once its page is seen to have moved
        // on from the sign-in form; see `offer_due_form_login`.
        if let Some(typed) = self.typed.as_mut()
            && typed.submitted.is_some()
        {
            typed.loaded.get_or_insert_with(Instant::now);
            return;
        }
        let Some(typed) = self.typed.take() else {
            return;
        };
        if self.save.is_none() && !saved(&typed.host, &typed.username) {
            self.save = Some(typed);
        }
    }

    /// A page's own sign-in form sent this login. `update` says the vault
    /// holds the username with another password. Offered once the tab next
    /// loads, or after [`FORM_LOGIN_GRACE`] for a page that loads nothing.
    pub fn push_form_login(
        &mut self,
        webview: WebViewId,
        host: String,
        username: String,
        password: String,
        sent: heion_core::form_login::SentForm,
        update: bool,
    ) {
        self.typed = Some(TypedLogin {
            webview,
            host,
            username,
            password,
            submitted: Some(Instant::now()),
            loaded: None,
            sent,
            checking: false,
            passed: false,
            update,
        });
    }

    /// What the form login waiting to be offered needs now, if there is one.
    ///
    /// It waits for its tab to finish loading and settle, or, for a sign-in
    /// that loads nothing, for [`FORM_LOGIN_GRACE`]. A tab still loading then
    /// is waited for up to [`FORM_LOGIN_LIMIT`]. After that the page is asked
    /// whether it shows its sign-in form again: a site that turned the login
    /// down does, and is not offered to save it. `loading` says whether a tab
    /// is loading.
    pub fn offer_due_form_login(
        &mut self,
        loading: impl FnOnce(WebViewId) -> bool,
    ) -> Option<FormLoginDue> {
        let typed = self.typed.as_mut()?;
        let submitted = typed.submitted?;
        if typed.passed {
            if self.save.is_none() {
                self.save = self.typed.take();
            }
            return None;
        }
        if typed.checking {
            return None;
        }
        let now = Instant::now();
        let ready = typed.loaded.map_or(submitted + FORM_LOGIN_GRACE, |loaded| {
            loaded + FORM_LOGIN_SETTLE
        });
        if now < ready {
            return Some(FormLoginDue::Wait(ready - now));
        }
        let limit = submitted + FORM_LOGIN_LIMIT;
        if typed.loaded.is_none() && now < limit && loading(typed.webview) {
            return Some(FormLoginDue::Wait(limit - now));
        }
        typed.checking = true;
        Some(FormLoginDue::Check(
            typed.webview,
            typed.host.clone(),
            typed.sent.clone(),
        ))
    }

    /// The page a form login was sent from answered whether it shows its
    /// sign-in form again. `None` when it could not say, which offers the
    /// login as before there was a check.
    pub fn form_login_checked(&mut self, webview: WebViewId, asks_again: Option<bool>) {
        let Some(typed) = self
            .typed
            .as_mut()
            .filter(|typed| typed.webview == webview && typed.checking)
        else {
            return;
        };
        if asks_again == Some(true) {
            log::info!(
                "the sign-in form came back for {}: not offering to save",
                typed.host
            );
            self.typed = None;
            return;
        }
        typed.checking = false;
        typed.passed = true;
        if self.save.is_none() {
            self.save = self.typed.take();
        }
    }

    /// Logins the user chose to save since this was last called.
    pub fn take_saving(&mut self) -> Vec<TypedLogin> {
        std::mem::take(&mut self.saving)
    }

    /// Handler answers to remember, since last asked.
    pub fn take_handler_decided(&mut self) -> Vec<HandlerDecided> {
        std::mem::take(&mut self.handler_decided)
    }

    /// Permission answers to remember, since last asked.
    pub fn take_decided(&mut self) -> Vec<Decided> {
        std::mem::take(&mut self.decided)
    }

    /// The engine withdrew a request. Dropping it cancels, which is what
    /// withdrawing means.
    pub fn hide(&mut self, id: EmbedderControlId) {
        self.pending.retain(|control| control.id() != id);
        // The field lost focus: a click elsewhere in the page, Tab, or the
        // page itself moving focus.
        if self
            .login_field
            .as_ref()
            .is_some_and(|field| field.control == id)
        {
            self.login_field = None;
        }
        if self
            .login_offer
            .as_ref()
            .is_some_and(|offer| offer.field.control == id)
        {
            self.dismiss_login_offer();
        }
        #[cfg(servo_tooltip)]
        if self
            .tooltip
            .as_ref()
            .is_some_and(|tooltip| tooltip.control.id == id)
        {
            self.tooltip = None;
        }
    }

    #[cfg(servo_tooltip)]
    pub fn show_tooltip(&mut self, webview: servo::WebViewId, control: servo::TooltipControl) {
        self.tooltip = Some(PageTooltip {
            webview,
            control,
            shown_at: std::time::Instant::now(),
        });
    }

    #[cfg(servo_tooltip)]
    fn draw_tooltip(&self, root: &Ui, palette: &Palette, page: &PageCoordinates) {
        let Some(tooltip) = self
            .tooltip
            .as_ref()
            .filter(|tip| Some(tip.webview) == page.webview)
        else {
            return;
        };
        let Some(pointer) = page.pointer.filter(|point| page.bounds.contains(*point)) else {
            return;
        };
        let delay = std::time::Duration::from_millis(500);
        if let Some(remaining) = delay.checked_sub(tooltip.shown_at.elapsed()) {
            root.ctx().request_repaint_after(remaining);
            return;
        }

        let painter = root
            .ctx()
            .layer_painter(egui::LayerId::new(
                egui::Order::Tooltip,
                Id::unique("page_tooltip"),
            ))
            .with_clip_rect(page.bounds);
        let inset = vec2(7.0, 5.0);
        let max_width = (page.bounds.width() - 2.0 * inset.x).clamp(1.0, 320.0);
        let text = painter.layout(
            tooltip.control.text.clone(),
            FontId::proportional(12.0),
            palette.text,
            max_width,
        );
        let size = text.size() + inset * 2.0;
        let min = (pointer + vec2(12.0, 18.0))
            .min(page.bounds.max - size)
            .max(page.bounds.min);
        painter.rect_filled(
            Rect::from_min_size(min, size),
            palette.corner(Tier::Tooltip),
            palette.surface,
        );
        painter.galley(min + inset, text, palette.text);
    }

    /// The saved logins for the site, in a list under the focused field. It
    /// takes nothing from the page: typing goes on into the field, and only
    /// the arrows, Enter on a highlighted row and Escape are the list's.
    fn draw_login_offer(&mut self, root: &Ui, palette: &Palette, page: &PageCoordinates) {
        let Some(offer) = self.login_offer.as_mut() else {
            return;
        };
        const ROW: f32 = 40.0;
        let ctx = root.ctx().clone();
        let anchor = page.to_window(offer.field.position, page.points_per_device_pixel);
        let logins = &offer.field.logins;
        let width = anchor
            .width()
            .clamp(220.0, 320.0)
            .min(page.bounds.width() - 24.0);
        // The title, and the spacing egui puts between it and the rows.
        const TITLE: f32 = 22.0 + 8.0;
        let height = (logins.len() as f32 * ROW + TITLE + PANEL_PADDING * 2.0)
            .min((page.bounds.height() * 0.5).min(300.0));
        let rect = crate::ui::anchored_popup(anchor, vec2(width, height), page.bounds, false);
        let highlighted = offer.highlighted;
        let mut picked = None;
        panel(&ctx, "heion_login_offer", palette, None, rect, |ui| {
            ui.spacing_mut().item_spacing.y = 8.0;
            let (title, _) =
                ui.allocate_exact_size(vec2(ui.available_width(), 22.0), Sense::hover());
            ui.painter().text(
                pos2(title.min.x + 6.0, title.center().y - 3.0),
                Align2::LEFT_CENTER,
                crate::l10n::message(
                    "password-offer-title",
                    [("host", offer.field.host.as_str().into())],
                ),
                FontId::proportional(11.5),
                palette.text_muted,
            );
            crate::overlay_glass::scroll_body(ui, ui.available_rect_before_wrap(), |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                for (row, login) in logins.iter().enumerate() {
                    let (rect, response) =
                        ui.allocate_exact_size(vec2(ui.available_width(), ROW), Sense::click());
                    let ink = crate::widgets::button_ink(
                        ui,
                        &response,
                        rect,
                        palette,
                        highlighted == Some(row),
                    );
                    response.widget_info(|| {
                        egui::WidgetInfo::selected(
                            egui::Role::ListBoxOption,
                            true,
                            highlighted == Some(row),
                            &login.username,
                        )
                    });
                    let text = rect.shrink2(vec2(8.0, 4.0));
                    crate::overlay_glass::row_label(
                        ui,
                        Rect::from_min_max(text.min, pos2(text.max.x, text.center().y)),
                        &login.username,
                        FontId::proportional(13.0),
                        ink,
                    );
                    ui.painter().text(
                        pos2(text.min.x, text.center().y + 8.0),
                        Align2::LEFT_CENTER,
                        "••••••••",
                        FontId::proportional(11.0),
                        palette.text_muted,
                    );
                    if response.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                        picked = Some(row);
                    }
                }
            });
        });
        let outside = offer.settled && clicked_outside(&ctx, rect);
        offer.settled = true;
        self.login_offer_rect = Some(rect);
        if let Some(row) = picked {
            self.pick_login(row);
        } else if outside {
            self.dismiss_login_offer();
        }
    }

    /// Offer a download. Nothing is accepted and nothing is written until the
    /// user says so.
    #[cfg(feature = "engine-downloads")]
    pub fn push_offer(
        &mut self,
        webview: WebViewId,
        response: servo::UnsupportedResponse,
        filename: String,
        private: bool,
    ) {
        let host = response
            .url
            .host_str()
            .unwrap_or(tr("dialog-this-page"))
            .to_owned();
        self.offer.push(Offer {
            webview,
            private,
            response,
            host,
            filename,
        });
    }

    /// Downloads the user allowed since this was last called.
    #[cfg(feature = "engine-downloads")]
    pub fn take_accepted(&mut self) -> Vec<Accepted> {
        std::mem::take(&mut self.accepted)
    }

    /// Return a download from the native folder picker to the event loop.
    #[cfg(feature = "engine-downloads")]
    pub fn chose_folder(&mut self, mut accepted: Accepted, directory: std::path::PathBuf) {
        accepted.directory = Some(directory);
        self.accepted.push(accepted);
    }

    /// Queue a `beforeunload` confirmation.
    pub fn push_unload(&mut self, webview: WebViewId, request: AllowOrDenyRequest) {
        // A second one from the same tab while its first is up is dropped,
        // and dropping allows — which is right here: the page has already
        // been told once. Another tab's waits its turn.
        if !self.unload.iter().any(|unload| unload.webview == webview) {
            self.unload.push(Unload { webview, request });
        }
    }

    /// Queue a permission request from `host`, in a tab showing `top`.
    pub fn push_permission(
        &mut self,
        webview: WebViewId,
        request: servo::PermissionRequest,
        host: String,
        top: String,
    ) {
        let top = (top != host).then_some(top);
        self.permissions.push(Permission {
            webview,
            request,
            host,
            top,
        });
    }

    /// Queue a site's offer to open `scheme` links at `template`, made by
    /// `host` in a tab showing `top`.
    pub fn push_handler_offer(
        &mut self,
        webview: WebViewId,
        request: AllowOrDenyRequest,
        scheme: String,
        template: String,
        host: String,
        top: String,
    ) {
        // The same offer again while the first is up: the page is told no
        // this time, and the prompt it is waiting on answers the first.
        if self.handler_offers.iter().any(|offer| {
            offer.webview == webview && offer.scheme == scheme && offer.template == template
        }) {
            return request.deny();
        }
        let top = (top != host).then_some(top);
        self.handler_offers.push(HandlerOffer {
            webview,
            request,
            scheme,
            template,
            host,
            top,
        });
    }

    /// Ask before a link goes to another app. A tab asks one at a time: a
    /// page that follows another such link while the question is up has it
    /// dropped, so a page cannot pile them up.
    pub fn push_external(
        &mut self,
        webview: WebViewId,
        url: url::Url,
        host: String,
        app: Option<String>,
    ) {
        if self
            .external
            .iter()
            .any(|external| external.webview == webview)
        {
            return;
        }
        self.external.push(ExternalOpen {
            webview,
            url,
            host,
            app,
        });
    }

    /// The question before a link goes to another app.
    fn draw_external(&mut self, root: &mut Ui, palette: &Palette, content_rect: Rect) {
        let Some(index) = self.first_shown(&self.external, |external| external.webview) else {
            return;
        };
        let pending = &self.external[index];
        let ctx = root.ctx().clone();
        let mut cancel = ctx.input(|input| input.key_pressed(egui::Key::Escape));
        let mut open = false;
        let scheme = pending.url.scheme().to_owned();
        let title = match &pending.app {
            Some(app) => crate::l10n::message(
                "dialog-open-elsewhere-in",
                [("scheme", scheme.into()), ("app", app.clone().into())],
            ),
            None => crate::l10n::message("dialog-open-elsewhere", [("scheme", scheme.into())]),
        };
        let asked = crate::l10n::message(
            "dialog-open-elsewhere-asked",
            [("host", pending.host.clone().into())],
        );
        let link = crate::external_links::shown(&pending.url);
        let rect = Rect::from_center_size(
            content_rect.center(),
            vec2(460.0_f32.min(content_rect.width() - 48.0), 168.0),
        );
        panel(
            &ctx,
            "heion_open_elsewhere",
            palette,
            Some(content_rect),
            rect,
            |ui| {
                let top = ui.max_rect().min;
                ui.painter().text(
                    top,
                    Align2::LEFT_TOP,
                    title,
                    FontId::proportional(14.0),
                    palette.text,
                );
                ui.painter().text(
                    top + vec2(0.0, 26.0),
                    Align2::LEFT_TOP,
                    asked,
                    FontId::proportional(12.5),
                    palette.text_muted,
                );
                // The link itself, clipped to the panel, so what is handed
                // over is what was read.
                let line =
                    Rect::from_min_size(top + vec2(0.0, 46.0), vec2(ui.max_rect().width(), 18.0));
                ui.painter().with_clip_rect(line).text(
                    line.min,
                    Align2::LEFT_TOP,
                    link,
                    FontId::monospace(12.0),
                    palette.text_muted,
                );
                let row = Rect::from_min_max(
                    pos2(ui.max_rect().min.x, ui.max_rect().max.y - 28.0),
                    ui.max_rect().max,
                );
                let mut child = ui.new_child(
                    egui::UiBuilder::new()
                        .max_rect(row)
                        .layout(egui::Layout::right_to_left(egui::Align::Center)),
                );
                open = button(&mut child, tr("common-open"), palette);
                child.add_space(8.0);
                cancel |= button(&mut child, tr("common-cancel"), palette);
            },
        );
        if !(open || cancel) {
            return;
        }
        let pending = self.external.remove(index);
        if open {
            crate::external_links::open(&pending.url);
        }
    }

    /// A site offering to open links of a scheme.
    fn draw_handler_offer(&mut self, root: &mut Ui, palette: &Palette, content_rect: Rect) {
        let Some(index) = self.first_shown(&self.handler_offers, |offer| offer.webview) else {
            return;
        };
        let pending = &self.handler_offers[index];
        let ctx = root.ctx().clone();
        // Escape turns the site down this once; only a button is remembered.
        let escaped = ctx.input(|input| input.key_pressed(egui::Key::Escape));
        let mut deny = false;
        let mut allow = false;
        let host = pending.host.clone();
        let scheme = pending.scheme.clone();
        let frame_on = pending.top.clone();
        let rect = Rect::from_center_size(
            content_rect.center(),
            vec2(
                440.0_f32.min(content_rect.width() - 48.0),
                if frame_on.is_some() { 188.0 } else { 168.0 },
            ),
        );
        panel(
            &ctx,
            "heion_handler_offer",
            palette,
            Some(content_rect),
            rect,
            |ui| {
                let top = ui.max_rect().min;
                ui.painter().text(
                    top,
                    Align2::LEFT_TOP,
                    crate::l10n::message(
                        "dialog-handler-offer",
                        [("host", host.into()), ("scheme", scheme.clone().into())],
                    ),
                    FontId::proportional(14.0),
                    palette.text,
                );
                let mut line = top + vec2(0.0, 26.0);
                if let Some(page) = frame_on {
                    ui.painter().text(
                        line,
                        Align2::LEFT_TOP,
                        crate::l10n::message("dialog-asked-by-a-frame-on", [("host", page.into())]),
                        FontId::proportional(12.5),
                        palette.text_muted,
                    );
                    line.y += 20.0;
                }
                for text in [
                    crate::l10n::message(
                        "dialog-handler-offer-detail",
                        [("scheme", scheme.into())],
                    ),
                    tr("dialog-you-can-change-your-mind-later-in").to_owned(),
                ] {
                    ui.painter().text(
                        line,
                        Align2::LEFT_TOP,
                        text,
                        FontId::proportional(12.5),
                        palette.text_muted,
                    );
                    line.y += 20.0;
                }
                let row = Rect::from_min_max(
                    pos2(ui.max_rect().min.x, ui.max_rect().max.y - 28.0),
                    ui.max_rect().max,
                );
                let mut child = ui.new_child(
                    egui::UiBuilder::new()
                        .max_rect(row)
                        .layout(egui::Layout::right_to_left(egui::Align::Center)),
                );
                allow = button(&mut child, tr("dialog-allow"), palette);
                child.add_space(8.0);
                deny |= button(&mut child, tr("dialog-block"), palette);
            },
        );
        if !(allow || deny || escaped) {
            return;
        }
        let pending = self.handler_offers.remove(index);
        if allow || deny {
            use crate::site_permissions::Decision;
            self.handler_decided.push(HandlerDecided {
                scheme: pending.scheme,
                template: pending.template,
                decision: if allow {
                    Decision::Allow
                } else {
                    Decision::Block
                },
            });
        }
        if allow {
            pending.request.allow();
        } else {
            pending.request.deny();
        }
    }

    /// The `beforeunload` confirmation: leave, or stay.
    fn draw_unload(&mut self, root: &mut Ui, palette: &Palette, content_rect: Rect) {
        let Some(index) = self.first_shown(&self.unload, |unload| unload.webview) else {
            return;
        };
        let ctx = root.ctx().clone();
        let mut stay = ctx.input(|input| input.key_pressed(egui::Key::Escape));
        let mut leave = false;
        let rect = Rect::from_center_size(
            content_rect.center(),
            vec2(420.0_f32.min(content_rect.width() - 48.0), 140.0),
        );
        panel(
            &ctx,
            "heion_unload",
            palette,
            Some(content_rect),
            rect,
            |ui| {
                let top = ui.max_rect().min;
                ui.painter().text(
                    top,
                    Align2::LEFT_TOP,
                    tr("dialog-leave-this-page"),
                    FontId::proportional(14.0),
                    palette.text,
                );
                ui.painter().text(
                    top + vec2(0.0, 26.0),
                    Align2::LEFT_TOP,
                    tr("dialog-anything-you-have-typed-and-not-sent"),
                    FontId::proportional(12.5),
                    palette.text_muted,
                );
                let row = Rect::from_min_max(
                    pos2(ui.max_rect().min.x, ui.max_rect().max.y - 28.0),
                    ui.max_rect().max,
                );
                let mut child = ui.new_child(
                    egui::UiBuilder::new()
                        .max_rect(row)
                        .layout(egui::Layout::right_to_left(egui::Align::Center)),
                );
                // Staying is the primary action: it is the one that cannot lose
                // anything, and the page only asked because there is something to
                // lose.
                stay |= button(&mut child, tr("dialog-stay"), palette);
                child.add_space(8.0);
                leave = button(&mut child, tr("dialog-leave"), palette);
            },
        );
        if !(stay || leave) {
            return;
        }
        let Unload { request, .. } = self.unload.remove(index);
        if leave {
            request.allow();
        } else {
            request.deny();
        }
    }

    /// A capability the page asked for.
    fn draw_permission(&mut self, root: &mut Ui, palette: &Palette, content_rect: Rect) {
        let Some(index) = self
            .permissions
            .iter()
            .position(|permission| self.active == Some(permission.webview))
        else {
            return;
        };
        let pending = &self.permissions[index];
        let ctx = root.ctx().clone();
        // Escape turns the page down this once; only a button is remembered.
        let escaped = ctx.input(|input| input.key_pressed(egui::Key::Escape));
        let mut deny = false;
        let mut allow = false;
        let host = pending.host.clone();
        // A frame asking is named as itself, with the page it sits in under
        // it, so a frame cannot borrow the trust the page has earned.
        let frame_on = pending.top.clone();
        let prompt = permission_prompt(pending.request.feature());
        let rect = Rect::from_center_size(
            content_rect.center(),
            vec2(
                420.0_f32.min(content_rect.width() - 48.0),
                if frame_on.is_some() { 168.0 } else { 148.0 },
            ),
        );
        panel(
            &ctx,
            "heion_permission",
            palette,
            Some(content_rect),
            rect,
            |ui| {
                let top = ui.max_rect().min;
                ui.painter().text(
                    top,
                    Align2::LEFT_TOP,
                    crate::l10n::message(prompt, [("host", host.into())]),
                    FontId::proportional(14.0),
                    palette.text,
                );
                let mut line = top + vec2(0.0, 26.0);
                if let Some(page) = frame_on {
                    ui.painter().text(
                        line,
                        Align2::LEFT_TOP,
                        crate::l10n::message("dialog-asked-by-a-frame-on", [("host", page.into())]),
                        FontId::proportional(12.5),
                        palette.text_muted,
                    );
                    line.y += 20.0;
                }
                ui.painter().text(
                    line,
                    Align2::LEFT_TOP,
                    tr("dialog-you-can-change-your-mind-later-in"),
                    FontId::proportional(12.5),
                    palette.text_muted,
                );
                let row = Rect::from_min_max(
                    pos2(ui.max_rect().min.x, ui.max_rect().max.y - 28.0),
                    ui.max_rect().max,
                );
                let mut child = ui.new_child(
                    egui::UiBuilder::new()
                        .max_rect(row)
                        .layout(egui::Layout::right_to_left(egui::Align::Center)),
                );
                allow = button(&mut child, tr("dialog-allow"), palette);
                child.add_space(8.0);
                deny |= button(&mut child, tr("dialog-block"), palette);
            },
        );
        if !(allow || deny || escaped) {
            return;
        }
        let pending = self.permissions.remove(index);
        if (allow || deny)
            && let Some(kind) = crate::site_permissions::Kind::of(pending.request.feature())
        {
            use crate::site_permissions::Decision;
            self.decided.push(Decided {
                webview: pending.webview,
                origin: pending.request.requesting_origin().to_owned(),
                kind,
                decision: if allow {
                    Decision::Allow
                } else {
                    Decision::Block
                },
            });
        }
        if allow {
            pending.request.allow();
        } else {
            pending.request.deny();
        }
    }

    /// Whether the tab on screen has nothing waiting for an answer.
    pub fn is_empty(&self) -> bool {
        #[cfg(feature = "engine-downloads")]
        if self.offer.iter().any(|offer| self.shows(offer.webview)) {
            return false;
        }
        self.top_pending().is_none()
            && !self.auth.iter().any(|auth| self.shows(auth.webview))
            && !self
                .save
                .as_ref()
                .is_some_and(|save| self.shows(save.webview))
            && !self.unload.iter().any(|unload| self.shows(unload.webview))
            && !self
                .permissions
                .iter()
                .any(|permission| self.shows(permission.webview))
            && !self
                .handler_offers
                .iter()
                .any(|offer| self.shows(offer.webview))
            && !self
                .external
                .iter()
                .any(|external| self.shows(external.webview))
    }

    /// The newest control the tab on screen raised.
    fn top_pending(&self) -> Option<usize> {
        self.pending
            .iter()
            .rposition(|control| self.shows(control.id().webview_id))
    }

    /// The download prompt: who is offering, what it is called, two buttons.
    #[cfg(feature = "engine-downloads")]
    fn draw_offer(
        &mut self,
        root: &mut Ui,
        palette: &Palette,
        content_rect: Rect,
        automatic: bool,
    ) {
        let Some(index) = self.first_shown(&self.offer, |offer| offer.webview) else {
            return;
        };
        let offer = &self.offer[index];
        let ctx = root.ctx().clone();
        let mut deny = ctx.input(|input| input.key_pressed(egui::Key::Escape));
        let mut allow = false;

        let width = 420.0_f32.min(content_rect.width() - 48.0);
        let rect = Rect::from_center_size(content_rect.center(), vec2(width, 148.0));
        let host = offer.host.clone();
        let filename = offer.filename.clone();

        panel(
            &ctx,
            "heion_download_offer",
            palette,
            Some(content_rect),
            rect,
            |ui| {
                let top = ui.max_rect().min;
                ui.painter().text(
                    top,
                    Align2::LEFT_TOP,
                    crate::l10n::message("dialog-site-download", [("host", host.into())]),
                    FontId::proportional(14.0),
                    palette.text,
                );
                ui.painter().text(
                    top + vec2(0.0, 26.0),
                    Align2::LEFT_TOP,
                    crate::ui::ellipsize(&filename, 46),
                    FontId::proportional(12.5),
                    palette.text_muted,
                );
                ui.painter().text(
                    top + vec2(0.0, 50.0),
                    Align2::LEFT_TOP,
                    if automatic {
                        tr("dialog-it-goes-to-your-downloads-folder")
                    } else {
                        tr("dialog-choose-download-folder")
                    },
                    FontId::proportional(11.5),
                    palette.text_muted,
                );

                let row = Rect::from_min_max(
                    pos2(ui.max_rect().min.x, ui.max_rect().max.y - 28.0),
                    ui.max_rect().max,
                );
                let mut child = ui.new_child(
                    egui::UiBuilder::new()
                        .max_rect(row)
                        .layout(egui::Layout::right_to_left(egui::Align::Center)),
                );
                allow = button(&mut child, tr("common-save"), palette);
                child.add_space(8.0);
                deny |= button(&mut child, tr("common-cancel"), palette);
            },
        );

        if !(allow || deny) {
            return;
        }
        let offer = self.offer.remove(index);
        let mut response = offer.response;
        if !allow {
            response.decline();
            return;
        }
        self.accepted.push(Accepted {
            directory: automatic.then(crate::downloads::downloads_dir),
            response,
            private: offer.private,
            filename: offer.filename,
        });
    }

    /// The authentication prompt: who is asking, which login is on offer, and
    /// two buttons. Nothing is sent until one of them is pressed.
    fn draw_auth(
        &mut self,
        root: &mut Ui,
        palette: &Palette,
        content_rect: Rect,
        vault: &crate::passwords::Vault,
    ) {
        let Some(index) = self.first_shown(&self.auth, |auth| auth.webview) else {
            return;
        };
        let auth = &self.auth[index];
        let Some(login) = &auth.login else {
            self.draw_auth_entry(index, root, palette, content_rect);
            return;
        };
        let ctx = root.ctx().clone();
        let mut deny = ctx.input(|input| input.key_pressed(egui::Key::Escape));
        let mut allow = false;

        let width = 420.0_f32.min(content_rect.width() - 48.0);
        let rect = Rect::from_center_size(content_rect.center(), vec2(width, 148.0));
        let asking = auth.host.clone();
        let saved_for = login.site.clone();
        let username = login.username.clone();

        panel(
            &ctx,
            "heion_auth",
            palette,
            Some(content_rect),
            rect,
            |ui| {
                let top = ui.max_rect().min;
                ui.painter().text(
                    top,
                    Align2::LEFT_TOP,
                    crate::l10n::message("dialog-http-auth", [("host", asking.as_str().into())]),
                    FontId::proportional(14.0),
                    palette.text,
                );
                // Both names, always. When they differ it is because a login
                // saved for a domain is being offered to a host underneath it,
                // and that is the case worth looking at twice.
                let detail = if saved_for == asking {
                    crate::l10n::message(
                        "dialog-http-saved-password",
                        [("username", username.into())],
                    )
                } else {
                    crate::l10n::message(
                        "dialog-http-saved-origin",
                        [("username", username.into()), ("host", saved_for.into())],
                    )
                };
                ui.painter().text(
                    top + vec2(0.0, 26.0),
                    Align2::LEFT_TOP,
                    detail,
                    FontId::proportional(12.5),
                    palette.text_muted,
                );
                ui.painter().text(
                    top + vec2(0.0, 50.0),
                    Align2::LEFT_TOP,
                    tr("dialog-the-page-asked-for-this-not-heion"),
                    FontId::proportional(11.5),
                    palette.text_muted,
                );

                let row = Rect::from_min_max(
                    pos2(ui.max_rect().min.x, ui.max_rect().max.y - 28.0),
                    ui.max_rect().max,
                );
                let mut child = ui.new_child(
                    egui::UiBuilder::new()
                        .max_rect(row)
                        .layout(egui::Layout::right_to_left(egui::Align::Center)),
                );
                // No Enter shortcut on the primary button here, unlike the page
                // dialogs: a stray Return meant for the page should not be able
                // to hand a password over.
                allow = button(&mut child, tr("dialog-sign-in"), palette);
                child.add_space(8.0);
                deny |= button(&mut child, tr("dialog-not-now"), palette);
            },
        );

        if !(allow || deny) {
            return;
        }
        // Taken either way. Dropping the request is what cancels it, so a
        // refusal needs no further action.
        let auth = self.auth.remove(index);
        if !allow {
            return;
        }
        let Some(login) = auth.login else {
            return;
        };
        match vault.secret(&login) {
            Some(password) => auth.request.authenticate(login.username, password),
            None => log::warn!(
                "the keychain would not give up the password for {}",
                login.site
            ),
        }
    }

    /// A username and password typed for a site that asked, when no saved
    /// login answers it.
    fn draw_auth_entry(
        &mut self,
        index: usize,
        root: &mut Ui,
        palette: &Palette,
        content_rect: Rect,
    ) {
        let Some(auth) = self.auth.get_mut(index) else {
            return;
        };
        let ctx = root.ctx().clone();
        let mut deny = ctx.input(|input| input.key_pressed(egui::Key::Escape));
        let enter = ctx.input(|input| input.key_pressed(egui::Key::Enter));
        let mut allow = false;

        let width = 420.0_f32.min(content_rect.width() - 48.0);
        let height = if auth.insecure { 210.0 } else { 190.0 };
        let rect = Rect::from_center_size(content_rect.center(), vec2(width, height));
        let asking = auth.host.clone();
        let insecure = auth.insecure;

        panel(
            &ctx,
            "heion_auth_entry",
            palette,
            Some(content_rect),
            rect,
            |ui| {
                let top = ui.max_rect().min;
                ui.painter().text(
                    top,
                    Align2::LEFT_TOP,
                    crate::l10n::message("dialog-http-auth", [("host", asking.as_str().into())]),
                    FontId::proportional(14.0),
                    palette.text,
                );
                let mut y = 24.0;
                if insecure {
                    ui.painter().text(
                        top + vec2(0.0, y),
                        Align2::LEFT_TOP,
                        tr("dialog-http-auth-insecure"),
                        FontId::proportional(12.0),
                        palette.warning,
                    );
                    y += 20.0;
                }
                ui.painter().text(
                    top + vec2(0.0, y),
                    Align2::LEFT_TOP,
                    tr("dialog-the-page-asked-for-this-not-heion"),
                    FontId::proportional(11.5),
                    palette.text_muted,
                );
                y += 24.0;

                let field = |ui: &mut Ui, y: f32, value: &mut String, secret: bool| {
                    let label = if secret {
                        tr("settings-password")
                    } else {
                        tr("settings-username")
                    };
                    let rect =
                        Rect::from_min_size(top + vec2(0.0, y), vec2(ui.max_rect().width(), 28.0));
                    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(rect));
                    let material = crate::overlay_glass::Surface::begin(&child);
                    let response = child.add_sized(
                        rect.size(),
                        material.text_edit(
                            TextEdit::singleline(value)
                                .password(secret)
                                .hint_text(label)
                                .font(FontId::proportional(13.0)),
                        ),
                    );
                    material.finish(&child, rect, crate::overlay_glass::Role::Field);
                    response
                };
                let name = field(ui, y, &mut auth.username, false);
                let secret = field(ui, y + 34.0, &mut auth.password, true);
                // The name field takes the keyboard when the prompt appears.
                if !name.has_focus()
                    && !secret.has_focus()
                    && !name.lost_focus()
                    && !secret.lost_focus()
                {
                    name.request_focus();
                }
                if name.lost_focus() && enter {
                    secret.request_focus();
                }
                // Return from the password field signs in: the reader typed
                // the password into this prompt themselves.
                allow |= secret.lost_focus() && enter && !auth.username.is_empty();

                let row = Rect::from_min_max(
                    pos2(ui.max_rect().min.x, ui.max_rect().max.y - 28.0),
                    ui.max_rect().max,
                );
                let mut child = ui.new_child(
                    egui::UiBuilder::new()
                        .max_rect(row)
                        .layout(egui::Layout::right_to_left(egui::Align::Center)),
                );
                allow |=
                    button(&mut child, tr("dialog-sign-in"), palette) && !auth.username.is_empty();
                child.add_space(8.0);
                deny |= button(&mut child, tr("dialog-not-now"), palette);
            },
        );

        if !(allow || deny) {
            return;
        }
        let auth = self.auth.remove(index);
        if allow {
            // Over https, a login that works is worth keeping. Over plain
            // HTTP it is not: Heion only ever sends a saved one over https.
            if !auth.insecure {
                self.typed = Some(TypedLogin {
                    webview: auth.webview,
                    host: auth.host,
                    username: auth.username.clone(),
                    password: auth.password.clone(),
                    submitted: None,
                    loaded: None,
                    sent: Default::default(),
                    checking: false,
                    passed: false,
                    update: false,
                });
            }
            auth.request.authenticate(auth.username, auth.password);
        }
    }

    /// The offer to save a login the site just accepted.
    fn draw_save_login(&mut self, root: &mut Ui, palette: &Palette, content_rect: Rect) {
        let Some(save) = &self.save else {
            return;
        };
        let confirm = tr(if save.update {
            "common-update"
        } else {
            "common-save"
        });
        let ctx = root.ctx().clone();
        let mut deny = ctx.input(|input| input.key_pressed(egui::Key::Escape));
        let mut allow = false;

        let width = 420.0_f32.min(content_rect.width() - 48.0);
        let rect = Rect::from_center_size(content_rect.center(), vec2(width, 124.0));
        let question = crate::l10n::message(
            if save.update {
                "dialog-update-login"
            } else {
                "dialog-save-login"
            },
            [
                ("username", save.username.as_str().into()),
                ("host", save.host.as_str().into()),
            ],
        );

        panel(
            &ctx,
            "heion_save_login",
            palette,
            Some(content_rect),
            rect,
            |ui| {
                let top = ui.max_rect().min;
                ui.painter().text(
                    top,
                    Align2::LEFT_TOP,
                    crate::ui::ellipsize(&question, 52),
                    FontId::proportional(14.0),
                    palette.text,
                );
                ui.painter().text(
                    top + vec2(0.0, 26.0),
                    Align2::LEFT_TOP,
                    tr("dialog-save-login-where"),
                    FontId::proportional(11.5),
                    palette.text_muted,
                );

                let row = Rect::from_min_max(
                    pos2(ui.max_rect().min.x, ui.max_rect().max.y - 28.0),
                    ui.max_rect().max,
                );
                let mut child = ui.new_child(
                    egui::UiBuilder::new()
                        .max_rect(row)
                        .layout(egui::Layout::right_to_left(egui::Align::Center)),
                );
                allow = button(&mut child, confirm, palette);
                child.add_space(8.0);
                deny |= button(&mut child, tr("dialog-not-now"), palette);
            },
        );

        if !(allow || deny) {
            return;
        }
        if let Some(save) = self.save.take()
            && allow
        {
            self.saving.push(save);
        }
    }

    /// Draw the most recent control. Anything queued behind it waits its turn:
    /// stacked page dialogs are a nuisance, and a page cannot reasonably need
    /// two answers at once.
    ///
    /// `origin` labels dialogs, and `page` maps Servo's anchors to window points.
    pub fn draw(
        &mut self,
        root: &mut Ui,
        palette: &Palette,
        page: PageCoordinates,
        origin: &str,
        vault: &crate::passwords::Vault,
        #[cfg(feature = "engine-downloads")] automatic_download_folder: bool,
    ) {
        let content_rect = page.bounds;
        // An authentication challenge takes the screen on its own: it is the
        // one dialog here whose OK hands something away.
        if self.auth.iter().any(|auth| self.shows(auth.webview)) {
            self.draw_auth(root, palette, content_rect, vault);
            return;
        }
        if self
            .save
            .as_ref()
            .is_some_and(|save| self.shows(save.webview))
        {
            self.draw_save_login(root, palette, content_rect);
            return;
        }
        #[cfg(feature = "engine-downloads")]
        if self.offer.iter().any(|offer| self.shows(offer.webview)) {
            self.draw_offer(root, palette, content_rect, automatic_download_folder);
            return;
        }
        if self
            .permissions
            .iter()
            .any(|permission| self.shows(permission.webview))
        {
            self.draw_permission(root, palette, content_rect);
            return;
        }
        if self
            .handler_offers
            .iter()
            .any(|offer| self.shows(offer.webview))
        {
            self.draw_handler_offer(root, palette, content_rect);
            return;
        }
        if self
            .external
            .iter()
            .any(|external| self.shows(external.webview))
        {
            self.draw_external(root, palette, content_rect);
            return;
        }
        if self.unload.iter().any(|unload| self.shows(unload.webview)) {
            self.draw_unload(root, palette, content_rect);
            return;
        }
        let Some(index) = self.top_pending() else {
            if self.login_offer_shown() {
                self.draw_login_offer(root, palette, &page);
                return;
            }
            self.login_offer_rect = None;
            #[cfg(servo_tooltip)]
            self.draw_tooltip(root, palette, &page);
            return;
        };
        self.login_offer_rect = None;

        let settled = self.drawn == Some(self.pending[index].id());
        self.drawn = Some(self.pending[index].id());

        let ctx = root.ctx().clone();
        // Text measurement needs a painter; `Context::fonts` hands out a view
        // that cannot lay out.
        let measure = root.painter().clone();
        let escape = ctx.input(|input| input.key_pressed(egui::Key::Escape));
        let enter = ctx.input(|input| input.key_pressed(egui::Key::Enter));
        let mut resolution = None;

        match &mut self.pending[index] {
            EmbedderControl::SimpleDialog(dialog) => {
                resolution = draw_dialog(
                    &ctx,
                    &measure,
                    palette,
                    content_rect,
                    origin,
                    dialog,
                    Keys { escape, enter },
                );
            },
            EmbedderControl::SelectElement(select) => {
                // Servo currently sends element bounds as CSS pixels.
                let anchor = page.to_window(select.position(), page.points_per_css_pixel);
                let options = select.options().to_vec();
                let multiple = select.allow_select_multiple();
                let mut chosen = select.selected_options();
                let picked = draw_select(
                    &ctx,
                    palette,
                    content_rect,
                    anchor,
                    Select {
                        options: &options,
                        selected: &chosen,
                        multiple,
                    },
                    settled,
                );
                match picked {
                    Some(Picked::Option(id)) => {
                        if multiple {
                            if let Some(at) = chosen.iter().position(|value| *value == id) {
                                chosen.remove(at);
                            } else {
                                chosen.push(id);
                            }
                            select.select(chosen);
                        } else {
                            select.select(vec![id]);
                            resolution = Some(Resolution::Accept);
                        }
                    },
                    Some(Picked::Done) => resolution = Some(Resolution::Accept),
                    Some(Picked::Cancel) => resolution = Some(Resolution::Cancel),
                    None => {},
                }
                if escape {
                    resolution = Some(Resolution::Cancel);
                }
            },
            EmbedderControl::ColorPicker(picker) => {
                let anchor = page.to_window(picker.position(), page.points_per_css_pixel);
                match draw_color_picker(
                    &ctx,
                    palette,
                    content_rect,
                    anchor,
                    picker.current_color(),
                    settled,
                ) {
                    Some(Some(colour)) => {
                        picker.select(Some(colour));
                        resolution = Some(Resolution::Accept);
                    },
                    Some(None) => resolution = Some(Resolution::Cancel),
                    None => {},
                }
                if escape {
                    resolution = Some(Resolution::Cancel);
                }
            },
            EmbedderControl::ContextMenu(menu) => {
                let anchor = page.to_window(menu.position(), page.points_per_device_pixel);
                match draw_context_menu(
                    &ctx,
                    &measure,
                    palette,
                    content_rect,
                    anchor,
                    menu.items(),
                    settled,
                ) {
                    Some(Some(action)) => resolution = Some(Resolution::Menu(action)),
                    Some(None) => resolution = Some(Resolution::Cancel),
                    None => {},
                }
                if escape {
                    resolution = Some(Resolution::Cancel);
                }
            },
            // Native controls are handled by the embedder before reaching this queue.
            _ => {
                resolution = Some(Resolution::Cancel);
            },
        }

        let Some(resolution) = resolution else {
            return;
        };
        let control = self.pending.remove(index);
        match (control, resolution) {
            (EmbedderControl::SimpleDialog(dialog), Resolution::Accept) => dialog.confirm(),
            (EmbedderControl::SimpleDialog(dialog), _) => dialog.dismiss(),
            (EmbedderControl::SelectElement(select), Resolution::Accept) => select.submit(),
            (EmbedderControl::ColorPicker(picker), Resolution::Accept) => picker.submit(),
            (EmbedderControl::ContextMenu(menu), Resolution::Menu(action)) => menu.select(action),
            (EmbedderControl::ContextMenu(menu), _) => menu.dismiss(),
            // Everything else cancels by being dropped.
            _ => {},
        }
    }
}

const PANEL_PADDING: f32 = 14.0;

/// A floating glass panel with an optional scrim beneath it.
fn panel<R>(
    ctx: &egui::Context,
    id: &str,
    palette: &Palette,
    scrim: Option<Rect>,
    rect: Rect,
    add: impl FnOnce(&mut Ui) -> R,
) -> R {
    let fallback = scrim.map_or_else(|| palette.over(rect), |_| *palette);
    egui::Area::new(Id::unique(id))
        .order(egui::Order::Foreground)
        .fixed_pos(rect.min)
        .constrain(false)
        .show(ctx, |ui| {
            if let Some(scrim) = scrim {
                // Rounded to the content card, not square. The scrim covers the
                // card exactly, and the card has rounded corners — so a square
                // one laid four dark right-angles over them, which reads as the
                // card having grown black corners for as long as the dialog is
                // up. Rare when the only dialogs were a page's own `alert` and
                // `confirm`; not rare at all now that a download asks first.
                ui.painter().rect_filled(
                    scrim,
                    crate::theme::content_corners(palette),
                    dim(palette),
                );
            }
            let role = if scrim.is_some() {
                crate::overlay_glass::Role::Dialog
            } else {
                crate::overlay_glass::Role::Menu
            };
            let surface = crate::overlay_glass::Surface::begin(ui);
            let palette = if surface.is_native() {
                palette
            } else {
                &fallback
            };
            if !surface.is_native() {
                glass::paint(
                    ui.painter(),
                    rect,
                    palette,
                    Glass::of(crate::theme::Surface::Menu)
                        .radius_exact(role.radius())
                        .opaque(palette.bg)
                        .border(palette.border),
                );
            }
            let mut inner =
                ui.new_child(egui::UiBuilder::new().max_rect(rect.shrink(PANEL_PADDING)));
            let value = add(&mut inner);
            surface.finish(ui, rect, role);
            ui.advance_cursor_after_rect(rect);
            value
        })
        .inner
}

fn dim(palette: &Palette) -> Color32 {
    if palette.dark {
        Color32::from_black_alpha(120)
    } else {
        Color32::from_black_alpha(70)
    }
}

/// A button. Returns true when clicked.
fn button(ui: &mut Ui, label: &str, palette: &Palette) -> bool {
    crate::widgets::label_button(ui, palette, label, 28.0, 26.0, false).clicked()
}

/// The two keys a dialog answers to.
///
/// Named rather than passed as two adjacent `bool`s: transposing them swaps
/// Cancel and OK, and nothing would have complained.
#[derive(Clone, Copy)]
struct Keys {
    escape: bool,
    enter: bool,
}

fn draw_dialog(
    ctx: &egui::Context,
    measure: &egui::Painter,
    palette: &Palette,
    content_rect: Rect,
    origin: &str,
    dialog: &mut SimpleDialog,
    keys: Keys,
) -> Option<Resolution> {
    let Keys { escape, enter } = keys;
    let width = 420.0_f32.min(content_rect.width() - 48.0);
    let galley = measure.layout(
        dialog.message().to_owned(),
        FontId::proportional(13.5),
        palette.text,
        width - 28.0,
    );
    let prompt = matches!(dialog, SimpleDialog::Prompt(_));
    let fixed = PANEL_PADDING * 2.0 + 18.0 + if prompt { 42.0 } else { 0.0 } + 40.0;
    let max_height = (content_rect.height() - 24.0).min(480.0);
    let body_height = galley.size().y.min((max_height - fixed).max(0.0));
    let rect = Rect::from_center_size(content_rect.center(), vec2(width, fixed + body_height));

    let mut resolution = None;
    panel(
        ctx,
        "heion_page_dialog",
        palette,
        Some(content_rect),
        rect,
        |ui| {
            // Say who is asking. These messages are written by the page, and
            // must not read as though Heion is asking.
            ui.painter().text(
                ui.max_rect().min,
                Align2::LEFT_TOP,
                crate::l10n::message("dialog-site-says", [("origin", origin.into())]),
                FontId::proportional(11.5),
                palette.text_muted,
            );
            let message = Rect::from_min_size(
                ui.max_rect().min + vec2(0.0, 18.0),
                vec2(ui.max_rect().width(), body_height),
            );
            if galley.size().y > body_height {
                crate::overlay_glass::scroll_body(ui, message, |ui| {
                    ui.label(
                        egui::RichText::new(dialog.message())
                            .size(13.5)
                            .color(palette.text),
                    );
                });
            } else {
                ui.painter()
                    .galley(message.min, galley.clone(), palette.text);
            }

            let mut confirmed = enter;
            if prompt {
                let field = Rect::from_min_size(
                    ui.max_rect().min + vec2(0.0, 22.0 + body_height),
                    vec2(ui.max_rect().width(), 30.0),
                );
                let SimpleDialog::Prompt(prompt) = dialog else {
                    unreachable!("checked above")
                };
                let mut value = prompt.current_value().to_owned();
                let mut child = ui.new_child(egui::UiBuilder::new().max_rect(field));
                let material = crate::overlay_glass::Surface::begin(&child);
                let response = child.add_sized(
                    field.size(),
                    material.text_edit(
                        TextEdit::singleline(&mut value).font(FontId::proportional(13.0)),
                    ),
                );
                material.finish(&child, field, crate::overlay_glass::Role::Field);
                if response.changed() {
                    prompt.set_current_value(&value);
                }
                if !response.has_focus() && !response.lost_focus() {
                    response.request_focus();
                }
                confirmed |= response.lost_focus() && enter;
            }

            // Buttons, bottom right, primary last.
            let row = Rect::from_min_max(
                pos2(ui.max_rect().min.x, ui.max_rect().max.y - 28.0),
                ui.max_rect().max,
            );
            let mut child = ui.new_child(
                egui::UiBuilder::new()
                    .max_rect(row)
                    .layout(egui::Layout::right_to_left(egui::Align::Center)),
            );
            if button(&mut child, tr("common-ok"), palette) || confirmed {
                resolution = Some(Resolution::Accept);
            }
            let cancellable = !matches!(dialog, SimpleDialog::Alert(_));
            if cancellable {
                child.add_space(8.0);
                if button(&mut child, tr("common-cancel"), palette) || escape {
                    resolution = Some(Resolution::Cancel);
                }
            } else if escape {
                resolution = Some(Resolution::Accept);
            }
        },
    );
    resolution
}

enum Picked {
    Option(usize),
    Done,
    Cancel,
}

/// The `<select>` being drawn: what is in it, what is chosen, and whether more
/// than one thing may be.
struct Select<'a> {
    options: &'a [SelectElementOptionOrOptgroup],
    selected: &'a [usize],
    multiple: bool,
}

fn draw_select(
    ctx: &egui::Context,
    palette: &Palette,
    content_rect: Rect,
    anchor: Rect,
    select: Select<'_>,
    settled: bool,
) -> Option<Picked> {
    let Select {
        options,
        selected,
        multiple,
    } = select;
    const ROW: f32 = 26.0;
    let mut rows = 0.0;
    for option in options {
        rows += match option {
            SelectElementOptionOrOptgroup::Option(_) => 1.0,
            SelectElementOptionOrOptgroup::Optgroup { options, .. } => options.len() as f32 + 1.0,
        };
    }
    let width = anchor.width().max(180.0).min(content_rect.width() - 24.0);
    let footer = if multiple { 36.0 } else { 0.0 };
    let max_height = (content_rect.height() * 0.65).min(352.0);
    let height = (rows.max(1.0) * ROW + PANEL_PADDING * 2.0 + footer).min(max_height);
    let rect = crate::ui::anchored_popup(anchor, vec2(width, height), content_rect, false);

    let mut picked = None;
    panel(ctx, "heion_select", palette, None, rect, |ui| {
        let list = ui.max_rect().with_max_y(ui.max_rect().bottom() - footer);
        crate::overlay_glass::scroll_body(ui, list, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            for entry in options {
                match entry {
                    SelectElementOptionOrOptgroup::Option(option) => {
                        if select_row(
                            ui,
                            palette,
                            &option.label,
                            option.is_disabled,
                            selected.contains(&option.id),
                            0.0,
                        ) {
                            picked = Some(Picked::Option(option.id));
                        }
                    },
                    SelectElementOptionOrOptgroup::Optgroup { label, options } => {
                        let (rect, _) =
                            ui.allocate_exact_size(vec2(ui.available_width(), ROW), Sense::hover());
                        ui.painter().text(
                            pos2(rect.min.x + 6.0, rect.center().y),
                            Align2::LEFT_CENTER,
                            label,
                            FontId::proportional(11.5),
                            palette.text_muted,
                        );
                        for option in options {
                            if select_row(
                                ui,
                                palette,
                                &option.label,
                                option.is_disabled,
                                selected.contains(&option.id),
                                12.0,
                            ) {
                                picked = Some(Picked::Option(option.id));
                            }
                        }
                    },
                }
            }
        });
        if multiple {
            let row = Rect::from_min_max(
                pos2(ui.max_rect().min.x, ui.max_rect().max.y - 28.0),
                ui.max_rect().max,
            );
            let mut child = ui.new_child(
                egui::UiBuilder::new()
                    .max_rect(row)
                    .layout(egui::Layout::right_to_left(egui::Align::Center)),
            );
            if button(&mut child, tr("common-done"), palette) {
                picked = Some(Picked::Done);
            }
        }
    });
    if picked.is_none() && settled && clicked_outside(ctx, rect) {
        picked = Some(Picked::Cancel);
    }
    picked
}

fn select_row(
    ui: &mut Ui,
    palette: &Palette,
    label: &str,
    disabled: bool,
    selected: bool,
    indent: f32,
) -> bool {
    let (rect, response) = ui.allocate_exact_size(
        vec2(ui.available_width(), 26.0),
        if disabled {
            Sense::hover()
        } else {
            Sense::click()
        },
    );
    let colour = crate::widgets::button_ink(ui, &response, rect, palette, selected);
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::Role::ListBoxOption, !disabled, selected, label)
    });
    crate::overlay_glass::row_label(
        ui,
        rect.with_min_x(rect.left() + 8.0 + indent)
            .with_max_x(rect.right() - 8.0),
        label,
        FontId::proportional(13.0),
        colour,
    );
    !disabled && response.on_hover_cursor(CursorIcon::PointingHand).clicked()
}

/// `Some(Some(colour))` to accept, `Some(None)` to cancel, `None` while open.
fn draw_color_picker(
    ctx: &egui::Context,
    palette: &Palette,
    content_rect: Rect,
    anchor: Rect,
    current: Option<RgbColor>,
    settled: bool,
) -> Option<Option<RgbColor>> {
    // A fixed palette rather than a colour wheel: enough for the handful of
    // pages that use `<input type=color>`, and it cannot be got subtly wrong.
    const SWATCHES: [(u8, u8, u8); 24] = [
        (0, 0, 0),
        (68, 68, 68),
        (102, 102, 102),
        (153, 153, 153),
        (204, 204, 204),
        (255, 255, 255),
        (152, 0, 0),
        (255, 0, 0),
        (255, 153, 0),
        (255, 255, 0),
        (0, 255, 0),
        (0, 255, 255),
        (74, 134, 232),
        (0, 0, 255),
        (153, 0, 255),
        (255, 0, 255),
        (230, 184, 175),
        (244, 204, 204),
        (252, 229, 205),
        (255, 242, 204),
        (217, 234, 211),
        (208, 224, 227),
        (201, 218, 248),
        (217, 210, 233),
    ];
    const CELL: f32 = 26.0;
    let columns =
        (((content_rect.width() - 16.0 - 2.0 * PANEL_PADDING + 4.0) / CELL) as usize).clamp(1, 6);

    let rows = SWATCHES.len().div_ceil(columns) as f32;
    let rect = crate::ui::anchored_popup(
        anchor,
        vec2(
            columns as f32 * CELL + 2.0 * PANEL_PADDING - 4.0,
            rows * CELL + 2.0 * PANEL_PADDING - 4.0,
        ),
        content_rect,
        false,
    );

    let mut result = None;
    panel(ctx, "heion_color_picker", palette, None, rect, |ui| {
        for (index, (red, green, blue)) in SWATCHES.iter().enumerate() {
            let column = index % columns;
            let row = index / columns;
            let cell = Rect::from_min_size(
                ui.max_rect().min + vec2(column as f32 * CELL, row as f32 * CELL),
                vec2(CELL - 4.0, CELL - 4.0),
            );
            let response = ui.interact(cell, ui.scope_id().with(index), Sense::click());
            ui.painter().rect_filled(
                cell,
                palette.corner(Tier::Control),
                Color32::from_rgb(*red, *green, *blue),
            );
            let chosen = current.is_some_and(|colour| {
                (colour.red, colour.green, colour.blue) == (*red, *green, *blue)
            });
            if chosen || response.hovered() {
                ui.painter().rect_stroke(
                    cell,
                    palette.corner(Tier::Control),
                    Stroke::new(2.0_f32, palette.accent),
                    StrokeKind::Outside,
                );
            }
            if response.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                result = Some(Some(RgbColor {
                    red: *red,
                    green: *green,
                    blue: *blue,
                }));
            }
        }
    });
    if result.is_none() && settled && clicked_outside(ctx, rect) {
        result = Some(None);
    }
    result
}

/// `Some(Some(action))` when chosen, `Some(None)` to dismiss, `None` while open.
fn draw_context_menu(
    ctx: &egui::Context,
    measure: &egui::Painter,
    palette: &Palette,
    content_rect: Rect,
    anchor: Rect,
    items: &[ContextMenuItem],
    settled: bool,
) -> Option<Option<ContextMenuAction>> {
    const ROW: f32 = 28.0;
    const SEPARATOR: f32 = 9.0;

    let mut height = PANEL_PADDING * 2.0;
    let mut width: f32 = 170.0;
    for item in items {
        match item {
            ContextMenuItem::Separator => height += SEPARATOR,
            ContextMenuItem::Item { label, .. } => {
                height += ROW;
                let measured = measure
                    .layout_no_wrap(label.clone(), FontId::proportional(13.0), palette.text)
                    .size()
                    .x;
                width = width.max(measured + 2.0 * PANEL_PADDING + 16.0);
            },
        }
    }
    let rect = crate::ui::clamp_into(
        Rect::from_min_size(anchor.min, vec2(width.min(420.0), height)),
        content_rect,
    );

    let mut result = None;
    panel(ctx, "heion_context_menu", palette, None, rect, |ui| {
        crate::overlay_glass::scroll_body(ui, ui.max_rect(), |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            for item in items {
                match item {
                    ContextMenuItem::Separator => {
                        let (rect, _) = ui.allocate_exact_size(
                            vec2(ui.available_width(), SEPARATOR),
                            Sense::hover(),
                        );
                        ui.painter().hline(
                            rect.x_range(),
                            rect.center().y,
                            Stroke::new(1.0_f32, palette.border),
                        );
                    },
                    ContextMenuItem::Item {
                        label,
                        action,
                        enabled,
                    } => {
                        let (rect, response) = ui.allocate_exact_size(
                            vec2(ui.available_width(), ROW),
                            if *enabled {
                                Sense::click()
                            } else {
                                Sense::hover()
                            },
                        );
                        if *enabled && response.hovered() {
                            ui.painter().rect_filled(
                                rect,
                                palette.corner(Tier::Control),
                                palette.surface_hover,
                            );
                        }
                        let colour = if *enabled {
                            palette.text
                        } else {
                            palette.text_muted.gamma_multiply(0.6)
                        };
                        crate::overlay_glass::row_label(
                            ui,
                            rect.shrink2(vec2(8.0, 0.0)),
                            label,
                            FontId::proportional(13.0),
                            colour,
                        );
                        if *enabled && response.on_hover_cursor(CursorIcon::PointingHand).clicked()
                        {
                            result = Some(Some(*action));
                        }
                    },
                }
            }
        });
    });
    if result.is_none() && settled && clicked_outside(ctx, rect) {
        result = Some(None);
    }
    result
}

fn clicked_outside(ctx: &egui::Context, rect: Rect) -> bool {
    ctx.input(|input| {
        input.pointer.any_pressed()
            && input
                .pointer
                .interact_pos()
                .is_some_and(|pos| !rect.contains(pos))
    })
}

/// What to call a capability on screen. Phrased to finish "example.com
/// wants …", so a person reads a sentence rather than a spec term.
fn permission_prompt(feature: servo::PermissionFeature) -> &'static str {
    use servo::PermissionFeature as F;
    match feature {
        F::Geolocation => "dialog-permission-location",
        F::Notifications => "dialog-permission-notifications",
        F::Push => "dialog-permission-push",
        F::Midi => "dialog-permission-midi",
        F::Camera => "dialog-permission-camera",
        F::Microphone => "dialog-permission-microphone",
        F::Speaker => "dialog-permission-speaker",
        F::DeviceInfo => "dialog-permission-device-info",
        F::BackgroundSync => "dialog-permission-background-sync",
        F::Bluetooth => "dialog-permission-bluetooth",
        F::PersistentStorage => "dialog-permission-persistent-storage",
        F::ScreenWakeLock(_) => "dialog-permission-screen-wake-lock",
        F::Gamepad => "dialog-permission-gamepad",
        // Deliberately exhaustive, with no catch-all: when Servo adds a
        // feature this stops compiling, which is the moment to decide what to
        // call it rather than shipping "a permission".
    }
}

/// The oldest of `items` raised by the tab `active`. Another tab's waits its
/// turn, however old, and is never answered on this tab's behalf.
fn first_for<T, Id: PartialEq>(
    active: Option<Id>,
    items: &[T],
    owner: impl Fn(&T) -> Id,
) -> Option<usize> {
    let active = active?;
    items.iter().position(|item| owner(item) == active)
}

#[cfg(test)]
mod tests {
    use super::first_for;

    #[test]
    fn each_tab_sees_only_its_own_oldest_prompt() {
        // (tab, prompt), oldest first, as the queues hold them.
        let queue = [(1, "a1"), (2, "b1"), (1, "a2"), (2, "b2")];
        let owner = |item: &(u8, &str)| item.0;
        assert_eq!(first_for(Some(1), &queue, owner), Some(0));
        assert_eq!(first_for(Some(2), &queue, owner), Some(1));
        assert_eq!(first_for(Some(3), &queue, owner), None);
        assert_eq!(first_for(None, &queue, owner), None, "no tab, no prompt");
        // Answering tab 1's first leaves tab 2's queue untouched.
        let answered: Vec<_> = queue.iter().copied().skip(1).collect();
        assert_eq!(
            answered[first_for(Some(1), &answered, owner).unwrap()].1,
            "a2"
        );
        assert_eq!(
            answered[first_for(Some(2), &answered, owner).unwrap()].1,
            "b1"
        );
    }
}
