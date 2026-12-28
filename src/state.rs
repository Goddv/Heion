//! UI-side state for the browser: workspaces containing tabs, plus the
//! transient state of the chrome (address bar text, which tab is active).
//! Engine state (the `WebView` for each tab) is attached by `main.rs`.

use crate::l10n::text as tr;
use serde::{Deserialize, Serialize};
use servo::WebView;
use std::collections::HashMap;
use std::time::{Duration, Instant};
use url::Url;

/// Whether a URL scheme names one of Heion's own pages.
///
/// Tabs, history and favourites saved before the rename still hold
/// `zervo://` addresses, so the earlier scheme keeps working as an alias.
pub(crate) fn is_internal_scheme(scheme: &str) -> bool {
    matches!(scheme, "heion" | "zervo")
}

/// What follows the scheme of one of Heion's own addresses, under either the
/// current scheme or the old one. Matches the scheme without regard to case,
/// as a URL parser would.
pub(crate) fn internal_rest(url: &str) -> Option<&str> {
    let (scheme, rest) = url.split_once("://")?;
    is_internal_scheme(&scheme.to_ascii_lowercase()).then_some(rest)
}

/// Only an HTTP(S) root page has an optional trailing slash. Other slashes
/// can change the path, a query value or a fragment route.
fn duplicate_tab_key(url: &str) -> &str {
    if let Some(base) = url.strip_suffix('/')
        && let Some((scheme, authority)) = base.split_once("://")
        && (scheme.eq_ignore_ascii_case("https") || scheme.eq_ignore_ascii_case("http"))
        && !authority.is_empty()
        && !authority.contains(['/', '\\', '?', '#'])
    {
        return base;
    }
    url
}

/// One tab, for as long as the browser runs. Its own type, so a tab's id
/// cannot be handed to something that wants a download's, or a count.
#[derive(Clone, Copy, Debug, Default, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct TabId(u64);

impl TabId {
    /// The number behind this id, for keying a system notification on it.
    pub fn get(self) -> u64 {
        self.0
    }

    /// The id a system notification was keyed on. Only ever looked up, so a
    /// stale or made-up number finds no tab rather than a wrong one.
    #[cfg(any(target_os = "macos", test))]
    pub fn from_raw(number: u64) -> Self {
        Self(number)
    }

    /// This id, moving the counter it came from on to the next one.
    fn take_next(&mut self) -> Self {
        let id = *self;
        self.0 += 1;
        id
    }
}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct FolderId(u64);

pub struct TabFolder {
    pub id: FolderId,
    pub name: String,
    pub collapsed: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum TabKind {
    /// A normal web page backed by an engine webview.
    Web,
    /// The internal settings page (heion://settings) — no webview.
    Settings,
    /// The internal new-tab page (heion://newtab) — no webview until the user
    /// navigates, which converts it to a web tab in place.
    NewTab,
    /// The internal history page (heion://history).
    History,
    /// The internal downloads page (heion://downloads).
    Downloads,
    /// The internal release notes and updater status page.
    Updates,
    /// Tab management (heion://tabs): every tab in every Space, with what
    /// each is costing and the means to put it to sleep. Kept out of the
    /// list of open tabs — the sidebar shows it as a fixed row above them.
    Tabs,
    /// One of the four pages a page that will not load lands on
    /// (`heion://unsupported` and its three siblings). See [`crate::trouble`].
    ///
    /// The kind carries which of the four it is, so two different troubles are
    /// two different tabs rather than one that keeps changing its mind —
    /// `find_or_create_internal` compares kinds, and the payload is part of
    /// that comparison.
    Trouble(crate::trouble::Trouble),
}

impl TabKind {
    fn internal_title(self) -> Option<&'static str> {
        match self {
            Self::Settings => Some(tr("common-settings")),
            Self::History => Some(tr("common-history")),
            Self::Downloads => Some(tr("common-downloads")),
            Self::Updates => Some(tr("updates-title")),
            Self::Tabs => Some(tr("tabs-title")),
            Self::NewTab => Some(tr("common-new-tab")),
            Self::Trouble(trouble) => Some(trouble.title()),
            Self::Web => None,
        }
    }
}

/// How Split View shares the page area: the first pane's share of it, and
/// whether the panes sit side by side or one above the other.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SplitLayout {
    pub ratio: f32,
    pub stacked: bool,
}

impl SplitLayout {
    /// Neither pane is made narrower than this share of the page area.
    pub const MIN_RATIO: f32 = 0.2;

    pub fn with_ratio(self, ratio: f32) -> Self {
        Self {
            ratio: if ratio.is_finite() {
                ratio.clamp(Self::MIN_RATIO, 1.0 - Self::MIN_RATIO)
            } else {
                0.5
            },
            ..self
        }
    }
}

impl Default for SplitLayout {
    fn default() -> Self {
        Self {
            ratio: 0.5,
            stacked: false,
        }
    }
}

/// How loud a tab is, on top of the volume its page chooses.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct TabSound {
    /// From 0 to 1, as the slider shows it. Kept while the tab is muted.
    pub level: f32,
    pub muted: bool,
}

impl Default for TabSound {
    fn default() -> Self {
        Self {
            level: 1.0,
            muted: false,
        }
    }
}

impl TabSound {
    /// What the page's sound is multiplied by. A quarter of the amplitude
    /// sounds about half as loud, which is what half a slider promises.
    #[cfg(any(servo_tab_volume, test))]
    pub fn gain(self) -> f64 {
        if self.muted {
            0.0
        } else {
            f64::from(self.level).powi(2)
        }
    }

    fn is_default(&self) -> bool {
        *self == Self::default()
    }
}

pub struct Tab {
    pub id: TabId,
    pub kind: TabKind,
    /// Pinned tabs stay above the open tabs in their space.
    pub pinned: bool,
    pub pin_anchor: Option<crate::library::Favourite>,
    pub folder: Option<FolderId>,
    pub title: String,
    pub url: String,
    /// The engine view backing this tab. `None` until the tab is first activated
    /// (lazy creation keeps startup and background workspaces cheap).
    pub webview: Option<WebView>,
    /// Whether this tab's current media session is playing.
    pub playing: bool,
    /// Whether what is playing can be heard, so that the tab wears a speaker.
    pub audible: bool,
    /// The user's choice for this tab, across loads, sleep and restarts.
    pub sound: TabSound,
    pub loading: bool,
    pub can_go_back: bool,
    pub can_go_forward: bool,
}

impl Tab {
    pub fn new(id: TabId, url: impl Into<String>) -> Self {
        let url = url.into();
        Self {
            id,
            kind: TabKind::Web,
            pinned: false,
            pin_anchor: None,
            folder: None,
            title: url.clone(),
            url,
            webview: None,
            playing: false,
            audible: false,
            sound: TabSound::default(),
            loading: false,
            can_go_back: false,
            can_go_forward: false,
        }
    }

    pub fn new_settings(id: TabId) -> Self {
        Self {
            id,
            kind: TabKind::Settings,
            pinned: false,
            pin_anchor: None,
            folder: None,
            title: TabKind::Settings
                .internal_title()
                .unwrap_or_default()
                .to_owned(),
            url: "heion://settings".to_owned(),
            webview: None,
            playing: false,
            audible: false,
            sound: TabSound::default(),
            loading: false,
            can_go_back: false,
            can_go_forward: false,
        }
    }

    pub fn new_history(id: TabId) -> Self {
        Self {
            id,
            kind: TabKind::History,
            pinned: false,
            pin_anchor: None,
            folder: None,
            title: TabKind::History
                .internal_title()
                .unwrap_or_default()
                .to_owned(),
            url: "heion://history".to_owned(),
            webview: None,
            playing: false,
            audible: false,
            sound: TabSound::default(),
            loading: false,
            can_go_back: false,
            can_go_forward: false,
        }
    }

    pub fn new_downloads(id: TabId) -> Self {
        Self {
            id,
            kind: TabKind::Downloads,
            pinned: false,
            pin_anchor: None,
            folder: None,
            title: TabKind::Downloads
                .internal_title()
                .unwrap_or_default()
                .to_owned(),
            url: "heion://downloads".to_owned(),
            webview: None,
            playing: false,
            audible: false,
            sound: TabSound::default(),
            loading: false,
            can_go_back: false,
            can_go_forward: false,
        }
    }

    /// A page that will not load. `url` carries what is known about the
    /// failure in its query string, so the address bar and the page agree and
    /// either can be typed back in.
    pub fn new_trouble(id: TabId, trouble: crate::trouble::Trouble, url: String) -> Self {
        let url = match internal_rest(&url) {
            Some(rest) => format!("heion://{rest}"),
            None => url,
        };
        Self {
            id,
            kind: TabKind::Trouble(trouble),
            pinned: false,
            pin_anchor: None,
            folder: None,
            title: trouble.title().to_owned(),
            url,
            webview: None,
            playing: false,
            audible: false,
            sound: TabSound::default(),
            loading: false,
            can_go_back: false,
            can_go_forward: false,
        }
    }

    pub fn new_tab_manager(id: TabId) -> Self {
        Self {
            kind: TabKind::Tabs,
            title: tr("tabs-title").to_owned(),
            ..Self::new(id, "heion://tabs")
        }
    }

    /// A web page whose engine view has been let go, to be made again the
    /// next time the tab is chosen. A tab restored at launch and not yet
    /// visited is asleep in the same way.
    pub fn is_asleep(&self) -> bool {
        self.kind == TabKind::Web && self.webview.is_none()
    }

