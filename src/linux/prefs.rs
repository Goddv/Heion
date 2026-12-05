//! The settings the native Linux frontends read and change.
//!
//! They live in the profile's `settings.json`, the same file and the same
//! field names as the egui chrome's, so a profile opened by either keeps its
//! homepage, search engine and appearance. Fields only the egui chrome knows —
//! Liquid Glass, translucency, wallpapers, widgets, Sparkle — are carried
//! through untouched rather than dropped, and none of them is offered here.

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::theme::ThemeMode;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SearchEngine {
    DuckDuckGo,
    Google,
    Bing,
    Startpage,
}

impl SearchEngine {
    pub const ALL: [SearchEngine; 4] = [
        SearchEngine::DuckDuckGo,
        SearchEngine::Google,
        SearchEngine::Bing,
        SearchEngine::Startpage,
    ];

    pub fn label(self) -> &'static str {
        match self {
            SearchEngine::DuckDuckGo => "DuckDuckGo",
            SearchEngine::Google => "Google",
            SearchEngine::Bing => "Bing",
            SearchEngine::Startpage => "Startpage",
        }
    }

    /// The search page, and the name of its query parameter: what the new tab
    /// page's form submits to without a round trip through the browser.
    pub fn form(self) -> (&'static str, &'static str) {
        match self {
            SearchEngine::DuckDuckGo => ("https://duckduckgo.com/", "q"),
            SearchEngine::Google => ("https://www.google.com/search", "q"),
            SearchEngine::Bing => ("https://www.bing.com/search", "q"),
            SearchEngine::Startpage => ("https://www.startpage.com/sp/search", "query"),
        }
    }

    pub fn query_url(self, query: &str) -> String {
        let (action, field) = self.form();
        let mut url = url::Url::parse(action).expect("search engine URLs are valid");
        url.query_pairs_mut().append_pair(field, query);
        url.into()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum NewTabPage {
    #[serde(alias = "Blank", alias = "ZervoPage")]
    HeionPage,
    Homepage,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Layout {
    #[serde(alias = "Bar")]
    Sidebar,
    FullPage,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Prefs {
    /// BCP 47 locale code. Empty follows the system.
    pub language: String,
    pub theme: ThemeMode,
    pub homepage: String,
    pub search_engine: SearchEngine,
    pub new_tab_page: NewTabPage,
    pub always_show_tab_close: bool,
    pub show_forward_button: bool,
    pub show_reload_button: bool,
    pub show_tab_counts: bool,
    pub compact_sidebar: bool,
    /// `FullPage` starts with the sidebar folded away.
    pub layout: Layout,
    pub sidebar_width: f32,
    /// Ask where each download goes. Kept for the day the runner downloads.
    pub ask_where_to_save: bool,
    /// Reopen the last session's tabs at launch.
    pub restore_session: bool,
    /// The page zoom new tabs start at, as a factor.
    pub default_zoom: f64,
    /// Everything this frontend does not show, kept as it was found.
    #[serde(flatten)]
    pub other: Map<String, Value>,
}

impl Default for Prefs {
    fn default() -> Self {
        Self {
            language: String::new(),
            theme: ThemeMode::Auto,
            homepage: "heion://newtab".to_owned(),
            search_engine: SearchEngine::DuckDuckGo,
            new_tab_page: NewTabPage::HeionPage,
            always_show_tab_close: false,
            show_forward_button: true,
            show_reload_button: true,
            show_tab_counts: false,
            compact_sidebar: false,
            layout: Layout::Sidebar,
            sidebar_width: 260.0,
            ask_where_to_save: false,
            restore_session: true,
            default_zoom: 1.0,
            other: Map::new(),
        }
    }
}

impl Prefs {
    pub fn load() -> Self {
        let mut prefs: Prefs = crate::store::load_or_default(path());
        prefs.default_zoom = prefs.default_zoom.clamp(0.3, 5.0);
        prefs.sidebar_width = prefs.sidebar_width.clamp(180.0, 480.0);
        prefs
    }

    pub fn save(&self) -> bool {
        crate::store::save(path(), self)
    }

    /// The page a new tab opens on.
    pub fn new_tab_url(&self) -> String {
        match self.new_tab_page {
            NewTabPage::HeionPage => super::pages::NEW_TAB.to_owned(),
            NewTabPage::Homepage if self.homepage.trim().is_empty() => {
                super::pages::NEW_TAB.to_owned()
            },
            NewTabPage::Homepage => self.homepage.clone(),
        }
    }
}

fn path() -> Option<std::path::PathBuf> {
    Some(crate::profiles::active_data_dir()?.join("settings.json"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_what_it_does_not_show() {
        let saved = r#"{"homepage":"https://example.org","sidebar_material":"Glass",
            "accent":"Blue","search_engine":"Startpage"}"#;
        let prefs: Prefs = serde_json::from_str(saved).unwrap();
        assert_eq!(prefs.search_engine, SearchEngine::Startpage);
        assert_eq!(prefs.homepage, "https://example.org");
        let written = serde_json::to_value(&prefs).unwrap();
        assert_eq!(written["sidebar_material"], "Glass");
        assert_eq!(written["accent"], "Blue");
    }

    #[test]
    fn search_urls_escape_the_query() {
        assert_eq!(
            SearchEngine::DuckDuckGo.query_url("rust & servo"),
            "https://duckduckgo.com/?q=rust+%26+servo"
        );
        assert_eq!(
            SearchEngine::Startpage.query_url("a"),
            "https://www.startpage.com/sp/search?query=a"
        );
    }
}
