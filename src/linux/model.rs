//! The browser the GTK frontend draws: Spaces, their tabs, what was just
//! closed, favourites and history, and the settings.
//!
//! A frontend never edits this directly. It sends a [`Command`] — something the
//! person did, or something the engine reported — and gets back the
//! [`Effect`]s to carry out: load this page, drop that view, redraw the
//! sidebar. Keeping every change behind [`Browser::apply`] keeps the window
//! code to drawing, and lets the behaviour be tested without a display.
//!
//! The session is written to the profile's `spaces.json` in the egui chrome's
//! format, so tabs and Spaces survive moving between frontends. What this model
//! does not use (folders, pin anchors, legacy pins) is carried through as-is.

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use super::pages;
use super::prefs::Prefs;
use crate::l10n::text as tr;
use crate::library::Library;

pub type TabId = u64;

/// How many closed tabs can be brought back.
const CLOSED_LIMIT: usize = 25;

#[derive(Clone, Debug)]
pub struct Tab {
    pub id: TabId,
    pub url: String,
    pub title: String,
    pub pinned: bool,
    pub loading: bool,
    pub zoom: f64,
    other: Map<String, Value>,
}

impl Tab {
    /// What the sidebar row and window title say.
    pub fn label(&self) -> String {
        if !self.title.trim().is_empty() {
            return self.title.clone();
        }
        if pages::is_internal(&self.url) {
            return tr("common-new-tab").to_owned();
        }
        url::Url::parse(&self.url)
            .ok()
            .and_then(|url| url.host_str().map(str::to_owned))
            .unwrap_or_else(|| self.url.clone())
    }

    /// What the address field shows: nothing for the new tab page, so typing
    /// starts a search.
    pub fn address(&self) -> &str {
        if self.url == pages::NEW_TAB {
            ""
        } else {
            &self.url
        }
    }
}

#[derive(Clone, Debug)]
pub struct Space {
    pub name: String,
    pub colour: Option<[u8; 3]>,
    pub tabs: Vec<Tab>,
    pub selected: Option<TabId>,
    other: Map<String, Value>,
}

impl Space {
    fn pinned_count(&self) -> usize {
        self.tabs.iter().take_while(|tab| tab.pinned).count()
    }
}

#[derive(Clone, Debug)]
struct Closed {
    space: usize,
    index: usize,
    url: String,
    title: String,
}

/// Something that happened: the person asked, or the engine reported.
#[derive(Clone, Debug)]
pub enum Command {
    NewTab {
        url: Option<String>,
        select: bool,
    },
    /// What was typed into the address field, for `tab` or the selected tab.
    Navigate {
        tab: Option<TabId>,
        input: String,
    },
    Close {
        tab: TabId,
    },
    CloseOthers {
        tab: TabId,
    },
    Select {
        tab: TabId,
    },
    /// Ctrl+1…8 pick by position; 9 is always the last tab.
    SelectIndex {
        index: usize,
    },
    Cycle {
        step: i32,
    },
    TogglePin {
        tab: TabId,
    },
    Move {
        tab: TabId,
        to: usize,
    },
    Duplicate {
        tab: TabId,
    },
    ReopenClosed,
    Home,
    NewSpace {
        name: Option<String>,
    },
    RenameSpace {
        index: usize,
        name: String,
    },
    RemoveSpace {
        index: usize,
    },
    SwitchSpace {
        index: usize,
    },
    CycleSpace {
        step: i32,
    },
    /// Star or unstar the selected tab's page.
    ToggleFavourite,
    RemoveFavourite {
        url: String,
    },
    /// Forget one visit, named by address and time so it survives others
    /// being forgotten first.
    ForgetVisit {
        url: String,
        at: i64,
    },
    ClearHistory,
    Zoom {
        tab: TabId,
        factor: f64,
    },
    // Reports from the engine.
    UrlChanged {
        tab: TabId,
        url: String,
    },
    TitleChanged {
        tab: TabId,
        title: String,
    },
    Loading {
        tab: TabId,
        loading: bool,
    },
    SetPrefs {
        prefs: Box<Prefs>,
    },
}