    pub fn new_heion_page(id: TabId) -> Self {
        Self {
            id,
            kind: TabKind::NewTab,
            pinned: false,
            pin_anchor: None,
            folder: None,
            title: TabKind::NewTab
                .internal_title()
                .unwrap_or_default()
                .to_owned(),
            url: "heion://newtab".to_owned(),
            webview: None,
            playing: false,
            audible: false,
            sound: TabSound::default(),
            loading: false,
            can_go_back: false,
            can_go_forward: false,
        }
    }
}

/// Categories in the settings page's left-hand navigation.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SettingsSection {
    General,
    Appearance,
    Sidebar,
    NewTab,
    Privacy,
    History,
    Downloads,
    Updates,
    About,
}

impl SettingsSection {
    pub const ALL: [SettingsSection; 9] = [
        SettingsSection::General,
        SettingsSection::Appearance,
        SettingsSection::Sidebar,
        SettingsSection::NewTab,
        SettingsSection::Privacy,
        SettingsSection::History,
        SettingsSection::Downloads,
        SettingsSection::Updates,
        SettingsSection::About,
    ];

    pub fn label(&self) -> &'static str {
        match self {
            SettingsSection::General => tr("common-general"),
            SettingsSection::Appearance => tr("common-appearance"),
            SettingsSection::Sidebar => tr("settings-nav-sidebar"),
            SettingsSection::NewTab => tr("common-new-tab"),
            SettingsSection::Privacy => tr("settings-nav-privacy"),
            SettingsSection::History => tr("common-history"),
            SettingsSection::Downloads => tr("common-downloads"),
            SettingsSection::Updates => tr("updates-title"),
            SettingsSection::About => tr("common-about"),
        }
    }
}

pub struct Workspace {
    pub name: String,
    /// The colour the reader chose for this Space, or `None` to take the
    /// next colour of the ring by position.
    pub colour: Option<[u8; 3]>,
    pub tabs: Vec<Tab>,
    pub folders: Vec<TabFolder>,
    last_active: Option<TabId>,
    /// A private Space: its pages keep their cookies and storage apart and
    /// in memory, and it leaves no history, session, icons or closed tabs.
    pub private: bool,
}

/// Moving a tab keeps its live WebView, including the storage context Servo
/// chose when it was created. Offer only Spaces with the same privacy mode.
pub(crate) fn tab_move_targets(
    spaces: &[Workspace],
    from: usize,
) -> impl Iterator<Item = (usize, &Workspace)> {
    let source = spaces.get(from);
    spaces.iter().enumerate().filter(move |(index, target)| {
        *index != from && source.is_some_and(|space| space.private == target.private)
    })
}

pub struct BrowserState {
    pub workspaces: Vec<Workspace>,
    pub active_workspace: usize,
    pub active_tab: Option<TabId>,
    pub address_bar: String,
    /// The favourite being renamed, and the name so far.
    pub favourite_edit: Option<(String, String)>,
    /// The workspace or folder being named, and the draft name.
    pub workspace_edit: Option<(usize, String)>,
    /// Set while `workspace_edit` is naming a Space that was only just made,
    /// so the editor also asks for its colour.
    pub workspace_is_new: bool,
    pub folder_edit: Option<(FolderId, String)>,
    /// Search box on the history page.
    pub history_query: String,
    pub browsing_data_cleared: bool,
    /// Two web tabs shown side by side, left then right, whenever either is
    /// the active tab. One split at a time.
    pub split: Option<[TabId; 2]>,
    /// How Split View shares the page area between its two panes.
    pub split_layout: SplitLayout,
    /// The sites keeping data, as last read for the privacy settings, or
    /// `None` to read them again.
    pub site_data: Option<Vec<crate::browsing_data::SiteEntry>>,
    /// The half-typed login on the passwords page: site, username, password.
    pub password_draft: (String, String, String),
    /// What the passwords page last did, shown under the form.
    pub password_notice: String,
    /// What the last bookmark import or export did.
    pub bookmark_notice: String,
    pub command_bar: Option<crate::ui::CommandBar>,
    /// Which settings category the settings page is showing.
    pub settings_section: SettingsSection,
    pub settings_query: String,
    /// Search box on the tab management page.
    pub tabs_query: String,
    /// The Space the tab management page is narrowed to, or `None` for all.
    pub tabs_space: Option<usize>,
    /// When each tab was last in front, this run. A tab not in the map has
    /// not been visited since launch.
    pub last_seen: HashMap<TabId, Instant>,

    session_dirty: bool,
    /// Only set when the previous session was read or safely backed up,
    /// or when this is the first launch. Otherwise leave it alone this run.
    session_path: Option<std::path::PathBuf>,
    next_tab_id: TabId,
    next_folder_id: u64,
    /// Tabs closed this session, most recent last, for reopening.
    closed_tabs: Vec<ClosedTab>,
}

/// How many closed tabs are remembered for reopening.
const CLOSED_TABS_KEPT: usize = 25;

/// A tab the reader closed, with enough of where it was to put it back.
struct ClosedTab {
    url: String,
    title: String,
    /// The Space it was in, by name, since Spaces can be removed or reordered
    /// after the tab closed. The position is the fallback.
    workspace: String,
    workspace_index: usize,
    folder: Option<FolderId>,
    index: usize,
}

impl BrowserState {
    pub fn refresh_internal_titles(&mut self) {
        for tab in self
            .workspaces
            .iter_mut()
            .flat_map(|workspace| &mut workspace.tabs)
        {
            if let Some(title) = tab.kind.internal_title() {
                tab.title = title.to_owned();
            }
        }
    }

    pub fn new(initial_url: &str) -> Self {
        let mut state = Self {
            workspaces: vec![Workspace {
                name: tr("common-home").to_owned(),
                colour: None,
                tabs: Vec::new(),
                folders: Vec::new(),
                last_active: None,
                private: false,
            }],
            active_workspace: 0,
            active_tab: None,
            address_bar: initial_url.to_owned(),
            favourite_edit: None,
            workspace_edit: None,
            workspace_is_new: false,
            folder_edit: None,
            history_query: String::new(),
            browsing_data_cleared: false,
            split: None,
            split_layout: SplitLayout::default(),
            site_data: None,
            password_draft: (String::new(), String::new(), String::new()),
            password_notice: String::new(),
            bookmark_notice: String::new(),
            command_bar: None,
            settings_section: SettingsSection::General,
            settings_query: String::new(),
            tabs_query: String::new(),
            tabs_space: None,
            last_seen: HashMap::new(),
            session_dirty: true,
            session_path: None,
            next_tab_id: TabId::default(),
            next_folder_id: 0,
            closed_tabs: Vec::new(),
        };
        let id = state.add_tab(0, initial_url);
        state.select_tab(id);
        state
    }

    pub fn restore(homepage: &str, first_name: &str, explicit_url: bool) -> Self {
        Self::restore_from(spaces_path(), homepage, first_name, explicit_url)
    }

    fn restore_from(
        path: Option<std::path::PathBuf>,
        homepage: &str,
        first_name: &str,
        explicit_url: bool,
    ) -> Self {
        let mut session_path = None;
        let mut saved = SavedSpaces::default();
        if let Some(path) = path {
            match crate::store::load_with_recovery(&path) {
                Ok(session) => {
                    saved = session;
                    session_path = Some(path);
                },
                Err(error) => log::warn!(
                    "Cannot recover {} ({error}). Session saving is disabled for this run.",
                    path.display()
                ),
            }
        }
        let mut state = Self::from_saved(saved, homepage, first_name, explicit_url);
        state.session_path = session_path;
        state
    }

    fn from_saved(
        saved: SavedSpaces,
        homepage: &str,
        first_name: &str,
        explicit_url: bool,
    ) -> Self {
        let mut state = Self::new(homepage);
        if saved.spaces.is_empty() {
            if !first_name.trim().is_empty() {
                state.workspaces[0].name = first_name.trim().to_owned();
            }
            return state;
        }

        state.workspaces.clear();
        state.active_tab = None;
        for space in saved.spaces {
            let index = state.add_workspace(space.name);
            state.workspaces[index].colour = space.colour;
            let mut folders = Vec::with_capacity(space.folders.len());
            for folder in &space.folders {
                let id = state.add_folder(index, folder.name.clone());
                state.folder_mut(id).unwrap().collapsed = folder.collapsed;
                folders.push(id);
            }
            if let Some(tabs) = space.tabs {
                let mut selected = None;
                for (position, saved) in tabs.into_iter().enumerate() {
                    let folder = saved.folder.and_then(|index| folders.get(index).copied());
                    if let Some(id) = state.restore_tab(index, folder, saved)
                        && Some(position) == space.selected
                    {
                        selected = Some(id);
                    }
                }
                state.workspaces[index].last_active = selected;
            } else {
                // Old profiles saved pinned and foldered tabs only.
                for pin in space.pins {
                    state.restore_tab(index, None, SavedTab::legacy(pin, true));
                }
                for (id, folder) in folders.into_iter().zip(space.folders) {
                    for tab in folder.tabs {
                        state.restore_tab(index, Some(id), SavedTab::legacy(tab.site, tab.pinned));
                    }
                }
            }
        }
        state.active_workspace = saved.active.min(state.workspaces.len() - 1);
        let index = state.active_workspace;
        let tab = match (explicit_url, state.tab_for_workspace(index)) {
            (false, Some(tab)) => tab,
            _ => state.add_tab(index, homepage),
        };
        state.select_tab(tab);
        if let Some(tab) = state.tab(tab) {
            state.address_bar = tab.url.clone();
        }
        state
    }

