//! Servo's DevTools server, for inspecting Heion's pages from Firefox's
//! `about:debugging`.
//!
//! Off unless Settings › Privacy & Passwords turns it on, and read once at
//! launch: Servo starts the server with the engine. It listens on the
//! loopback address only, and every client that connects waits for the
//! reader's yes before it can see a page.

use std::cell::{Cell, RefCell};
use std::rc::Weak;

use servo::{AllowOrDenyRequest, ServoDelegate, ServoError};

use crate::app::AppState;

/// Where the server listens: this computer only. Not Servo's usual 7000,
/// which macOS's AirPlay Receiver holds on most Macs.
pub const ADDRESS: &str = "127.0.0.1:6080";

/// What the chrome needs to know about the server.
#[derive(Default)]
pub struct Devtools {
    /// The port it listens on, once it has started.
    pub port: Cell<Option<u16>>,
    /// It was asked for and could not start: the port is taken, say.
    pub failed: Cell<bool>,
    /// A client waiting to be let in.
    pub request: RefCell<Option<AllowOrDenyRequest>>,
}

impl Devtools {
    /// Let the waiting client in, or turn it away.
    pub fn answer(&self, allow: bool) {
        if let Some(request) = self.request.borrow_mut().take() {
            if allow {
                request.allow();
            } else {
                request.deny();
            }
        }
    }
}

/// Servo's own messages, as opposed to a page's. Holds the app weakly: the
/// app owns Servo, and Servo owns this.
pub struct Delegate(pub Weak<AppState>);

impl ServoDelegate for Delegate {
    fn notify_error(&self, error: ServoError) {
        log::warn!("Servo: {error:?}");
        if let (ServoError::DevtoolsFailedToStart, Some(state)) = (&error, self.0.upgrade()) {
            state.devtools.failed.set(true);
            state.window.request_redraw();
        }
    }

    fn notify_devtools_server_started(&self, port: u16, _token: String) {
        log::info!("DevTools listening on 127.0.0.1:{port}");
        if let Some(state) = self.0.upgrade() {
            state.devtools.port.set(Some(port));
            state.window.request_redraw();
        }
    }

    fn request_devtools_connection(&self, request: AllowOrDenyRequest) {
        let Some(state) = self.0.upgrade() else {
            request.deny();
            return;
        };
        // One prompt at a time; a second client while the first is still
        // being asked about is turned away, and can simply try again.
        let previous = state.devtools.request.borrow_mut().replace(request);
        if let Some(previous) = previous {
            previous.deny();
        }
        state.window.request_redraw();
    }
}