/// What the frontend has to do about it.
#[derive(Clone, Debug, PartialEq)]
pub enum Effect {
    /// Make `tab` the visible one, creating its view and loading `url` first
    /// if it has none yet.
    Show {
        tab: TabId,
        url: String,
    },
    /// Load `url` in `tab`'s view. `heion://` pages are rendered by
    /// [`pages::html`] and loaded as HTML.
    Load {
        tab: TabId,
        url: String,
    },
    /// The tab is gone: drop its view and its engine process.
    Discard {
        tab: TabId,
    },
    /// Spaces or tabs were added, removed or reordered.
    Sidebar,
    /// One tab's title, address or loading state changed.
    TabChanged {
        tab: TabId,
    },
    Zoom {
        tab: TabId,
        factor: f64,
    },
    Prefs,
    /// The favourite star or the history list may read differently.
    Library,
}

pub struct Browser {
    pub spaces: Vec<Space>,
    pub active: usize,
    pub prefs: Prefs,
    pub library: Library,
    closed: Vec<Closed>,
    next_id: TabId,
    session_dirty: bool,
}

impl Browser {
    /// The profile's browser as it was left, or a fresh one.
    pub fn load() -> Self {
        let prefs = Prefs::load();
        let library = Library::load();
        let saved: Option<SavedSpaces> = session_path()
            .and_then(|path| std::fs::read(path).ok())
            .and_then(|bytes| serde_json::from_slice(&bytes).ok());
        let mut browser = Self::new(prefs, library);
        if let Some(saved) = saved
            && browser.prefs.restore_session
        {
            browser.restore(saved);
        }
        browser.ensure_tab();
        browser
    }

    pub fn new(prefs: Prefs, library: Library) -> Self {
        Self {
            spaces: Vec::new(),
            active: 0,
            prefs,
            library,
            closed: Vec::new(),
            next_id: 1,
            session_dirty: false,
        }
    }

    fn restore(&mut self, saved: SavedSpaces) {
        for space in saved.spaces {
            let tabs: Vec<SavedTab> = match space.tabs {
                Some(tabs) => tabs,
                // Saved before tabs were: only the pins were kept.
                None => space
                    .pins
                    .iter()
                    .map(|pin| SavedTab {
                        url: pin.url.clone(),
                        title: pin.title.clone(),
                        pinned: true,
                        other: Map::new(),
                    })
                    .collect(),
            };
            let tabs: Vec<Tab> = tabs
                .into_iter()
                .filter(|tab| !tab.url.is_empty())
                .map(|tab| self.make_tab(tab.url, tab.title, tab.pinned, tab.other))
                .collect();
            let selected = space
                .selected
                .and_then(|index| tabs.get(index))
                .or(tabs.first())
                .map(|tab| tab.id);
            let mut other = space.other;
            other.insert(
                "pins".to_owned(),
                serde_json::to_value(&space.pins).unwrap_or_default(),
            );
            self.spaces.push(Space {
                name: space.name,
                colour: space.colour,
                tabs,
                selected,
                other,
            });
        }
        self.active = saved.active.min(self.spaces.len().saturating_sub(1));
    }

    fn make_tab(
        &mut self,
        url: String,
        title: String,
        pinned: bool,
        other: Map<String, Value>,
    ) -> Tab {
        let id = self.next_id;
        self.next_id += 1;
        Tab {
            id,
            url,
            title,
            pinned,
            loading: false,
            zoom: self.prefs.default_zoom,
            other,
        }
    }

    /// There is always a Space, and the active one always has a tab.
    fn ensure_tab(&mut self) -> Option<TabId> {
        if self.spaces.is_empty() {
            let name = self
                .prefs
                .other
                .get("first_space")
                .and_then(Value::as_str)
                .filter(|name| !name.trim().is_empty())
                .unwrap_or("Personal")
                .to_owned();
            self.spaces.push(Space {
                name,
                colour: None,
                tabs: Vec::new(),
                selected: None,
                other: Map::new(),
            });
            self.active = 0;
        }
        let space = &self.spaces[self.active];
        if space.tabs.is_empty() {
            let url = self.prefs.new_tab_url();
            let tab = self.make_tab(url, String::new(), false, Map::new());
            let id = tab.id;
            let space = &mut self.spaces[self.active];
            space.tabs.push(tab);
            space.selected = Some(id);
            self.session_dirty = true;
            return Some(id);
        }
        None
    }