    fn restore_tab(
        &mut self,
        workspace: usize,
        folder: Option<FolderId>,
        saved: SavedTab,
    ) -> Option<TabId> {
        let url = Url::parse(&saved.url).ok()?;
        let id = self.next_tab_id;
        let mut tab = match url.scheme() {
            scheme if is_internal_scheme(scheme) => match url.host_str()? {
                "newtab" => Tab::new_heion_page(id),
                "settings" => Tab::new_settings(id),
                "history" => Tab::new_history(id),
                "downloads" => Tab::new_downloads(id),
                "tabs" => Tab::new_tab_manager(id),
                "updates" => Tab {
                    kind: TabKind::Updates,
                    title: tr("updates-title").into(),
                    ..Tab::new(id, "heion://updates")
                },
                _ => Tab::new_trouble(
                    id,
                    crate::trouble::Trouble::from_url(&saved.url)?,
                    saved.url,
                ),
            },
            // An internal action or a JavaScript URL must not run at launch.
            "javascript" | "blob" => return None,
            _ => {
                let mut tab = Tab::new(id, saved.url);
                if !saved.title.is_empty() {
                    tab.title = saved.title;
                }
                tab
            },
        };
        tab.folder = folder;
        tab.pinned = saved.pinned;
        tab.pin_anchor = saved.pin_anchor;
        tab.sound = TabSound {
            level: saved.sound.level.clamp(0.0, 1.0),
            ..saved.sound
        };
        // Only once the tab exists, so a saved tab that cannot be restored
        // does not use up an id.
        self.next_tab_id.0 += 1;
        self.workspaces[workspace].tabs.push(tab);
        Some(id)
    }

    fn saved_spaces(&self) -> SavedSpaces {
        // Private Spaces are never written; the Space in front is counted
        // among the rest, or the last of them when it is private.
        let kept = |index: usize| !self.workspaces[index].private;
        let active = (0..self.workspaces.len())
            .filter(|index| kept(*index))
            .take_while(|index| *index <= self.active_workspace)
            .count()
            .saturating_sub(1);
        SavedSpaces {
            active,
            spaces: self
                .workspaces
                .iter()
                .filter(|space| !space.private)
                .map(|space| SavedSpace {
                    name: space.name.clone(),
                    colour: space.colour,
                    pins: space
                        .tabs
                        .iter()
                        .filter(|tab| tab.folder.is_none())
                        .filter_map(|tab| tab.pin_anchor.clone())
                        .collect(),
                    folders: space
                        .folders
                        .iter()
                        .map(|folder| SavedFolder {
                            name: folder.name.clone(),
                            collapsed: folder.collapsed,
                            tabs: space
                                .tabs
                                .iter()
                                .filter(|tab| {
                                    tab.folder == Some(folder.id) && tab.kind == TabKind::Web
                                })
                                .map(|tab| SavedFolderTab {
                                    site: tab.pin_anchor.clone().unwrap_or_else(|| {
                                        crate::library::Favourite {
                                            url: tab.url.clone(),
                                            title: tab.title.clone(),
                                        }
                                    }),
                                    pinned: tab.pinned,
                                })
                                .collect(),
                        })
                        .collect(),
                    selected: space
                        .last_active
                        .and_then(|id| space.tabs.iter().position(|tab| tab.id == id)),
                    tabs: Some(
                        space
                            .tabs
                            .iter()
                            .map(|tab| SavedTab {
                                url: tab.url.clone(),
                                title: tab.title.clone(),
                                pinned: tab.pinned,
                                pin_anchor: tab.pin_anchor.clone(),
                                folder: tab.folder.and_then(|id| {
                                    space.folders.iter().position(|folder| folder.id == id)
                                }),
                                sound: tab.sound,
                            })
                            .collect(),
                    ),
                })
                .collect(),
        }
    }

    pub fn mark_session_dirty(&mut self) {
        self.session_dirty = true;
    }

    /// False asks the event loop to retry a failed write. A session we could
    /// not recover is read-only for this run, even at shutdown.
    pub fn save_session(&mut self) -> bool {
        let Some(path) = &self.session_path else {
            return true;
        };
        if self.session_dirty && crate::store::save(Some(path.clone()), &self.saved_spaces()) {
            self.session_dirty = false;
        }
        !self.session_dirty
    }

    pub fn tab_for_workspace(&self, index: usize) -> Option<TabId> {
        let workspace = self.workspaces.get(index)?;
        workspace
            .last_active
            .filter(|id| workspace.tabs.iter().any(|tab| tab.id == *id))
            .or_else(|| workspace.tabs.last().map(|tab| tab.id))
    }

    pub fn select_tab(&mut self, id: TabId) -> bool {
        let Some(index) = self
            .workspaces
            .iter()
            .position(|space| space.tabs.iter().any(|tab| tab.id == id))
        else {
            return false;
        };
        // A draft belongs to the tab where typing began. Refocusing that
        // same tab after a redraw should keep it.
        if self.active_tab != Some(id) || index != self.active_workspace {
            self.command_bar = None;
        }
        if index != self.active_workspace {
            if self.workspaces[index].private != self.workspaces[self.active_workspace].private {
                self.tabs_query.clear();
                self.tabs_space = None;
            }
            self.folder_edit = None;
            if self
                .workspace_edit
                .as_ref()
                .is_some_and(|(editing, _)| *editing != index)
            {
                self.workspace_edit = None;
            }
        }
        self.session_dirty |=
            self.active_tab != Some(id) || self.workspaces[index].last_active != Some(id);
        // The tab being left was in front until now; so is the one chosen.
        let now = Instant::now();
        if let Some(leaving) = self.active_tab {
            self.last_seen.insert(leaving, now);
        }
        self.last_seen.insert(id, now);
        self.active_workspace = index;
        self.active_tab = Some(id);
        self.workspaces[index].last_active = Some(id);
        true
    }

    /// Keep a regular Space to return to when the final private Space
    /// closes. Private Spaces always need their own session cleanup.
    pub fn can_remove_workspace(&self, index: usize) -> bool {
        self.workspaces.get(index).is_some_and(|space| {
            !space.private
                && space.folders.is_empty()
                && (space.tabs.is_empty()
                    || matches!(space.tabs.as_slice(), [tab] if tab.kind == TabKind::NewTab))
        }) && self
            .workspaces
            .iter()
            .enumerate()
            .any(|(other, space)| other != index && !space.private)
    }

    pub fn remove_workspace(&mut self, index: usize) -> bool {
        if !self.can_remove_workspace(index) {
            return false;
        }
        self.session_dirty = true;
        self.workspaces.remove(index);
        self.tabs_space = None;
        if self.active_workspace == index {
            self.tabs_query.clear();
            self.command_bar = None;
            self.active_tab = None;
        } else if self.active_workspace > index {
            self.active_workspace -= 1;
        }
        self.active_workspace = self.active_workspace.min(self.workspaces.len() - 1);
        self.workspace_edit = None;
        true
    }

    pub fn add_tab(&mut self, workspace: usize, url: impl Into<String>) -> TabId {
        let url = url.into();
        if matches!(url.as_str(), "heion://newtab" | "zervo://newtab") {
            return self.add_heion_page(workspace);
        }
        let id = self.next_tab_id.take_next();
        self.session_dirty = true;
        self.workspaces[workspace].tabs.push(Tab::new(id, url));
        id
    }

    /// Add an internal heion://newtab page tab to a workspace.
    pub fn add_heion_page(&mut self, workspace: usize) -> TabId {
        let id = self.next_tab_id.take_next();
        self.session_dirty = true;
        self.workspaces[workspace]
            .tabs
            .push(Tab::new_heion_page(id));
        id
    }

    /// Find an existing internal tab of `kind`, or create one in the active
    /// workspace. Returns its id.
    /// The active Space's tab for one of Heion's own pages, made there if the
    /// Space has none. Each Space keeps its own: opening Settings never
    /// carries you off to the Space where it was last open.
    fn find_or_create_internal(&mut self, kind: TabKind) -> TabId {
        if let Some(tab) = self
            .workspaces
            .get(self.active_workspace)
            .and_then(|workspace| workspace.tabs.iter().find(|tab| tab.kind == kind))
        {
            return tab.id;
        }
        let id = self.next_tab_id.take_next();
        let workspace = self.active_workspace;
        self.session_dirty = true;
        let tab = match kind {
            TabKind::Downloads => Tab::new_downloads(id),
            TabKind::History => Tab::new_history(id),
            TabKind::Tabs => Tab::new_tab_manager(id),
            TabKind::Updates => Tab {
                kind,
                title: tr("updates-title").into(),
                ..Tab::new(id, "heion://updates")
            },
            TabKind::Trouble(trouble) => Tab::new_trouble(id, trouble, trouble.url()),
            _ => Tab::new_settings(id),
        };
        self.workspaces[workspace].tabs.push(tab);
        id
    }

    pub fn find_or_create_settings_tab(&mut self) -> TabId {
        self.find_or_create_internal(TabKind::Settings)
    }

    pub fn find_or_create_history_tab(&mut self) -> TabId {
        self.find_or_create_internal(TabKind::History)
    }

    pub fn find_or_create_downloads_tab(&mut self) -> TabId {
        self.find_or_create_internal(TabKind::Downloads)
    }

    pub fn find_or_create_tab_manager(&mut self) -> TabId {
        self.find_or_create_internal(TabKind::Tabs)
    }

