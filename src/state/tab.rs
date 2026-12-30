//! One tab owns its session state, including the last time it was visible.

use super::{FolderId, SettingsNavigation, TabId, TabKind, TabSound, internal_rest};
use servo::WebView;
use std::time::Instant;

/// Live capture is distinct from media playback. A silent call still
/// needs a visible indicator and must keep the document awake.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Capture {
    Camera,
    Microphone,
    Both,
}

impl Capture {
    pub fn from_devices(camera: bool, microphone: bool) -> Option<Self> {
        match (camera, microphone) {
            (false, false) => None,
            (true, false) => Some(Self::Camera),
            (false, true) => Some(Self::Microphone),
            (true, true) => Some(Self::Both),
        }
    }
}

pub struct Tab {
    pub id: TabId,
    pub kind: TabKind,
    /// Pinned tabs stay above the open tabs in their space.
    pub pinned: bool,
    pub pin_anchor: Option<crate::library::Favourite>,
    pub folder: Option<FolderId>,
    /// Session-only. Moving a tab keeps its activity, closing it releases it.
    pub last_seen: Option<Instant>,
    pub title: String,
    pub url: String,
    /// The engine view backing this tab. `None` until the tab is first activated
    /// (lazy creation keeps startup and background workspaces cheap).
    pub webview: Option<WebView>,
    /// Whether this tab's current media session is playing.
    pub playing: bool,
    /// Whether what is playing can be heard, so that the tab wears a speaker.
    pub audible: bool,
    /// Updated by Servo, never restored from a session or inferred from a grant.
    pub capture: Option<Capture>,
    /// The user's choice for this tab, across loads, sleep and restarts.
    pub sound: TabSound,
    pub loading: bool,
    pub can_go_back: bool,
    pub can_go_forward: bool,
    pub settings_navigation: Option<Box<SettingsNavigation>>,
}

impl Tab {
    pub fn new(id: TabId, url: impl Into<String>) -> Self {
        Self::create(id, TabKind::Web, url.into())
    }

    fn create(id: TabId, kind: TabKind, url: String) -> Self {
        Self {
            id,
            kind,
            last_seen: None,
            pinned: false,
            pin_anchor: None,
            folder: None,
            title: kind.internal_title().unwrap_or(&url).to_owned(),
            url,
            webview: None,
            playing: false,
            audible: false,
            capture: None,
            sound: TabSound::default(),
            loading: false,
            can_go_back: false,
            can_go_forward: false,
            settings_navigation: (kind == TabKind::Settings).then(Box::default),
        }
    }

    pub fn new_settings(id: TabId) -> Self {
        Self::create(id, TabKind::Settings, "heion://settings".into())
    }

    pub fn new_history(id: TabId) -> Self {
        Self::create(id, TabKind::History, "heion://history".into())
    }

    pub fn new_downloads(id: TabId) -> Self {
        Self::create(id, TabKind::Downloads, "heion://downloads".into())
    }

    pub fn new_updates(id: TabId) -> Self {
        Self::create(id, TabKind::Updates, "heion://updates".into())
    }

    pub fn new_tab_manager(id: TabId) -> Self {
        Self::create(id, TabKind::Tabs, "heion://tabs".into())
    }

    pub fn new_heion_page(id: TabId) -> Self {
        Self::create(id, TabKind::NewTab, "heion://newtab".into())
    }

    /// A page that will not load. `url` carries what is known about the
    /// failure in its query string, so the address bar and the page agree and
    /// either can be typed back in.
    pub fn new_trouble(id: TabId, trouble: crate::trouble::Trouble, url: String) -> Self {
        let url = match internal_rest(&url) {
            Some(rest) => format!("heion://{rest}"),
            None => url,
        };
        Self::create(id, TabKind::Trouble(trouble), url)
    }

    /// A discarded document's last audio event must not keep its replacement awake.
    pub fn clear_playback(&mut self) {
        self.playing = false;
        self.audible = false;
        self.capture = None;
    }

    /// The saved address is enough to reload a tab, but not to restore a
    /// form or a document created by a POST. Never auto-sleep a pin or an
    /// in-flight load. The individual sleep button is still an explicit choice.
    pub(super) fn bulk_sleep_candidate(&self) -> bool {
        self.kind == TabKind::Web
            && !self.pinned
            && !self.loading
            && !self.playing
            && !self.audible
            && self.capture.is_none()
    }

    /// A web page whose engine view has been let go, to be made again the
    /// next time the tab is chosen. A tab restored at launch and not yet
    /// visited is asleep in the same way.
    pub fn is_asleep(&self) -> bool {
        self.kind == TabKind::Web && self.webview.is_none()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bulk_sleep_skips_pins_loads_and_media() {
        let mut tab = Tab::new(TabId::default(), "https://example.org/");
        assert!(tab.bulk_sleep_candidate());
        for flag in 0..4 {
            tab.pinned = flag == 0;
            tab.loading = flag == 1;
            tab.playing = flag == 2;
            tab.audible = flag == 3;
            assert!(!tab.bulk_sleep_candidate());
        }
        tab.clear_playback();
        assert!(tab.bulk_sleep_candidate());
        for (camera, microphone) in [(true, false), (false, true), (true, true)] {
            tab.capture = Capture::from_devices(camera, microphone);
            assert!(!tab.bulk_sleep_candidate());
        }
        tab.clear_playback();
        assert_eq!(tab.capture, Capture::from_devices(false, false));
        assert!(tab.bulk_sleep_candidate());
        let settings = Tab::new_settings(TabId::default());
        assert!(!settings.bulk_sleep_candidate());
        assert!(settings.settings_navigation.is_some());
    }
}