    pub fn space(&self) -> &Space {
        &self.spaces[self.active]
    }

    pub fn selected(&self) -> Option<&Tab> {
        let space = self.space();
        let id = space.selected?;
        space.tabs.iter().find(|tab| tab.id == id)
    }

    pub fn tab(&self, id: TabId) -> Option<&Tab> {
        self.spaces
            .iter()
            .flat_map(|space| &space.tabs)
            .find(|tab| tab.id == id)
    }

    fn tab_mut(&mut self, id: TabId) -> Option<&mut Tab> {
        self.spaces
            .iter_mut()
            .flat_map(|space| &mut space.tabs)
            .find(|tab| tab.id == id)
    }

    fn locate(&self, id: TabId) -> Option<(usize, usize)> {
        self.spaces.iter().enumerate().find_map(|(space, s)| {
            s.tabs
                .iter()
                .position(|tab| tab.id == id)
                .map(|index| (space, index))
        })
    }

    fn show_selected(&mut self) -> Vec<Effect> {
        if let Some(_new) = self.ensure_tab() {
            // A fresh tab is selected by construction.
        }
        match self.selected() {
            Some(tab) => vec![Effect::Show {
                tab: tab.id,
                url: tab.url.clone(),
            }],
            None => Vec::new(),
        }
    }

    /// The effects that put the browser on screen at launch.
    pub fn start(&mut self) -> Vec<Effect> {
        let mut effects = vec![Effect::Sidebar];
        effects.extend(self.show_selected());
        effects
    }

    pub fn apply(&mut self, command: Command) -> Vec<Effect> {
        let effects = self.apply_inner(command);
        if effects.iter().any(|effect| {
            matches!(
                effect,
                Effect::Sidebar
                    | Effect::Show { .. }
                    | Effect::Load { .. }
                    | Effect::Discard { .. }
            )
        }) {
            self.session_dirty = true;
        }
        effects
    }