    /// Returning to a split wakes only its selected tab. Keep both panes
    /// alive until the split ends, including while tab management is open.
    pub fn protected_from_sleep(&self, id: TabId) -> bool {
        self.active_tab == Some(id) || self.split.is_some_and(|pair| pair.contains(&id))
    }

    /// Change this tab alone. A sleeping tab will apply its choice when it
    /// wakes. For a live one, return the view to update outside the borrow.
    pub fn set_tab_sound(&mut self, id: TabId, sound: TabSound) -> Option<WebView> {
        let tab = self.tab_mut(id).filter(|tab| tab.kind == TabKind::Web)?;
        tab.sound = sound;
        let live = tab.webview.clone();
        self.session_dirty = true;
        live
    }

    /// Let go of a background web tab's engine view, so the page stops
    /// running and its memory is returned. The tab keeps its place, title and
    /// address and loads again when it is next chosen. Visible tabs and tabs
    /// playing media stay awake.
    pub fn suspend_tab(&mut self, id: TabId) -> Option<WebView> {
        if self.protected_from_sleep(id) {
            return None;
        }
        let tab = self
            .tab_mut(id)
            .filter(|tab| tab.kind == TabKind::Web && !tab.playing)?;
        tab.loading = false;
        tab.webview.take()
    }

    /// The awake web tabs outside the active tab and split that have not been
    /// in front for at least `idle`. A tab not seen since launch counts as
    /// idle for as long as Heion has been running, which `since_launch`
    /// gives.
    pub fn idle_tabs(&self, idle: Duration, since_launch: Duration) -> Vec<TabId> {
        let now = Instant::now();
        self.workspaces
            .iter()
            .flat_map(|space| &space.tabs)
            .filter(|tab| {
                tab.kind == TabKind::Web
                    && tab.webview.is_some()
                    && !tab.playing
                    && !self.protected_from_sleep(tab.id)
            })
            .filter(|tab| {
                self.last_seen
                    .get(&tab.id)
                    .map_or(since_launch, |seen| now.saturating_duration_since(*seen))
                    >= idle
            })
            .map(|tab| tab.id)
            .collect()
    }

    /// Manual bulk actions apply only to tabs visible in this tab manager.
    /// Automatic sleep still applies to every Space.
    pub fn suspendable_tabs(&self) -> Vec<TabId> {
        let private = self.workspaces[self.active_workspace].private;
        self.workspaces
            .iter()
            .filter(|space| space.private == private)
            .flat_map(|space| &space.tabs)
            .filter(|tab| {
                tab.kind == TabKind::Web
                    && tab.webview.is_some()
                    && !tab.playing
                    && !self.protected_from_sleep(tab.id)
            })
            .map(|tab| tab.id)
            .collect()
    }

    /// Later copies of a web page already open in the same Space, leaving
    /// the first of each, and never a pinned tab or one in a folder.
    pub fn duplicate_tabs(&self) -> Vec<TabId> {
        self.duplicate_tabs_matching(|_| true)
    }

    /// Only count a copy when the tab we would keep is also in the results.
    pub fn duplicate_tabs_matching(&self, include: impl Fn(TabId) -> bool) -> Vec<TabId> {
        let mut duplicates = Vec::new();
        let private = self.workspaces[self.active_workspace].private;
        for space in self
            .workspaces
            .iter()
            .filter(|space| space.private == private)
        {
            let mut seen = std::collections::HashSet::new();
            for tab in &space.tabs {
                if tab.kind != TabKind::Web || !include(tab.id) {
                    continue;
                }
                let first = seen.insert(duplicate_tab_key(&tab.url));
                if !first && !tab.pinned && tab.folder.is_none() {
                    duplicates.push(tab.id);
                }
            }
        }
        duplicates
    }

    pub fn find_or_create_updates_tab(&mut self) -> TabId {
        self.find_or_create_internal(TabKind::Updates)
    }

    /// The tab for one of the four trouble pages, at `url` — which carries
    /// what is known about this particular failure and so has to be written
    /// even when the tab already existed.
    pub fn find_or_create_trouble_tab(
        &mut self,
        trouble: crate::trouble::Trouble,
        url: String,
    ) -> TabId {
        let id = self.find_or_create_internal(TabKind::Trouble(trouble));
        if let Some(tab) = self.tab_mut(id) {
            tab.url = url;
            self.session_dirty = true;
        }
        id
    }

    pub fn add_workspace(&mut self, name: impl Into<String>) -> usize {
        self.session_dirty = true;
        self.workspaces.push(Workspace {
            name: name.into(),
            colour: None,
            tabs: Vec::new(),
            folders: Vec::new(),
            last_active: None,
            private: false,
        });
        self.workspaces.len() - 1
    }

    /// A private Space, after the others.
    pub fn add_private_workspace(&mut self, name: impl Into<String>) -> usize {
        let index = self.add_workspace(name);
        self.workspaces[index].private = true;
        index
    }

    /// Close a private Space and every tab in it, whatever they hold.
    /// Returns its tabs' pages, for the engine to close, or `None` when it
    /// is not private or is the only Space.
    pub fn remove_private_workspace(&mut self, index: usize) -> Option<Vec<WebView>> {
        if self.workspaces.len() < 2 || !self.workspaces.get(index)?.private {
            return None;
        }
        let space = self.workspaces.remove(index);
        self.tabs_space = None;
        if index == self.active_workspace {
            self.tabs_query.clear();
        }
        if self.split.is_some_and(|pair| {
            pair.iter()
                .any(|id| space.tabs.iter().any(|tab| tab.id == *id))
        }) {
            self.split = None;
        }
        for tab in &space.tabs {
            self.last_seen.remove(&tab.id);
        }
        if self.active_workspace == index {
            self.command_bar = None;
            self.active_tab = None;
        } else if self.active_workspace > index {
            self.active_workspace -= 1;
        }
        self.active_workspace = self.active_workspace.min(self.workspaces.len() - 1);
        self.workspace_edit = None;
        Some(
            space
                .tabs
                .into_iter()
                .filter_map(|tab| tab.webview)
                .collect(),
        )
    }

    /// Whether `id` is a tab of a private Space.
    pub fn tab_is_private(&self, id: TabId) -> bool {
        self.workspaces
            .iter()
            .any(|space| space.private && space.tabs.iter().any(|tab| tab.id == id))
    }

    /// Whether any private Space is still open.
    pub fn has_private_space(&self) -> bool {
        self.workspaces.iter().any(|space| space.private)
    }

    /// The colour a Space is shown in: the one chosen for it, or else the
    /// ring's colour for its position, starting from `first`.
    pub fn space_colour(&self, index: usize, first: usize) -> egui::Color32 {
        self.workspaces
            .get(index)
            .and_then(|space| space.colour)
            .map(|[r, g, b]| egui::Color32::from_rgb(r, g, b))
            .unwrap_or_else(|| crate::theme::workspace_color_from(index, first))
    }

    /// Choose a Space's colour, or pass `None` to go back to the automatic one.
    pub fn set_space_colour(&mut self, index: usize, colour: Option<[u8; 3]>) -> bool {
        let Some(space) = self.workspaces.get_mut(index) else {
            return false;
        };
        if space.colour == colour {
            return false;
        }
        space.colour = colour;
        self.session_dirty = true;
        true
    }

    pub fn adjacent_workspace(&self, forward: bool) -> Option<usize> {
        let count = self.workspaces.len();
        if count < 2 {
            return None;
        }
        let offset = if forward { 1 } else { count - 1 };
        Some((self.active_workspace + offset) % count)
    }

    pub fn add_folder(&mut self, workspace: usize, name: String) -> FolderId {
        let id = FolderId(self.next_folder_id);
        self.next_folder_id += 1;
        self.session_dirty = true;
        self.workspaces[workspace].folders.push(TabFolder {
            id,
            name,
            collapsed: false,
        });
        id
    }

    /// The Space's folder called `name`, made if it has none.
    pub fn folder_named(&mut self, workspace: usize, name: &str) -> FolderId {
        match self.workspaces[workspace]
            .folders
            .iter()
            .find(|folder| folder.name == name)
        {
            Some(folder) => folder.id,
            None => self.add_folder(workspace, name.to_owned()),
        }
    }

    /// Add a bookmark to a Space as a tab that loads when first opened: in
    /// `folder`, or pinned when there is none.
    pub fn add_bookmark(
        &mut self,
        workspace: usize,
        folder: Option<FolderId>,
        url: &str,
        title: &str,
    ) -> TabId {
        let id = self.next_tab_id.take_next();
        self.session_dirty = true;
        let title = if title.is_empty() { url } else { title };
        let mut tab = Tab::new(id, url);
        tab.title = title.to_owned();
        tab.folder = folder;
        tab.pinned = folder.is_none();
        tab.pin_anchor = tab.pinned.then(|| crate::library::Favourite {
            url: url.to_owned(),
            title: title.to_owned(),
        });
        self.workspaces[workspace].tabs.push(tab);
        id
    }

    pub fn folder_mut(&mut self, id: FolderId) -> Option<&mut TabFolder> {
        self.workspaces
            .iter_mut()
            .flat_map(|workspace| &mut workspace.folders)
            .find(|folder| folder.id == id)
    }

    pub fn remove_folder(&mut self, id: FolderId) -> bool {
        for workspace in &mut self.workspaces {
            if let Some(index) = workspace.folders.iter().position(|folder| folder.id == id) {
                self.session_dirty = true;
                workspace.folders.remove(index);
                for tab in &mut workspace.tabs {
                    if tab.folder == Some(id) {
                        tab.folder = None;
                    }
                }
                if self
                    .folder_edit
                    .as_ref()
                    .is_some_and(|(editing, _)| *editing == id)
                {
                    self.folder_edit = None;
                }
                return true;
            }
        }
        false
    }

    pub fn tab(&self, id: TabId) -> Option<&Tab> {
        self.workspaces
            .iter()
            .flat_map(|workspace| workspace.tabs.iter())
            .find(|tab| tab.id == id)
    }

    pub fn tab_mut(&mut self, id: TabId) -> Option<&mut Tab> {
        self.workspaces
            .iter_mut()
            .flat_map(|workspace| workspace.tabs.iter_mut())
            .find(|tab| tab.id == id)
    }

    pub fn active_tab(&self) -> Option<&Tab> {
        self.tab(self.active_tab?)
    }

    /// The tab beside the active one in Split View, and whether the active
    /// one is the left pane. `None` when the active tab is not in a split,
    /// or either side is no longer a web page.
    pub fn split_beside(&self) -> Option<(TabId, bool)> {
        let [left, right] = self.split?;
        let active = self.active_tab?;
        let other = if active == left {
            right
        } else if active == right {
            left
        } else {
            return None;
        };
        let web = |id| self.tab(id).is_some_and(|tab| tab.kind == TabKind::Web);
        (web(left) && web(right)).then_some((other, active == left))
    }

    /// Show `other` beside the active tab, on the right. False when either
    /// is not a web page, or they are the same tab.
    pub fn start_split(&mut self, other: TabId) -> bool {
        let Some(active) = self.active_tab else {
            return false;
        };
        let web = |id| self.tab(id).is_some_and(|tab| tab.kind == TabKind::Web);
        if active == other
            || !web(active)
            || !web(other)
            || self.tab_is_private(active) != self.tab_is_private(other)
        {
            return false;
        }
        self.split = Some([active, other]);
        self.split_layout.ratio = 0.5;
        true
    }

    /// Trade the two panes' places. The active tab stays in front.
    pub fn swap_split(&mut self) {
        if let Some([first, second]) = self.split {
            self.split = Some([second, first]);
            self.split_layout.ratio = 1.0 - self.split_layout.ratio;
        }
    }

    /// The other web tab the active one would split with: the one most
    /// recently in front in this Space.
    pub fn split_candidate(&self) -> Option<TabId> {
        let active = self.active_tab?;
        let space = self.workspaces.get(self.active_workspace)?;
        space
            .tabs
            .iter()
            .filter(|tab| tab.id != active && tab.kind == TabKind::Web)
            .max_by_key(|tab| self.last_seen.get(&tab.id).copied())
            .map(|tab| tab.id)
    }

    /// The active Space's tabs in the order the sidebar lists them: pins,
    /// then each open folder's tabs, then the loose ones. Tabs in a collapsed
    /// folder are left out, and so is tab management, which is not a tab.
    /// This is the order ⌃Tab steps through and ⌘1 to ⌘9 count in.
    pub fn tab_order(&self) -> Vec<TabId> {
        let Some(space) = self.workspaces.get(self.active_workspace) else {
            return Vec::new();
        };
        let listed = |tab: &&Tab| tab.kind != TabKind::Tabs;
        let mut order: Vec<TabId> = space
            .tabs
            .iter()
            .filter(listed)
            .filter(|tab| tab.pinned)
            .map(|tab| tab.id)
            .collect();
        for folder in space.folders.iter().filter(|folder| !folder.collapsed) {
            order.extend(
                space
                    .tabs
                    .iter()
                    .filter(listed)
                    .filter(|tab| !tab.pinned && tab.folder == Some(folder.id))
                    .map(|tab| tab.id),
            );
        }
        order.extend(
            space
                .tabs
                .iter()
                .filter(listed)
                .filter(|tab| !tab.pinned && tab.folder.is_none())
                .map(|tab| tab.id),
        );
        order
    }

    /// The tab after (or before) the active one in [`Self::tab_order`],
    /// wrapping round at either end.
    pub fn adjacent_tab(&self, forward: bool) -> Option<TabId> {
        let order = self.tab_order();
        if order.is_empty() {
            return None;
        }
        let at = self
            .active_tab
            .and_then(|active| order.iter().position(|&id| id == active));
        let next = match at {
            Some(at) if forward => (at + 1) % order.len(),
            Some(at) => (at + order.len() - 1) % order.len(),
            None if forward => 0,
            None => order.len() - 1,
        };
        Some(order[next])
    }

    /// The `n`th tab of [`Self::tab_order`], counting from one. Nine is the
    /// last tab however many there are, as in every other browser.
    pub fn nth_tab(&self, n: usize) -> Option<TabId> {
        let order = self.tab_order();
        if n >= 9 {
            return order.last().copied();
        }
        order.get(n.checked_sub(1)?).copied()
    }

    /// The tab owning the given webview, by the engine's webview id.
    pub fn tab_for_webview(&self, webview: &WebView) -> Option<&Tab> {
        let id = webview.id();
        self.workspaces
            .iter()
            .flat_map(|workspace| workspace.tabs.iter())
            .find(|tab| tab.webview.as_ref().is_some_and(|wv| wv.id() == id))
    }

    /// Find the tab owning the given webview, by the engine's webview id.
    pub fn tab_for_webview_mut(&mut self, webview: &WebView) -> Option<&mut Tab> {
        let id = webview.id();
        self.workspaces
            .iter_mut()
            .flat_map(|workspace| workspace.tabs.iter_mut())
            .find(|tab| tab.webview.as_ref().is_some_and(|wv| wv.id() == id))
    }

    /// Move a tab to `index` in `workspace`, keeping the tab itself — and with
    /// it the live page — intact. False if either the tab or the workspace has
    /// gone, or the move would cross the private browsing boundary.
    ///
    /// Deliberately not `remove_tab` followed by `add_tab`: `remove_tab` hands
    /// back only the `WebView` and drops everything else about the tab, and
    /// `add_tab` builds a fresh one. Round-tripping through them would close
    /// the page and reopen it, losing scroll position, form state and history.
    pub fn move_tab(
        &mut self,
        id: TabId,
        workspace: usize,
        index: usize,
        folder: Option<FolderId>,
    ) -> bool {
        let Some(target) = self.workspaces.get(workspace) else {
            return false;
        };
        if folder.is_some_and(|id| target.folders.iter().all(|folder| folder.id != id)) {
            return false;
        }
        let Some((from, at)) = self.tab_location(id) else {
            return false;
        };
        if self.workspaces[from].private != target.private {
            return false;
        }

        self.session_dirty = true;
        let mut tab = self.workspaces[from].tabs.remove(at);
        if from != workspace && self.workspaces[from].last_active == Some(id) {
            self.workspaces[from].last_active = None;
        }
        tab.folder = folder;
        // Within one workspace the drop index was calculated before removal.
        let index = index - usize::from(from == workspace && at < index);
        let tabs = &mut self.workspaces[workspace].tabs;
        tabs.insert(index.min(tabs.len()), tab);
        true
    }

    fn tab_location(&self, id: TabId) -> Option<(usize, usize)> {
        self.workspaces
            .iter()
            .enumerate()
            .find_map(|(space, workspace)| {
                workspace
                    .tabs
                    .iter()
                    .position(|tab| tab.id == id)
                    .map(|index| (space, index))
            })
    }

    /// Dropping on an unfiled tab groups both in their existing workspace.
    /// Dropping on a folder member inserts immediately after that tab.
    pub fn group_tabs(&mut self, onto: TabId, dragged: TabId) -> Option<(FolderId, bool)> {
        let (workspace, index) = self.tab_location(onto)?;
        if onto == dragged || self.tab_location(dragged)?.0 != workspace {
            return None;
        }
        let folder = self.workspaces[workspace].tabs[index].folder;
        let created = folder.is_none();
        let folder = folder
            .unwrap_or_else(|| self.add_folder(workspace, tr("sidebar-new-folder").to_owned()));
        self.workspaces[workspace].tabs[index].folder = Some(folder);
        self.move_tab(dragged, workspace, index + 1, Some(folder));
        Some((folder, created))
    }

    /// Remove a tab, returning its webview (if any) so the caller can drop it
    /// after releasing any engine-side references.
    pub fn remove_tab(&mut self, id: TabId) -> Option<WebView> {
        if self.split.is_some_and(|pair| pair.contains(&id)) {
            self.split = None;
        }
        for (workspace_index, workspace) in self.workspaces.iter_mut().enumerate() {
            if let Some(index) = workspace.tabs.iter().position(|tab| tab.id == id) {
                self.session_dirty = true;
                let tab = workspace.tabs.remove(index);
                let reopenable = matches!(tab.kind, TabKind::Web | TabKind::Trouble(_))
                    && Url::parse(&tab.url)
                        .is_ok_and(|url| matches!(url.scheme(), "http" | "https" | "file"));
                if reopenable && !workspace.private {
                    if self.closed_tabs.len() == CLOSED_TABS_KEPT {
                        self.closed_tabs.remove(0);
                    }
                    self.closed_tabs.push(ClosedTab {
                        url: tab.url.clone(),
                        title: tab.title.clone(),
                        workspace: workspace.name.clone(),
                        workspace_index,
                        folder: tab.folder,
                        index,
                    });
                }
                if workspace.last_active == Some(id) {
                    workspace.last_active = None;
                }
                if self.active_tab == Some(id) {
                    self.command_bar = None;
                    self.active_tab = workspace
                        .tabs
                        .get(index.min(workspace.tabs.len().saturating_sub(1)))
                        .map(|tab| tab.id);
                }
                return tab.webview;
            }
        }
        None
    }