    fn apply_inner(&mut self, command: Command) -> Vec<Effect> {
        match command {
            Command::NewTab { url, select } => {
                let url = url
                    .map(|input| resolve(&input, &self.prefs))
                    .unwrap_or_else(|| self.prefs.new_tab_url());
                let tab = self.make_tab(url.clone(), String::new(), false, Map::new());
                let id = tab.id;
                let space = &mut self.spaces[self.active];
                // After the selected tab, as a link opened from it would be.
                let at = space
                    .selected
                    .and_then(|sel| space.tabs.iter().position(|tab| tab.id == sel))
                    .map(|index| index + 1)
                    .unwrap_or(space.tabs.len())
                    .max(space.pinned_count());
                space.tabs.insert(at, tab);
                if select {
                    space.selected = Some(id);
                    vec![Effect::Sidebar, Effect::Show { tab: id, url }]
                } else {
                    vec![Effect::Sidebar]
                }
            },
            Command::Navigate { tab, input } => {
                let Some(id) = tab.or(self.space().selected) else {
                    return Vec::new();
                };
                let url = resolve(&input, &self.prefs);
                if url.is_empty() {
                    return Vec::new();
                }
                let Some(tab) = self.tab_mut(id) else {
                    return Vec::new();
                };
                tab.url = url.clone();
                tab.title.clear();
                vec![
                    Effect::TabChanged { tab: id },
                    Effect::Load { tab: id, url },
                ]
            },
            Command::Home => {
                let home = if self.prefs.homepage.trim().is_empty() {
                    pages::NEW_TAB.to_owned()
                } else {
                    self.prefs.homepage.clone()
                };
                self.apply_inner(Command::Navigate {
                    tab: None,
                    input: home,
                })
            },
            Command::Close { tab } => self.close(tab),
            Command::CloseOthers { tab } => {
                let others: Vec<TabId> = self
                    .space()
                    .tabs
                    .iter()
                    .filter(|other| other.id != tab && !other.pinned)
                    .map(|other| other.id)
                    .collect();
                let mut effects = Vec::new();
                for id in others {
                    effects.extend(self.close(id));
                }
                effects.extend(self.apply_inner(Command::Select { tab }));
                effects
            },
            Command::Select { tab } => {
                let Some((space, _)) = self.locate(tab) else {
                    return Vec::new();
                };
                let changed_space = space != self.active;
                self.active = space;
                self.spaces[space].selected = Some(tab);
                let mut effects = self.show_selected();
                if changed_space {
                    effects.insert(0, Effect::Sidebar);
                }
                effects
            },
            Command::SelectIndex { index } => {
                let tabs = &self.space().tabs;
                let pick = if index >= 8 {
                    tabs.last()
                } else {
                    tabs.get(index)
                };
                match pick.map(|tab| tab.id) {
                    Some(tab) => self.apply_inner(Command::Select { tab }),
                    None => Vec::new(),
                }
            },
            Command::Cycle { step } => {
                let space = self.space();
                let count = space.tabs.len() as i64;
                if count == 0 {
                    return Vec::new();
                }
                let current = space
                    .selected
                    .and_then(|sel| space.tabs.iter().position(|tab| tab.id == sel))
                    .unwrap_or(0) as i64;
                let next = (current + i64::from(step)).rem_euclid(count) as usize;
                let tab = space.tabs[next].id;
                self.apply_inner(Command::Select { tab })
            },
            Command::TogglePin { tab } => {
                let Some((space, index)) = self.locate(tab) else {
                    return Vec::new();
                };
                let space = &mut self.spaces[space];
                let mut moved = space.tabs.remove(index);
                moved.pinned = !moved.pinned;
                // Pinned tabs sit together at the top: a new pin goes to the
                // end of them, an unpinned tab to the top of the rest.
                let at = space.pinned_count();
                space.tabs.insert(at, moved);
                vec![Effect::Sidebar]
            },
            Command::Move { tab, to } => {
                let Some((space, index)) = self.locate(tab) else {
                    return Vec::new();
                };
                let space = &mut self.spaces[space];
                let moved = space.tabs.remove(index);
                let pinned = space.pinned_count();
                let to = if moved.pinned {
                    to.min(pinned)
                } else {
                    to.clamp(pinned, space.tabs.len())
                };
                space.tabs.insert(to, moved);
                vec![Effect::Sidebar]
            },
            Command::Duplicate { tab } => {
                let Some(url) = self.tab(tab).map(|tab| tab.url.clone()) else {
                    return Vec::new();
                };
                self.apply_inner(Command::NewTab {
                    url: Some(url),
                    select: true,
                })
            },
            Command::ReopenClosed => {
                let Some(closed) = self.closed.pop() else {
                    return Vec::new();
                };
                let space_index = closed.space.min(self.spaces.len() - 1);
                let tab = self.make_tab(closed.url.clone(), closed.title, false, Map::new());
                let id = tab.id;
                let space = &mut self.spaces[space_index];
                let at = closed.index.clamp(space.pinned_count(), space.tabs.len());
                space.tabs.insert(at, tab);
                space.selected = Some(id);
                self.active = space_index;
                vec![
                    Effect::Sidebar,
                    Effect::Show {
                        tab: id,
                        url: closed.url,
                    },
                ]
            },
            Command::NewSpace { name } => {
                let name = name
                    .filter(|name| !name.trim().is_empty())
                    .unwrap_or_else(|| format!("Space {}", self.spaces.len() + 1));
                self.spaces.push(Space {
                    name,
                    colour: None,
                    tabs: Vec::new(),
                    selected: None,
                    other: Map::new(),
                });
                self.active = self.spaces.len() - 1;
                let mut effects = vec![Effect::Sidebar];
                effects.extend(self.show_selected());
                effects
            },
            Command::RenameSpace { index, name } => match self.spaces.get_mut(index) {
                Some(space) if !name.trim().is_empty() => {
                    space.name = name.trim().to_owned();
                    vec![Effect::Sidebar]
                },
                _ => Vec::new(),
            },
            Command::RemoveSpace { index } => {
                if self.spaces.len() < 2 || index >= self.spaces.len() {
                    return Vec::new();
                }
                let space = self.spaces.remove(index);
                let mut effects: Vec<Effect> = space
                    .tabs
                    .iter()
                    .map(|tab| Effect::Discard { tab: tab.id })
                    .collect();
                if self.active > index || self.active >= self.spaces.len() {
                    self.active = self.active.saturating_sub(1);
                }
                effects.push(Effect::Sidebar);
                effects.extend(self.show_selected());
                effects
            },
            Command::SwitchSpace { index } => {
                if index >= self.spaces.len() || index == self.active {
                    return Vec::new();
                }
                self.active = index;
                let mut effects = vec![Effect::Sidebar];
                effects.extend(self.show_selected());
                effects
            },
            Command::CycleSpace { step } => {
                let count = self.spaces.len() as i64;
                let next = (self.active as i64 + i64::from(step)).rem_euclid(count) as usize;
                self.apply_inner(Command::SwitchSpace { index: next })
            },
            Command::ToggleFavourite => {
                let Some(tab) = self.selected() else {
                    return Vec::new();
                };
                if pages::is_internal(&tab.url) {
                    return Vec::new();
                }
                let (url, title) = (tab.url.clone(), tab.label());
                self.library.toggle_favourite(&url, &title);
                self.library.save();
                vec![Effect::Library]
            },
            Command::RemoveFavourite { url } => {
                self.library.remove_favourite(&url);
                self.library.save();
                vec![Effect::Library]
            },
            Command::ForgetVisit { url, at } => {
                let found = self
                    .library
                    .history
                    .iter()
                    .position(|visit| visit.url == url && visit.at == at);
                match found {
                    Some(index) => {
                        self.library.forget(index);
                        vec![Effect::Library]
                    },
                    None => Vec::new(),
                }
            },
            Command::ClearHistory => {
                self.library.clear_history();
                self.library.save();
                vec![Effect::Library]
            },
            Command::Zoom { tab, factor } => {
                let factor = factor.clamp(0.3, 5.0);
                match self.tab_mut(tab) {
                    Some(t) => {
                        t.zoom = factor;
                        vec![Effect::Zoom { tab, factor }]
                    },
                    None => Vec::new(),
                }
            },
            Command::UrlChanged { tab, url } => {
                let Some(t) = self.tab_mut(tab) else {
                    return Vec::new();
                };
                // An internal page is loaded as a data: URL; it keeps its own
                // address rather than showing that.
                if pages::is_internal(&t.url) && (url.starts_with("data:") || url == "about:blank")
                {
                    return Vec::new();
                }
                if t.url == url {
                    return Vec::new();
                }
                t.url = url;
                self.session_dirty = true;
                vec![Effect::TabChanged { tab }, Effect::Library]
            },
            Command::TitleChanged { tab, title } => {
                let Some(t) = self.tab_mut(tab) else {
                    return Vec::new();
                };
                if pages::is_internal(&t.url) || t.title == title {
                    return Vec::new();
                }
                t.title = title;
                let (url, title) = (t.url.clone(), t.title.clone());
                self.library.record(&url, &title, now());
                self.session_dirty = true;
                vec![Effect::TabChanged { tab }]
            },
            Command::Loading { tab, loading } => {
                let Some(t) = self.tab_mut(tab) else {
                    return Vec::new();
                };
                t.loading = loading;
                if !loading && !pages::is_internal(&t.url) {
                    let (url, title) = (t.url.clone(), t.title.clone());
                    self.library.record(&url, &title, now());
                }
                vec![Effect::TabChanged { tab }]
            },
            Command::SetPrefs { prefs } => {
                self.prefs = *prefs;
                self.prefs.save();
                vec![Effect::Prefs, Effect::Sidebar]
            },
        }
    }

    fn close(&mut self, id: TabId) -> Vec<Effect> {
        let Some((space_index, index)) = self.locate(id) else {
            return Vec::new();
        };
        let space = &mut self.spaces[space_index];
        let tab = space.tabs.remove(index);
        if !pages::is_internal(&tab.url) {
            self.closed.push(Closed {
                space: space_index,
                index,
                url: tab.url.clone(),
                title: tab.title.clone(),
            });
            if self.closed.len() > CLOSED_LIMIT {
                self.closed.remove(0);
            }
        }
        let mut effects = vec![Effect::Discard { tab: id }, Effect::Sidebar];
        if space.selected == Some(id) {
            // The tab below takes its place; the one above if it was last.
            space.selected = space
                .tabs
                .get(index)
                .or_else(|| index.checked_sub(1).and_then(|i| space.tabs.get(i)))
                .map(|tab| tab.id);
            if space_index == self.active {
                effects.extend(self.show_selected());
            }
        }
        effects
    }

    /// Write whatever changed. Frontends call this every few seconds and on
    /// the way out.
    pub fn flush(&mut self) {
        if self.session_dirty {
            self.session_dirty = false;
            let saved = self.saved();
            if !crate::store::save(session_path(), &saved) {
                log::warn!("could not write spaces.json");
            }
        }
        if self.library.needs_save() {
            self.library.save();
        }
    }