    /// Put the most recently closed tab back where it was: in its Space and
    /// folder when they still exist, at its old position. Returns the new
    /// tab and the address to load, or `None` when nothing was closed.
    pub fn reopen_closed_tab(&mut self) -> Option<(TabId, String)> {
        let closed = self.closed_tabs.last()?;
        // Only regular tabs are remembered. Prefer their old Space by name,
        // then by position, then the active Space, all within that session.
        let (workspace, _) = self
            .workspaces
            .iter()
            .enumerate()
            .filter(|(_, space)| !space.private)
            .min_by_key(|(index, space)| {
                (
                    space.name != closed.workspace,
                    *index != closed.workspace_index,
                    *index != self.active_workspace,
                )
            })?;
        let closed = self.closed_tabs.pop()?;
        let id = self.next_tab_id.take_next();
        self.session_dirty = true;
        let space = &mut self.workspaces[workspace];
        let mut tab = Tab::new(id, closed.url.clone());
        tab.title = closed.title;
        tab.folder = closed.folder.filter(|folder| {
            space
                .folders
                .iter_mut()
                .find(|known| known.id == *folder)
                // Open the folder, or the tab would come back out of sight.
                .map(|known| known.collapsed = false)
                .is_some()
        });
        // Never among the pinned tabs, which stay at the top.
        let first_open = space.tabs.iter().take_while(|tab| tab.pinned).count();
        let index = closed.index.clamp(first_open, space.tabs.len());
        space.tabs.insert(index, tab);
        Some((id, closed.url))
    }
}

#[derive(Default, Deserialize, Serialize)]
struct SavedSpaces {
    #[serde(default)]
    active: usize,
    spaces: Vec<SavedSpace>,
}

#[derive(Deserialize, Serialize)]
struct SavedSpace {
    name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    colour: Option<[u8; 3]>,
    #[serde(default)]
    pins: Vec<crate::library::Favourite>,
    #[serde(default)]
    selected: Option<usize>,
    #[serde(default)]
    tabs: Option<Vec<SavedTab>>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    folders: Vec<SavedFolder>,
}

#[derive(Deserialize, Serialize)]
struct SavedFolder {
    name: String,
    #[serde(default)]
    collapsed: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    tabs: Vec<SavedFolderTab>,
}

#[derive(Deserialize, Serialize)]
struct SavedFolderTab {
    site: crate::library::Favourite,
    #[serde(default)]
    pinned: bool,
}

#[derive(Deserialize, Serialize)]
struct SavedTab {
    url: String,
    #[serde(default)]
    title: String,
    #[serde(default)]
    pinned: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pin_anchor: Option<crate::library::Favourite>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    folder: Option<usize>,
    #[serde(default, skip_serializing_if = "TabSound::is_default")]
    sound: TabSound,
}

impl SavedTab {
    fn legacy(site: crate::library::Favourite, pinned: bool) -> Self {
        Self {
            url: site.url.clone(),
            title: site.title.clone(),
            pinned,
            pin_anchor: pinned.then_some(site),
            folder: None,
            sound: TabSound::default(),
        }
    }
}