    fn saved(&self) -> SavedSpaces {
        SavedSpaces {
            active: self.active,
            spaces: self
                .spaces
                .iter()
                .map(|space| {
                    let mut other = space.other.clone();
                    let pins = other
                        .remove("pins")
                        .and_then(|pins| serde_json::from_value(pins).ok())
                        .unwrap_or_default();
                    SavedSpace {
                        name: space.name.clone(),
                        colour: space.colour,
                        pins,
                        selected: space
                            .selected
                            .and_then(|sel| space.tabs.iter().position(|tab| tab.id == sel)),
                        tabs: Some(
                            space
                                .tabs
                                .iter()
                                .map(|tab| SavedTab {
                                    url: tab.url.clone(),
                                    title: tab.title.clone(),
                                    pinned: tab.pinned,
                                    other: tab.other.clone(),
                                })
                                .collect(),
                        ),
                        other,
                    }
                })
                .collect(),
        }
    }
}

fn now() -> i64 {
    jiff::Timestamp::now().as_second()
}

/// Turn what was typed into the address field into an address.
pub fn resolve(input: &str, prefs: &Prefs) -> String {
    let input = input.trim();
    if input.is_empty() {
        return String::new();
    }
    if pages::is_internal(input) {
        return input.to_owned();
    }
    if let Ok(url) = url::Url::parse(input)
        && matches!(
            url.scheme(),
            "http" | "https" | "file" | "about" | "data" | "view-source"
        )
    {
        return url.into();
    }
    if input.starts_with('/') {
        if let Ok(url) = url::Url::from_file_path(input) {
            return url.into();
        }
    }
    let looks_like_host = !input.contains(char::is_whitespace)
        && (input.contains('.') || input.starts_with("localhost"))
        && !input.ends_with('.');
    if looks_like_host
        && let Ok(url) = url::Url::parse(&format!("https://{input}"))
        && url.host_str().is_some()
    {
        // A dotted host with no scheme is a site; plain http for the local
        // network, where nothing has a certificate.
        let local = input.starts_with("localhost")
            || input.starts_with("127.")
            || input.starts_with("192.168.");
        return if local {
            format!("http://{input}")
        } else {
            url.into()
        };
    }
    prefs.search_engine.query_url(input)
}

fn session_path() -> Option<std::path::PathBuf> {
    Some(crate::profiles::active_data_dir()?.join("spaces.json"))
}

#[derive(Default, Deserialize, Serialize)]
#[serde(default)]
struct SavedSpaces {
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
    #[serde(flatten)]
    other: Map<String, Value>,
}

#[derive(Deserialize, Serialize)]
struct SavedTab {
    url: String,
    #[serde(default)]
    title: String,
    #[serde(default)]
    pinned: bool,
    #[serde(flatten)]
    other: Map<String, Value>,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn browser() -> Browser {
        let mut browser = Browser::new(Prefs::default(), Library::default());
        browser.ensure_tab();
        browser
    }

    fn selected(browser: &Browser) -> TabId {
        browser.space().selected.unwrap()
    }

    #[test]
    fn starts_with_one_new_tab() {
        let mut b = browser();
        assert_eq!(b.space().tabs.len(), 1);
        let effects = b.start();
        assert!(matches!(&effects[1], Effect::Show { url, .. } if url == pages::NEW_TAB));
    }