fn spaces_path() -> Option<std::path::PathBuf> {
    Some(crate::settings::data_dir()?.join("spaces.json"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_space_keeps_its_own_settings_tab() {
        let mut state = BrowserState::new("https://example.com");
        let second = state.add_workspace("Work");
        let first_settings = state.find_or_create_settings_tab();
        assert_eq!(state.find_or_create_settings_tab(), first_settings);

        state.active_workspace = second;
        let second_settings = state.find_or_create_settings_tab();
        assert_ne!(second_settings, first_settings);
        assert!(
            state.workspaces[second]
                .tabs
                .iter()
                .any(|tab| tab.id == second_settings)
        );
    }

    #[test]
    fn finds_later_copies_of_a_page_in_the_same_space_only() {
        let mut state = BrowserState::new("https://example.com/");
        let first = state.workspaces[0].tabs[0].id;
        let copy = state.add_tab(0, "https://example.com");
        let pinned_copy = state.add_tab(0, "https://example.com/");
        state.tab_mut(pinned_copy).unwrap().pinned = true;
        state.add_tab(0, "https://example.com/other");
        let work = state.add_workspace("Work");
        state.add_tab(work, "https://example.com/");

        assert_eq!(state.duplicate_tabs(), vec![copy]);
        assert!(!state.duplicate_tabs().contains(&first));
    }

    #[test]
    fn closing_duplicates_preserves_distinct_paths_queries_and_fragments() {
        let mut state = BrowserState::new("https://example.com/");
        for address in [
            "https://example.com//",
            "https://example.com/project",
            "https://example.com/project/",
            "https://example.com/?path=folder",
            "https://example.com/?path=folder/",
            "https://example.com/#/route",
            "https://example.com/#/route/",
            "file:///tmp/project",
            "file:///tmp/project/",
            "http://localhost:8000",
        ] {
            state.add_tab(0, address);
        }
        let page_copy = state.add_tab(0, "https://example.com/project/");
        let root_copy = state.add_tab(0, "http://localhost:8000/");
        assert_eq!(state.duplicate_tabs(), [page_copy, root_copy]);
    }

    #[test]
    fn tab_management_is_its_own_page_and_survives_a_restart() {
        let mut state = BrowserState::new("https://example.com/");
        let manager = state.find_or_create_tab_manager();
        assert_eq!(state.find_or_create_tab_manager(), manager);
        assert!(state.tab(manager).unwrap().kind == TabKind::Tabs);
        assert!(!state.tab(manager).unwrap().is_asleep());
        // Never put to sleep, and nor is the page in front.
        assert!(state.suspend_tab(manager).is_none());
        state.select_tab(manager);
        assert!(state.last_seen.contains_key(&manager));

        let restored = BrowserState::from_saved(state.saved_spaces(), "https://x.test/", "", false);
        assert!(
            restored.workspaces[0]
                .tabs
                .iter()
                .any(|tab| tab.kind == TabKind::Tabs && tab.url == "heion://tabs")
        );
    }

    #[test]
    fn keyboard_tab_order_follows_the_sidebar() {
        let mut state = BrowserState::new("https://example.com/loose-1");
        let loose_1 = state.workspaces[0].tabs[0].id;
        let open = state.add_folder(0, "Open".into());
        let shut = state.add_folder(0, "Shut".into());
        let in_open = state.add_tab(0, "https://example.com/in-open");
        state.tab_mut(in_open).unwrap().folder = Some(open);
        let in_shut = state.add_tab(0, "https://example.com/in-shut");
        state.tab_mut(in_shut).unwrap().folder = Some(shut);
        state.folder_mut(shut).unwrap().collapsed = true;
        let pin = state.add_tab(0, "https://example.com/pin");
        state.tab_mut(pin).unwrap().pinned = true;
        let loose_2 = state.add_tab(0, "https://example.com/loose-2");
        state.find_or_create_tab_manager();
        let elsewhere = state.add_workspace("Elsewhere");
        state.add_tab(elsewhere, "https://example.org/");

        assert_eq!(state.tab_order(), vec![pin, in_open, loose_1, loose_2]);
        assert_eq!(state.nth_tab(1), Some(pin));
        assert_eq!(state.nth_tab(3), Some(loose_1));
        assert_eq!(state.nth_tab(5), None);
        assert_eq!(state.nth_tab(9), Some(loose_2));
        assert_eq!(state.nth_tab(0), None);

        state.active_tab = Some(loose_2);
        assert_eq!(state.adjacent_tab(true), Some(pin));
        assert_eq!(state.adjacent_tab(false), Some(loose_1));
        state.active_tab = Some(pin);
        assert_eq!(state.adjacent_tab(false), Some(loose_2));
        // From a tab not in the list, such as one in a shut folder.
        state.active_tab = Some(in_shut);
        assert_eq!(state.adjacent_tab(true), Some(pin));
    }

    #[test]
    fn a_web_tab_without_an_engine_view_is_asleep() {
        let mut state = BrowserState::new("https://example.com/");
        let tab = state.add_tab(0, "https://example.org/");
        assert!(state.tab(tab).unwrap().is_asleep());
        assert!(
            state.idle_tabs(Duration::ZERO, Duration::ZERO).is_empty(),
            "a sleeping tab is not idle: it has nothing left to free"
        );
    }

    #[test]
    fn volume_stays_with_one_tab_across_playback_navigation_and_sleep() {
        let mut state = BrowserState::new("https://example.com/");
        let front = state.active_tab.unwrap();
        let other = state.add_tab(0, "https://example.com/");
        let quiet = TabSound {
            level: 0.5,
            muted: false,
        };
        assert!(state.set_tab_sound(other, quiet).is_none());
        assert_eq!(state.tab(other).unwrap().sound, quiet);
        assert_eq!(state.tab(front).unwrap().sound, TabSound::default());
        assert_eq!(state.active_tab, Some(front));

        let tab = state.tab_mut(other).unwrap();
        assert!(tab.is_asleep());
        tab.playing = true;
        tab.loading = true;
        state.suspend_tab(other);
        assert!(state.tab(other).unwrap().loading);

        let tab = state.tab_mut(other).unwrap();
        tab.playing = false;
        tab.url = "https://elsewhere.test/".into();
        state.suspend_tab(other);
        assert!(!state.tab(other).unwrap().loading);
        assert_eq!(state.tab(other).unwrap().sound, quiet);
        let settings = state.find_or_create_settings_tab();
        state.set_tab_sound(settings, quiet);
        assert_eq!(state.tab(settings).unwrap().sound, TabSound::default());
    }

    #[test]
    fn a_tab_keeps_its_volume_for_the_next_start() {
        let mut state = BrowserState::new("https://example.com/");
        let other = state.add_tab(0, "https://example.com/");
        let quiet = TabSound {
            level: 0.5,
            muted: true,
        };
        state.set_tab_sound(other, quiet);
        assert!(state.session_dirty);
        let saved = serde_json::to_string(&state.saved_spaces()).unwrap();
        assert_eq!(saved.matches("sound").count(), 1);
        let saved = serde_json::from_str(&saved).unwrap();
        let state = BrowserState::from_saved(saved, "heion://newtab", "", false);
        let tabs = &state.workspaces[0].tabs;
        let sounds: Vec<_> = tabs.iter().map(|tab| tab.sound).collect();
        assert_eq!(sounds, [TabSound::default(), quiet]);
    }

    #[test]
    fn a_tab_is_silent_when_muted_and_untouched_at_full_volume() {
        let sound = |level, muted| TabSound { level, muted }.gain();
        assert_eq!(TabSound::default().gain(), 1.0);
        assert_eq!(sound(0.5, false), 0.25);
        assert_eq!(sound(1.0, true), 0.0);
    }

    #[test]
    fn background_players_stay_awake_independently() {
        let mut state = BrowserState::new("https://front.test/");
        let first = state.add_tab(0, "https://first.test/");
        let second = state.add_tab(0, "https://second.test/");
        for id in [first, second] {
            let tab = state.tab_mut(id).unwrap();
            tab.loading = true;
            tab.playing = true;
        }
        for id in [first, second] {
            state.suspend_tab(id);
            assert!(state.tab(id).unwrap().loading);
        }
        state.tab_mut(second).unwrap().playing = false;
        state.suspend_tab(second);
        state.suspend_tab(first);
        assert!(!state.tab(second).unwrap().loading);
        assert!(state.tab(first).unwrap().loading);
    }

    #[test]
    fn both_split_panes_stay_awake_until_the_split_ends() {
        let mut state = BrowserState::new("https://left.test/");
        let left = state.active_tab.unwrap();
        let right = state.add_tab(0, "https://right.test/");
        let other = state.add_tab(0, "https://other.test/");
        assert!(state.start_split(right));
        assert!(state.protected_from_sleep(right));
        assert!(!state.protected_from_sleep(other));
        state.swap_split();
        assert!(state.select_tab(right));
        assert!(state.protected_from_sleep(left));
        let manager = state.find_or_create_tab_manager();
        assert!(state.select_tab(manager));
        for id in [left, right] {
            assert!(state.protected_from_sleep(id));
            state.tab_mut(id).unwrap().loading = true;
            state.suspend_tab(id);
            assert!(state.tab(id).unwrap().loading);
        }
        state.split = None;
        assert!(!state.protected_from_sleep(left));
        assert!(!state.protected_from_sleep(right));
        state.suspend_tab(right);
        assert!(!state.tab(right).unwrap().loading);
    }

    #[test]
    fn autosave_keeps_a_recoverable_copy_of_an_invalid_session() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("spaces.json");
        let original = br#"{"spaces":[{"name":"Work""#;
        std::fs::write(&path, original).unwrap();
        let mut state = BrowserState::restore_from(Some(path.clone()), "heion://newtab", "", false);
        assert!(state.save_session());
        assert_eq!(
            std::fs::read(path.with_added_extension("recovery-1")).unwrap(),
            original
        );
        let saved: SavedSpaces = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
        assert_eq!(saved.spaces.len(), 1);
    }

    #[test]
    fn a_session_must_contain_spaces_even_when_the_json_parses() {
        assert!(serde_json::from_str::<SavedSpaces>(r#"{"unknown":"old session"}"#).is_err());
        assert!(serde_json::from_str::<SavedSpaces>(r#"{"spaces":[]}"#).is_ok());
    }

    #[test]
    fn a_failed_session_read_prevents_later_autosave_even_when_the_path_becomes_writable() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("spaces.json");
        std::fs::create_dir(&path).unwrap();
        let mut state = BrowserState::restore_from(Some(path.clone()), "heion://newtab", "", false);
        std::fs::remove_dir(&path).unwrap();
        std::fs::write(&path, b"original").unwrap();
        assert!(state.save_session());
        state.add_tab(0, "https://other.test/");
        assert!(state.save_session());
        assert_eq!(std::fs::read(path).unwrap(), b"original");
    }

    #[test]
    fn reopens_closed_tabs_where_they_were() {
        let mut state = BrowserState::new("https://example.com/one");
        let second = state.add_workspace("Research");
        let folder = state.add_folder(second, "Reading".to_owned());
        let kept = state.add_tab(second, "https://example.org/kept");
        let closed = state.add_tab(second, "https://example.org/closed");
        state.tab_mut(closed).unwrap().folder = Some(folder);
        state.add_tab(second, "https://example.org/after");
        state.add_heion_page(0);
        let first = state.workspaces[0].tabs[0].id;
        let internal = state.workspaces[0].tabs[1].id;
        state.select_tab(first);

        assert!(state.remove_tab(closed).is_none());
        state.remove_tab(internal);
        state.folder_mut(folder).unwrap().collapsed = true;
        state.workspaces.swap(0, 1);

        let (tab, url) = state.reopen_closed_tab().unwrap();
        assert_eq!(url, "https://example.org/closed");
        let space = &state.workspaces[0];
        assert_eq!(space.name, "Research");
        assert_eq!(space.tabs[0].id, kept);
        assert_eq!(space.tabs[1].id, tab);
        assert_eq!(space.tabs[1].folder, Some(folder));
        assert!(!space.folders[0].collapsed);
        // The internal page is not remembered.
        assert!(state.reopen_closed_tab().is_none());
    }

    #[test]
    fn opens_the_internal_new_tab_as_the_homepage() {
        let state = BrowserState::from_saved(SavedSpaces::default(), "heion://newtab", "", false);
        let tab = state.active_tab().unwrap();
        assert!(matches!(tab.kind, TabKind::NewTab));
        assert_eq!(tab.url, "heion://newtab");
    }

    #[test]
    fn restores_spaces_and_pins_without_discarding_an_explicit_url() {
        let mut state = BrowserState::new("https://example.com");
        let first = state.active_tab.unwrap();
        let second = state.add_workspace("Research");
        let pinned = state.add_tab(second, "https://example.org/visited");
        let tab = state.tab_mut(pinned).unwrap();
        tab.pinned = true;
        tab.pin_anchor = Some(crate::library::Favourite {
            title: "Notes".to_owned(),
            url: "https://example.org/notes".to_owned(),
        });
        assert!(state.select_tab(pinned));
        assert_eq!(state.active_workspace, second);
        assert_eq!(state.tab_for_workspace(0), Some(first));

        let saved = serde_json::to_string(&state.saved_spaces()).unwrap();
        let restored = BrowserState::from_saved(
            serde_json::from_str(&saved).unwrap(),
            "https://example.com",
            "",
            false,
        );
        assert_eq!(restored.active_workspace, second);
        let tab = restored.active_tab().unwrap();
        assert!(tab.pinned);
        assert_eq!(tab.url, "https://example.org/visited");
        assert_eq!(
            tab.pin_anchor.as_ref().unwrap().url,
            "https://example.org/notes"
        );

        let opened = BrowserState::from_saved(
            serde_json::from_str(&saved).unwrap(),
            "https://example.net",
            "",
            true,
        );
        assert_eq!(opened.active_workspace, second);
        let tab = opened.active_tab().unwrap();
        assert!(!tab.pinned);
        assert_eq!(tab.url, "https://example.net");
        assert_eq!(opened.workspaces[second].tabs.len(), 2);
    }

    #[test]
    fn keeps_a_chosen_space_colour_and_falls_back_to_the_ring() {
        let mut state = BrowserState::new("https://example.com");
        let work = state.add_workspace("Work");
        assert!(state.set_space_colour(work, Some([10, 20, 30])));
        assert!(!state.set_space_colour(work, Some([10, 20, 30])));

        let saved = serde_json::to_string(&state.saved_spaces()).unwrap();
        let restored = BrowserState::from_saved(
            serde_json::from_str(&saved).unwrap(),
            "https://fallback.test/",
            "",
            false,
        );
        assert_eq!(
            restored.space_colour(work, 0),
            egui::Color32::from_rgb(10, 20, 30)
        );
        assert_eq!(
            restored.space_colour(0, 2),
            crate::theme::workspace_color_from(0, 2)
        );

        let mut restored = restored;
        assert!(restored.set_space_colour(work, None));
        assert_eq!(
            restored.space_colour(work, 0),
            crate::theme::workspace_color_from(work, 0)
        );
        assert!(!saved.contains("\"colour\":null"));
    }

    #[test]
    fn restores_tab_order_and_selected_tab_in_each_space() {
        let mut state = BrowserState::new("https://example.com/first");
        let history = state.find_or_create_history_tab();
        let last = state.add_tab(0, "https://example.com/last");
        assert!(state.select_tab(history));
        let work = state.add_workspace("Work");
        let first = state.add_tab(work, "https://example.org/first");
        state.add_heion_page(work);
        assert!(state.select_tab(first));

        let restored =
            BrowserState::from_saved(state.saved_spaces(), "https://fallback.test/", "", false);
        assert_eq!(restored.active_workspace, work);
        assert_eq!(
            restored.active_tab().unwrap().url,
            "https://example.org/first"
        );
        assert_eq!(restored.workspaces[0].tabs.len(), 3);
        assert_eq!(restored.workspaces[0].tabs[1].url, "heion://history");
        assert_eq!(
            restored.workspaces[0].tabs[2].url,
            state.tab(last).unwrap().url
        );
        let selected = restored.tab_for_workspace(0).unwrap();
        assert!(restored.tab(selected).unwrap().kind == TabKind::History);
        assert!(
            restored
                .workspaces
                .iter()
                .flat_map(|space| &space.tabs)
                .all(|tab| tab.webview.is_none())
        );
    }

    #[test]
    fn grouping_creates_a_folder_in_the_same_workspace() {
        let mut state = BrowserState::new("https://example.com/a");
        let first = state.active_tab.unwrap();
        let second = state.add_tab(0, "https://example.com/b");
        let third = state.add_tab(0, "https://example.com/c");
        let unrelated = state.add_workspace("Research");
        let foreign = state.add_tab(unrelated, "https://example.org");
        let (folder, true) = state.group_tabs(second, first).unwrap() else {
            panic!("dropping on a loose tab should create a folder");
        };
        assert_eq!(state.group_tabs(second, third), Some((folder, false)));
        assert_eq!(state.group_tabs(second, foreign), None);
        assert_eq!(state.workspaces.len(), 2);
        let tabs = &state.workspaces[0].tabs;
        assert_eq!(
            tabs.iter().map(|tab| tab.id).collect::<Vec<_>>(),
            [second, third, first]
        );
        assert!(tabs.iter().all(|tab| tab.folder == Some(folder)));
        assert!(!state.move_tab(first, unrelated, 0, Some(folder)));
        assert!(state.move_tab(third, unrelated, 1, None));
        assert_eq!(state.tab(third).unwrap().folder, None);
        assert!(state.remove_folder(folder));
        assert_eq!(state.active_tab, Some(first));
        assert_eq!(state.workspaces[0].tabs.len(), 2);
        assert!(
            state.workspaces[0]
                .tabs
                .iter()
                .all(|tab| tab.folder.is_none())
        );
    }

    #[test]
    fn restores_folder_members_and_collapsed_state_alongside_legacy_pins() {
        let saved: SavedSpaces = serde_json::from_str(
            r#"{
            "spaces": [
                {"name": "Home", "pins": [{"url": "https://example.com", "title": "Home pin"}]},
                {"name": "Work", "pins": [], "folders": [
                    {"name": "Notes", "collapsed": true, "tabs": [
                        {"site": {"url": "https://example.org/a", "title": "A"}},
                        {"site": {"url": "https://example.org/b", "title": "B"}, "pinned": true}
                    ]}
                ]}
            ],
            "active": 1
        }"#,
        )
        .unwrap();
        let state = BrowserState::from_saved(saved, "https://example.net", "", false);
        let saved = state.saved_spaces();
        let restored = BrowserState::from_saved(saved, "https://example.net", "", false);
        assert_eq!(restored.active_workspace, 1);
        assert_eq!(restored.adjacent_workspace(true), Some(0));
        assert_eq!(restored.adjacent_workspace(false), Some(0));
        let workspace = &restored.workspaces[1];
        let folder = &workspace.folders[0];
        assert_eq!(folder.name, "Notes");
        assert!(folder.collapsed);
        assert_eq!(workspace.tabs.len(), 2);
        assert!(
            workspace
                .tabs
                .iter()
                .all(|tab| tab.folder == Some(folder.id))
        );
        assert_eq!(workspace.tabs[0].title, "A");
        assert!(!workspace.tabs[0].pinned);
        assert_eq!(workspace.tabs[1].pin_anchor.as_ref().unwrap().title, "B");
        assert!(restored.workspaces[0].tabs[0].pinned);
        assert!(restored.workspaces[0].folders.is_empty());
    }

    #[test]
    fn moving_a_tab_updates_the_space_and_invalidates_the_old_selection() {
        let mut state = BrowserState::new("https://example.com");
        let initial = state.active_tab.unwrap();
        let replacement = state.add_heion_page(0);
        let second = state.add_workspace("Work");
        assert!(state.move_tab(initial, second, 0, None));
        assert!(state.select_tab(initial));
        assert_eq!(state.active_workspace, second);
        assert_eq!(state.tab_for_workspace(0), Some(replacement));
        assert!(state.remove_workspace(0));
        assert_eq!(state.active_workspace, 0);
        assert_eq!(state.active_tab, Some(initial));
    }

    #[test]
    fn a_private_space_is_never_saved_nor_reopened() {
        let mut state = BrowserState::new("https://example.com/");
        let private = state.add_private_workspace("Private");
        let secret = state.add_tab(private, "https://secret.test/");
        state.select_tab(secret);
        let saved = state.saved_spaces();
        assert_eq!(saved.spaces.len(), 1);
        assert_eq!(saved.active, 0);
        assert!(state.tab_is_private(secret));
        state.remove_tab(secret);
        assert!(state.closed_tabs.is_empty());
        assert!(state.remove_private_workspace(private).is_some());
        assert!(!state.has_private_space());
    }

    #[test]
    fn a_private_space_cannot_replace_the_last_regular_space_or_skip_cleanup() {
        let mut state = BrowserState::new("heion://newtab");
        let private = state.add_private_workspace("Private");
        assert!(!state.remove_workspace(0));
        assert!(!state.remove_workspace(private));
        let extra = state.add_workspace("Work");
        assert!(state.remove_workspace(extra));
        assert!(state.remove_private_workspace(private).is_some());
        assert_eq!(state.workspaces.len(), 1);
        assert!(!state.workspaces[0].private);
    }

    #[test]
    fn a_command_draft_stays_only_while_its_tab_is_in_front() {
        let draft = || {
            Some(crate::ui::CommandBar::new(
                crate::ui::CommandMode::CurrentTab,
                "query",
            ))
        };
        let mut state = BrowserState::new("heion://newtab");
        let front = state.active_tab.unwrap();
        let other = state.add_heion_page(0);
        state.command_bar = draft();
        assert!(state.select_tab(front));
        state.remove_tab(other);
        assert!(state.command_bar.is_some());
        let private = state.add_private_workspace("Private");
        let secret = state.add_heion_page(private);
        assert!(state.select_tab(secret));
        assert!(state.command_bar.is_none());
        state.command_bar = draft();
        state.remove_tab(secret);
        assert!(state.command_bar.is_none());
        let another = state.add_heion_page(private);
        assert!(state.select_tab(another));
        state.command_bar = draft();
        assert!(state.remove_private_workspace(private).is_some());
        assert!(state.command_bar.is_none());
    }

    #[test]
    fn a_private_space_cannot_claim_a_closed_tab_by_name_position_or_selection() {
        let mut state = BrowserState::new("heion://newtab");
        let work = state.add_workspace("Work");
        let closed = state.add_tab(work, "https://work.test/");
        state.remove_tab(closed);
        assert!(state.remove_workspace(work));
        let private = state.add_private_workspace("Work");
        assert_eq!(private, work);
        let front = state.add_heion_page(private);
        assert!(state.select_tab(front));
        let (tab, url) = state.reopen_closed_tab().unwrap();
        assert_eq!(url, "https://work.test/");
        assert!(!state.tab_is_private(tab));
        assert_eq!(state.tab_location(tab).unwrap().0, 0);
    }

    #[test]
    fn bulk_tab_actions_do_not_mix_private_and_regular_spaces() {
        let mut state = BrowserState::new("https://example.com");
        let regular = state.add_tab(0, "https://example.com");
        let private = state.add_private_workspace("Private");
        let secret = state.add_tab(private, "https://example.com");
        let second = state.add_tab(private, "https://example.com");
        assert_eq!(state.duplicate_tabs(), [regular]);
        state.select_tab(secret);
        assert_eq!(state.duplicate_tabs(), [second]);
        state.tabs_space = Some(private);
        state.remove_private_workspace(private);
        assert_eq!(state.tabs_space, None);
    }

    #[test]
    fn split_view_cannot_pair_private_and_regular_pages() {
        let mut state = BrowserState::new("heion://newtab");
        let regular = state.add_tab(0, "https://example.com");
        let private = state.add_private_workspace("Private");
        let other = state.add_tab(private, "https://other.example");
        state.select_tab(regular);
        assert!(!state.start_split(other));
        assert!(state.split.is_none());
    }

    #[test]
    fn tab_moves_and_both_menus_respect_private_spaces() {
        let mut state = BrowserState::new("https://regular.test/");
        let regular = state.active_tab.unwrap();
        let private = state.add_private_workspace("Private");
        let secret = state.add_tab(private, "https://secret.test/");
        assert!(tab_move_targets(&state.workspaces, 0).next().is_none());
        assert!(!state.move_tab(regular, private, 0, None));
        assert!(!state.move_tab(secret, 0, 0, None));
        assert!(!state.tab_is_private(regular));
        assert!(state.tab_is_private(secret));
        assert!(
            !serde_json::to_string(&state.saved_spaces())
                .unwrap()
                .contains("secret.test")
        );

        let work = state.add_workspace("Work");
        let second = state.add_private_workspace("Private 2");
        for (from, to) in [(0, work), (private, second)] {
            assert!(
                tab_move_targets(&state.workspaces, from)
                    .map(|(index, _)| index)
                    .eq([to])
            );
        }
        assert!(state.move_tab(regular, work, 0, None));
        assert!(state.move_tab(secret, second, 0, None));
    }
}