    #[test]
    fn typing_resolves_to_a_site_or_a_search() {
        let prefs = Prefs::default();
        assert_eq!(resolve("servo.org", &prefs), "https://servo.org/");
        assert_eq!(resolve("https://a.b/c", &prefs), "https://a.b/c");
        assert_eq!(resolve("localhost:8000", &prefs), "http://localhost:8000");
        assert_eq!(
            resolve("what is servo", &prefs),
            "https://duckduckgo.com/?q=what+is+servo"
        );
        assert_eq!(resolve("heion://newtab", &prefs), "heion://newtab");
        assert_eq!(resolve("/tmp/a.html", &prefs), "file:///tmp/a.html");
    }

    #[test]
    fn closing_selects_the_neighbour_and_can_be_undone() {
        let mut b = browser();
        let first = selected(&b);
        b.apply(Command::Navigate {
            tab: None,
            input: "a.org".into(),
        });
        b.apply(Command::NewTab {
            url: Some("b.org".into()),
            select: true,
        });
        let second = selected(&b);
        assert_ne!(first, second);
        let effects = b.apply(Command::Close { tab: second });
        assert!(effects.contains(&Effect::Discard { tab: second }));
        assert_eq!(selected(&b), first);
        b.apply(Command::ReopenClosed);
        assert_eq!(b.selected().unwrap().url, "https://b.org/");
        assert_eq!(b.space().tabs.len(), 2);
    }

    #[test]
    fn closing_the_last_tab_opens_a_new_one() {
        let mut b = browser();
        let only = selected(&b);
        b.apply(Command::Close { tab: only });
        assert_eq!(b.space().tabs.len(), 1);
        assert_ne!(selected(&b), only);
    }

    #[test]
    fn pins_stay_on_top() {
        let mut b = browser();
        b.apply(Command::NewTab {
            url: Some("b.org".into()),
            select: true,
        });
        let second = selected(&b);
        b.apply(Command::TogglePin { tab: second });
        assert_eq!(b.space().tabs[0].id, second);
        assert!(b.space().tabs[0].pinned);
        // An unpinned tab cannot be moved above a pin.
        let other = b.space().tabs[1].id;
        b.apply(Command::Move { tab: other, to: 0 });
        assert_eq!(b.space().tabs[0].id, second);
    }

    #[test]
    fn spaces_keep_their_own_tabs() {
        let mut b = browser();
        let first = selected(&b);
        b.apply(Command::NewSpace {
            name: Some("Work".into()),
        });
        assert_eq!(b.active, 1);
        assert_ne!(selected(&b), first);
        b.apply(Command::SwitchSpace { index: 0 });
        assert_eq!(selected(&b), first);
        let effects = b.apply(Command::RemoveSpace { index: 1 });
        assert_eq!(b.spaces.len(), 1);
        assert!(effects.iter().any(|e| matches!(e, Effect::Discard { .. })));
    }

    #[test]
    fn the_session_round_trips_in_the_shared_format() {
        let json = r#"{"active":0,"spaces":[{"name":"Home","colour":[1,2,3],
            "pins":[],"selected":1,"folders":[{"name":"F","collapsed":true}],
            "tabs":[{"url":"https://a.org/","title":"A","pinned":true,"folder":0},
                    {"url":"https://b.org/","title":"B"}]}]}"#;
        let saved: SavedSpaces = serde_json::from_str(json).unwrap();
        let mut b = Browser::new(Prefs::default(), Library::default());
        b.restore(saved);
        assert_eq!(b.selected().unwrap().url, "https://b.org/");
        assert!(b.space().tabs[0].pinned);
        let written = serde_json::to_value(b.saved()).unwrap();
        assert_eq!(written["spaces"][0]["folders"][0]["name"], "F");
        assert_eq!(written["spaces"][0]["tabs"][0]["folder"], 0);
        assert_eq!(written["spaces"][0]["selected"], 1);
    }

    #[test]
    fn internal_pages_keep_their_address() {
        let mut b = browser();
        let tab = selected(&b);
        let effects = b.apply(Command::UrlChanged {
            tab,
            url: "data:text/html,…".into(),
        });
        assert!(effects.is_empty());
        assert_eq!(b.selected().unwrap().address(), "");
    }
}
