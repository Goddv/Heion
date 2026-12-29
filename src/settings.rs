//! User settings, persisted as JSON in the platform config directory
//! (`~/Library/Application Support/Heion/settings.json` on macOS).

use crate::l10n::text as tr;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::theme::{AccentColor, ThemeMode, Translucency};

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

    pub fn label(&self) -> &'static str {
        match self {
            SearchEngine::DuckDuckGo => "DuckDuckGo",
            SearchEngine::Google => "Google",
            SearchEngine::Bing => "Bing",
            SearchEngine::Startpage => "Startpage",
        }
    }

    /// Build a search URL from an already-percent-escaped query.
    pub fn query_url(&self, escaped_query: &str) -> String {
        match self {
            SearchEngine::DuckDuckGo => {
                format!("https://duckduckgo.com/?q={escaped_query}")
            },
            SearchEngine::Google => {
                format!("https://www.google.com/search?q={escaped_query}")
            },
            SearchEngine::Bing => format!("https://www.bing.com/search?q={escaped_query}"),
            SearchEngine::Startpage => {
                format!("https://www.startpage.com/sp/search?query={escaped_query}")
            },
        }
    }
}

/// Shared by the frame, sidebar and a New Tab set to match the window.
/// Keep the original persistence key so existing profiles retain their choice.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum SidebarMaterial {
    /// The frosted system material on macOS 26 and later, the window's own
    /// opaque background on earlier versions. On Windows, Mica where the Mac
    /// has Frosted, and opaque where it has Solid.
    Solid,
    /// The system material: Liquid Glass on macOS 26 and later, and the
    /// frosted sidebar material on earlier versions. On Windows, Acrylic
    /// where the Mac has Liquid Glass, and Mica where it has the frosted
    /// material.
    #[default]
    Glass,
}

impl SidebarMaterial {
    // Only the Mac and Windows offer a choice: elsewhere there is no system
    // material.
    #[cfg(any(target_os = "macos", target_os = "windows"))]
    pub const ALL: [SidebarMaterial; 2] = [SidebarMaterial::Solid, SidebarMaterial::Glass];

    /// Frosted or Liquid Glass where the Mac has Liquid Glass (`liquid`),
    /// where Solid is the frosted material with more of Heion's colour on it;
    /// Solid or Glass on earlier versions, where Solid is opaque.
    #[cfg(target_os = "macos")]
    pub fn label(self, liquid: bool) -> &'static str {
        match (self, liquid) {
            (SidebarMaterial::Solid, true) => tr("theme-frosted"),
            (SidebarMaterial::Glass, true) => tr("common-liquid-glass"),
            (SidebarMaterial::Solid, false) => tr("theme-solid"),
            (SidebarMaterial::Glass, false) => tr("settings-sidebar-material-glass"),
        }
    }

    /// Windows' materials in the Mac's places: Mica for Frosted and Acrylic
    /// for Liquid Glass (`liquid`); Solid and Mica otherwise, Mica being the
    /// frosted one.
    #[cfg(target_os = "windows")]
    pub fn label(self, liquid: bool) -> &'static str {
        match (self, liquid) {
            (SidebarMaterial::Solid, true) => tr("settings-sidebar-material-mica"),
            (SidebarMaterial::Glass, true) => tr("settings-sidebar-material-acrylic"),
            (SidebarMaterial::Solid, false) => tr("theme-solid"),
            (SidebarMaterial::Glass, false) => tr("settings-sidebar-material-mica"),
        }
    }

    #[cfg(target_os = "macos")]
    pub fn note(self, liquid: bool) -> &'static str {
        match (self, liquid) {
            (SidebarMaterial::Solid, true) => tr("settings-sidebar-material-frosted-note"),
            (SidebarMaterial::Glass, true) => tr("settings-sidebar-material-liquid-glass-note"),
            (SidebarMaterial::Solid, false) => tr("settings-sidebar-material-solid-note"),
            (SidebarMaterial::Glass, false) => tr("settings-sidebar-material-glass-note"),
        }
    }

    #[cfg(target_os = "windows")]
    pub fn note(self, liquid: bool) -> &'static str {
        match (self, liquid) {
            (SidebarMaterial::Solid, true) | (SidebarMaterial::Glass, false) => {
                tr("settings-sidebar-material-mica-note")
            },
            (SidebarMaterial::Glass, true) => tr("settings-sidebar-material-acrylic-note"),
            (SidebarMaterial::Solid, false) => tr("settings-sidebar-material-solid-note"),
        }
    }

    /// What can actually show through a matching page on this machine.
    pub fn material(self, native: bool, liquid: bool) -> Translucency {
        match (native, liquid, self) {
            (false, _, _) | (true, false, Self::Solid) => Translucency::Solid,
            (true, true, Self::Glass) => Translucency::LiquidGlass,
            _ => Translucency::Frosted,
        }
    }

    pub fn is_glass(self) -> bool {
        self == SidebarMaterial::Glass
    }
}

/// Where the sidebar lives.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Layout {
    /// The sidebar is docked alongside the page.
    #[serde(alias = "Bar")]
    Sidebar,
    /// The sidebar is revealed from the edge.
    FullPage,
}

impl Layout {
    pub const ALL: [Layout; 2] = [Layout::Sidebar, Layout::FullPage];

    pub fn label(self) -> &'static str {
        match self {
            Layout::Sidebar => tr("common-sidebar"),
            Layout::FullPage => tr("options-full-page"),
        }
    }

    pub fn is_sidebar(self) -> bool {
        self == Layout::Sidebar
    }

    pub fn toggled(self) -> Layout {
        match self {
            Layout::Sidebar => Layout::FullPage,
            Layout::FullPage => Layout::Sidebar,
        }
    }
}

/// A shortcut in the row of icons at the foot of the sidebar.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SidebarTool {
    History,
    Downloads,
    Settings,
    NewTab,
    NewSpace,
    NewFolder,
    ReopenClosedTab,
    Notifications,
    Updates,
    CustomizeLayout,
}

impl SidebarTool {
    /// Every shortcut there is, in the order the add menu offers them.
    pub const ALL: [SidebarTool; 10] = [
        SidebarTool::History,
        SidebarTool::Downloads,
        SidebarTool::Settings,
        SidebarTool::NewTab,
        SidebarTool::NewSpace,
        SidebarTool::NewFolder,
        SidebarTool::ReopenClosedTab,
        SidebarTool::Notifications,
        SidebarTool::Updates,
        SidebarTool::CustomizeLayout,
    ];

    /// What a new install shows.
    pub const DEFAULT: [SidebarTool; 3] = [
        SidebarTool::History,
        SidebarTool::Downloads,
        SidebarTool::Settings,
    ];

    pub fn label(self) -> &'static str {
        tr(match self {
            SidebarTool::History => "common-history",
            SidebarTool::Downloads => "common-downloads",
            SidebarTool::Settings => "common-settings",
            SidebarTool::NewTab => "sidebar-tool-new-tab",
            SidebarTool::NewSpace => "sidebar-tool-new-space",
            SidebarTool::NewFolder => "sidebar-tool-new-folder",
            SidebarTool::ReopenClosedTab => "sidebar-tool-reopen-closed-tab",
            SidebarTool::Notifications => "sidebar-tool-notifications",
            SidebarTool::Updates => "sidebar-tool-updates",
            SidebarTool::CustomizeLayout => "layout-customize",
        })
    }
}

/// Keep each shortcut once, in the order given.
pub fn normalise_sidebar_tools(tools: &mut Vec<SidebarTool>) {
    let mut seen = Vec::new();
    tools.retain(|tool| {
        let fresh = !seen.contains(tool);
        seen.push(*tool);
        fresh
    });
}

/// What a freshly opened tab shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum NewTabPage {
    /// The internal heion://newtab page.
    #[serde(alias = "Blank")]
    #[serde(alias = "ZervoPage")]
    HeionPage,
    Homepage,
}

/// Background treatment of the heion://newtab page.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum NewTabBackground {
    /// A fjord at dusk, and in the morning under the light theme.
    Fjord,
    /// A planet's edge with an aurora over it.
    Horizon,
    /// Points of light that rise and fall like hills.
    Wave,
    /// Follow the window, including subsequent changes in Appearance.
    #[serde(alias = "LiquidGlass")]
    Window,
    /// Read once by migrate() to carry the old Mac backdrop choice forward.
    #[serde(rename = "Frosted", alias = "Plain", skip_serializing)]
    LegacyFrosted,
    Aurora,
    Tidelight,
    Afterglow,
    CustomImage,
    #[cfg(target_os = "macos")]
    Aerial,
    #[serde(other)]
    Grid,
}

impl NewTabBackground {
    /// The ones that move.
    pub const MOVING: [Self; 6] = [
        Self::Fjord,
        Self::Horizon,
        Self::Wave,
        Self::Aurora,
        Self::Tidelight,
        Self::Afterglow,
    ];

    pub const STILL: [Self; 2] = [Self::Grid, Self::Window];

    pub fn animated(self) -> bool {
        matches!(self, Self::Aurora | Self::Tidelight | Self::Afterglow)
    }

    /// Whether it is a picture, which words on it have to be kept apart from.
    /// The ones Heion paints are pale by day, and take dark ink like any page.
    pub fn pictured(self, dark: bool) -> bool {
        #[cfg(target_os = "macos")]
        if self == Self::Aerial {
            return true;
        }
        self == Self::CustomImage || (dark && self.animated())
    }

    /// The moving scene behind the page, for the backgrounds that are one.
    pub fn scene(self) -> Option<crate::scene::Scene> {
        match self {
            Self::Fjord => Some(crate::scene::Scene::Fjord),
            Self::Horizon => Some(crate::scene::Scene::Horizon),
            Self::Wave => Some(crate::scene::Scene::Wave),
            _ => None,
        }
    }

    pub fn uses_window_backdrop(self) -> bool {
        matches!(self, Self::Window | Self::LegacyFrosted)
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Fjord => tr("newtab-wallpaper-fjord"),
            Self::Horizon => tr("newtab-wallpaper-horizon"),
            Self::Wave => tr("newtab-wallpaper-wave"),
            Self::Grid => tr("options-grid"),
            Self::Window | Self::LegacyFrosted => tr("newtab-match-window"),
            Self::Aurora => tr("newtab-wallpaper-aurora"),
            Self::Tidelight => tr("newtab-wallpaper-tidelight"),
            Self::Afterglow => tr("newtab-wallpaper-afterglow"),
            #[cfg(target_os = "macos")]
            Self::Aerial => tr("aerial-title"),
            Self::CustomImage => tr("newtab-wallpaper-photo"),
        }
    }

    /// Only a matching page shares the window material. Pictures and scenes
    /// retain their own legibility treatment independently of the sidebar.
    pub fn material(self, window: Translucency, reduce_transparency: bool) -> Translucency {
        if reduce_transparency {
            Translucency::Solid
        } else if self.uses_window_backdrop() {
            window
        } else {
            Translucency::LiquidGlass
        }
    }
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// BCP 47 locale code. An empty value follows the OS language.
    pub language: String,
    pub theme: ThemeMode,
    pub accent: AccentColor,
    pub homepage: String,
    pub search_engine: SearchEngine,
    pub new_tab_page: NewTabPage,
    pub new_tab_background: NewTabBackground,
    #[cfg(target_os = "macos")]
    #[serde(skip_serializing_if = "String::is_empty")]
    pub aerial_id: String,
    pub new_tab_animate_background: bool,
    pub new_tab_show_widgets: bool,
    #[serde(rename = "new_tab_grid_widgets")]
    pub new_tab_widgets: Vec<crate::newtab_widgets::Widget>,
    pub new_tab_custom_widgets: Vec<crate::newtab_custom::CustomWidget>,
    #[serde(rename = "new_tab_widgets", skip_serializing)]
    legacy_new_tab_widgets: Option<Vec<crate::newtab_widgets::Widget>>,
    /// Show tab close buttons always, instead of only on hover.
    pub always_show_tab_close: bool,
    /// Resting the pointer on a tab shows a card with its page.
    pub tab_previews: bool,
    /// Put background tabs to sleep once they have gone this many minutes
    /// without being looked at. Zero never does.
    pub suspend_tabs_after: u32,
    pub show_forward_button: bool,
    pub show_reload_button: bool,
    /// Show global favourites in the sidebar.
    pub show_essentials: bool,
    pub show_pinned_section: bool,
    pub show_tab_favicons: bool,
    pub show_open_tabs: bool,
    pub show_sidebar_tools: bool,
    /// The shortcuts at the foot of the sidebar, in the order shown.
    pub sidebar_tools: Vec<SidebarTool>,
    /// Which [`DEFAULTS_REVISION`] these settings were last brought up to.
    /// Missing from a file saved before there was one, which reads as zero.
    #[serde(default)]
    pub defaults_revision: u32,
    /// Show tab counts next to workspace names.
    pub show_tab_counts: bool,
    /// Denser sidebar rows.
    pub compact_sidebar: bool,
    /// Where the chrome lives. Persisted, unlike the session-scoped flag it
    /// replaced: first run asks for it, so it has to outlive first run.
    pub layout: Layout,
    /// The window material, also used by Match window on New Tab.
    pub sidebar_material: SidebarMaterial,
    /// Whether the setup has been through once.
    ///
    /// Defaults to *true*, which reads backwards until you see what asks the
    /// question. A settings file that exists is a profile somebody has already
    /// configured, and showing them a setup wizard because a new field
    /// appeared in an update would be the update interrogating them. Only a
    /// profile with no settings file at all is a first run, and `load` is what
    /// knows that.
    pub seen_setup: bool,
    /// What the first workspace is called, and which of `WORKSPACE_COLORS` it
    /// takes.
    ///
    /// Workspaces themselves are session state: `BrowserState` builds one at
    /// startup and nothing writes it out. Asking somebody to name their first
    /// space and then forgetting it on the next launch would be worse than not
    /// asking, so the answer lives here and is applied to workspace zero when
    /// the browser starts.
    pub first_space: String,
    pub space_colour: usize,
    /// Sidebar width in points, remembered across restarts when resized.
    pub sidebar_width: f32,
    /// Show favourites as tiles rather than a list — shorter, and it copes
    /// with a lot of them.
    pub favourites_grid: bool,
    /// Present as plain Firefox rather than as Servo. Servo's own user agent
    /// already claims Firefox 140, but keeps a `Servo/x.y` token and omits the
    /// `Gecko/20100101` one, and enough sites match on those to matter.
    pub user_agent_compat: bool,
    /// Start Servo's DevTools server, on this computer only, so Firefox's
    /// `about:debugging` can inspect Heion's pages. Read at launch.
    #[serde(default)]
    pub developer_tools: bool,
    /// In Quiet Mode, put the article's key points at its top, written by
    /// the Mac's own model. Only where Apple Intelligence is on.
    pub quiet_summary: bool,
    /// Save files without asking where.
    pub downloads_auto: bool,
    /// Where downloads go, when somebody chose a folder other than the
    /// system's Downloads folder.
    pub downloads_folder: Option<std::path::PathBuf>,
    /// Accent-tinted outline around the web content card.
    pub content_border: bool,
    /// A soft shadow around the content card.
    ///
    /// Off by default. The card fills nearly the whole window, so its shadow
    /// falls on the few points of chrome around it and reads as a dark seam
    /// tracing the edge rather than as depth — but that depends on how big the
    /// window is and what is behind it, so it is a choice rather than a rule.
    pub content_shadow: bool,
    /// Shadow spread as a multiple of its standard size.
    pub content_shadow_amount: f32,
    /// Everything about how Heion is built: which preset, where the seam
    /// falls, what a surface is made of, how it moves, how far the accent
    /// reaches. See [`crate::theme::Appearance`].
    ///
    /// The Solid/Frosted switch lives inside it — one setting for the whole
    /// application rather than one per group of things — and it is honoured by
    /// every arrangement, including the ones that ship opaque.
    pub appearance: crate::theme::Appearance,
    /// Where the Solid/Frosted switch used to live, on its own.
    ///
    /// Read once at load and folded into `appearance`, so a settings file
    /// written before every value moved into one arrangement does not quietly
    /// lose the reader's choice. Never written back out.
    #[serde(rename = "translucency", skip_serializing)]
    pub legacy_translucency: Option<crate::theme::Translucency>,
    /// Opacity of the chrome's card surfaces — the address pill, tab rows,
    /// settings sections, New Tab widgets — 0.0..=1.0. Independent of
    /// the chrome's own opacity, and unlike it this one reaches zero: at zero the
    /// cards are gone and only their text and icons remain. Surfaces that
    /// float over a web page or a photograph ignore it, because a modal you
    /// cannot see is a fault rather than a look.
    /// Trackpad swipes bound to chrome actions.
    pub gestures: crate::gestures::Gestures,
    /// Glide the page to its next position on each notch of a mouse wheel,
    /// rather than jump there. A trackpad scrolls smoothly on its own.
    pub smooth_scrolling: bool,
}

/// How much of the accent goes into the chrome, for a base that takes any:
/// the same for everyone, now that the base is what decides.
const ACCENT_STRENGTH: f32 = 0.2;

/// Bumped when a new default ought to reach settings saved before it.
const DEFAULTS_REVISION: u32 = 2;

fn sidebar_default_appearance() -> crate::theme::Appearance {
    use crate::theme::{Appearance, Preset, Seam, Spine};

    let native = cfg!(target_os = "macos");
    let preset = if native {
        Preset::LiquidGlass
    } else {
        Preset::Flat
    };
    Appearance {
        preset: native.then_some(preset),
        seam: Seam::Card,
        gap: if cfg!(target_os = "windows") {
            WINDOWS_CARD_GAP
        } else {
            9.0
        },
        candy: ACCENT_STRENGTH,
        // The grey Heion has always opened on. A base is a choice on the
        // Appearance page, not something a new install should spring on
        // anyone.
        base: crate::theme::Base::Neutral,
        // Each Space tints the chrome its own colour, so changing Space is
        // seen as well as read.
        workspace_accent: true,
        spine: Spine::Nothing,
        ..preset.appearance()
    }
}

#[cfg(any(target_os = "macos", target_os = "windows"))]
fn use_native_material(appearance: &mut crate::theme::Appearance) {
    use crate::theme::{Appearance, Preset, Seam};

    *appearance = Appearance {
        seam: if appearance.seam.closes_gap() {
            Seam::EdgeToEdge
        } else {
            Seam::Card
        },
        gap: appearance.gap,
        motion: appearance.motion,
        pill_progress: appearance.pill_progress,
        candy: ACCENT_STRENGTH,
        // The reader's own base, not Liquid Glass's: this runs on every
        // launch, and a choice made on the Appearance page has to survive it.
        base: appearance.base,
        workspace_accent: appearance.workspace_accent,
        spine: appearance.spine,
        ..Preset::LiquidGlass.appearance()
    };
}

/// Linux and Windows share the Heion that ships: the Appearance page there
/// offers only the frame, base, accent and motion, so whatever an older page
/// set beyond those (a preset, the material, edge or another frame)
/// goes back to what a new install has, and every install looks the same.
#[cfg(not(target_os = "macos"))]
fn use_shipped_material(appearance: &mut crate::theme::Appearance) {
    use crate::theme::Seam;

    *appearance = crate::theme::Appearance {
        seam: if appearance.seam.closes_gap() {
            Seam::EdgeToEdge
        } else {
            Seam::Card
        },
        gap: appearance.gap,
        motion: appearance.motion,
        pill_progress: appearance.pill_progress,
        base: appearance.base,
        workspace_accent: appearance.workspace_accent,
        spine: appearance.spine,
        ..sidebar_default_appearance()
    };
}

/// The card's gap on Windows, which has no slider for it: Windows 11's own
/// spacing between surfaces. The card's top sits under the window's top row
/// instead (`ui::card_top`).
const WINDOWS_CARD_GAP: f32 = 8.0;

/// The material this platform always draws with: Liquid Glass on the Mac,
/// and on Windows when the window has a system backdrop (Mica or Acrylic)
/// behind it, which then stands in for the Mac's; Heion's shipped one
/// elsewhere.
fn use_platform_material(appearance: &mut crate::theme::Appearance) {
    #[cfg(target_os = "macos")]
    use_native_material(appearance);
    #[cfg(target_os = "windows")]
    {
        if crate::windows_backdrop::requested() {
            use_native_material(appearance);
        } else {
            use_shipped_material(appearance);
        }
        appearance.gap = WINDOWS_CARD_GAP;
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    use_shipped_material(appearance);
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            language: String::new(),
            theme: ThemeMode::Auto,
            accent: AccentColor::Custom(90, 165, 210),
            homepage: "https://servo.org".to_owned(),
            search_engine: SearchEngine::DuckDuckGo,
            new_tab_page: NewTabPage::HeionPage,
            new_tab_background: NewTabBackground::Fjord,
            #[cfg(target_os = "macos")]
            aerial_id: String::new(),
            new_tab_animate_background: true,
            new_tab_show_widgets: true,
            new_tab_widgets: crate::newtab_widgets::defaults(),
            new_tab_custom_widgets: Vec::new(),
            legacy_new_tab_widgets: None,
            always_show_tab_close: false,
            tab_previews: true,
            suspend_tabs_after: 0,
            show_forward_button: true,
            show_reload_button: true,
            show_essentials: true,
            show_pinned_section: true,
            show_tab_favicons: true,
            show_open_tabs: true,
            show_sidebar_tools: true,
            sidebar_tools: SidebarTool::DEFAULT.to_vec(),
            defaults_revision: DEFAULTS_REVISION,
            show_tab_counts: true,
            compact_sidebar: false,
            layout: Layout::Sidebar,
            sidebar_material: SidebarMaterial::Glass,
            seen_setup: true,
            first_space: String::new(),
            space_colour: 1,
            sidebar_width: crate::ui::SIDEBAR_DEFAULT_WIDTH,
            favourites_grid: false,
            user_agent_compat: true,
            developer_tools: false,
            quiet_summary: true,
            downloads_auto: true,
            downloads_folder: None,
            content_border: true,
            content_shadow: false,
            content_shadow_amount: 1.0,
            appearance: sidebar_default_appearance(),
            legacy_translucency: None,
            gestures: crate::gestures::Gestures::default(),
            smooth_scrolling: true,
        }
    }
}

impl Settings {
    fn new_install() -> Self {
        #[cfg(target_os = "macos")]
        {
            serde_json::from_str(include_str!("../assets/default-settings.json"))
                .expect("the bundled macOS defaults must be valid")
        }
        #[cfg(not(target_os = "macos"))]
        {
            Self {
                seen_setup: false,
                // A new tab opens on the landscape alone. The cards are a
                // switch away in the page's own menu.
                new_tab_show_widgets: false,
                ..Self::default()
            }
        }
    }

    pub fn reset_sidebar_sections(&mut self) {
        self.show_essentials = true;
        self.show_pinned_section = true;
        self.show_open_tabs = true;
        self.show_sidebar_tools = true;
    }
}

/// Where the profile in use keeps its own files. Servo is pointed here too,
/// for its cookie jar, auth cache, HSTS list and site storage.
pub fn data_dir() -> Option<PathBuf> {
    crate::profiles::dir(crate::profiles::active())
}

/// Where Servo keeps what it can always fetch again for the profile in use,
/// such as its HTTP disk cache. It is in the system's caches folder, so a
/// backup leaves it out.
pub fn cache_dir() -> Option<PathBuf> {
    crate::profiles::cache_dir(crate::profiles::active())
}

fn settings_path() -> Option<PathBuf> {
    Some(data_dir()?.join("settings.json"))
}

/// Move the profile saved before the rename into Heion's own folder.
///
/// Releases up to 0.1.3 kept everything under a `Zervo` folder in the
/// platform's config directory. The first launch after the rename moves that
/// folder in one step, cookies and site data included, so nothing has to be
/// copied and an interrupted move leaves one complete profile behind. Call this
/// before anything opens a file in [`data_dir`], the engine included.
pub fn adopt_legacy_profile() {
    if cfg!(feature = "local-widget-test") || crate::profiles::active() != crate::profiles::DEFAULT
    {
        return;
    }
    let (Some(current), Some(config)) = (data_dir(), dirs::config_dir()) else {
        return;
    };
    let legacy = config.join("Zervo");
    if current.exists() || !legacy.is_dir() {
        return;
    }
    if let Err(error) = std::fs::rename(&legacy, &current) {
        log::warn!(
            "could not move the profile from {} to {}: {error}",
            legacy.display(),
            current.display()
        );
    }
}

/// Move site storage to where the engine now looks for it.
///
/// Servo used to keep IndexedDB and other client storage in
/// `clientstorage/default_v1`, and now keeps the same files in
/// `client-storage-v1`. Moving the folder keeps what sites stored across the
/// update. Call this before the engine starts.
pub fn adopt_moved_client_storage() {
    if let Some(profile) = data_dir() {
        move_client_storage(&profile);
    }
}

fn move_client_storage(profile: &std::path::Path) {
    let legacy = profile.join("clientstorage");
    let current = profile.join("client-storage-v1");
    let old = legacy.join("default_v1");
    if !current.exists()
        && old.is_dir()
        && let Err(error) = std::fs::rename(&old, &current)
    {
        log::warn!(
            "could not move site storage from {} to {}: {error}",
            old.display(),
            current.display()
        );
        return;
    }
    // What is left is only ever a private window's scratch space.
    if !old.exists() && legacy.is_dir() {
        let _ = std::fs::remove_dir_all(&legacy);
    }
}

/// The settings a new install starts with, for **Restore Default Settings**.
/// The setup has already been seen, so it is not shown again.
pub fn defaults() -> Settings {
    let mut settings = Settings::new_install();
    settings.seen_setup = true;
    migrate(&mut settings);
    use_platform_material(&mut settings.appearance);
    settings
}

pub fn load() -> Settings {
    let path = settings_path();
    let mut settings: Settings = if path.as_ref().is_some_and(|file| file.exists()) {
        crate::store::load_or_default(path)
    } else {
        let mut settings = Settings::new_install();
        if cfg!(feature = "local-widget-test") {
            settings.seen_setup = true;
            settings.homepage = "heion://newtab".to_owned();
        }
        settings
    };
    migrate(&mut settings);
    use_platform_material(&mut settings.appearance);
    settings
}

/// Update built-in presets and carry forward older translucency settings.
fn migrate(settings: &mut Settings) {
    use crate::theme::{Preset, Translucency};

    if settings.appearance.preset == Some(Preset::LiquidGlass)
        && settings.appearance.translucency == Translucency::Frosted
        && settings.appearance.blur == 0.0
    {
        settings.appearance = Preset::LiquidGlass.appearance();
    }

    if settings.new_tab_background == NewTabBackground::LegacyFrosted {
        // Only macOS let the page override the window. Keep the more
        // opaque choice on conflict. Windows already followed Mica/Acrylic.
        if cfg!(target_os = "macos") {
            settings.sidebar_material = SidebarMaterial::Solid;
        }
        settings.new_tab_background = NewTabBackground::Window;
    }

    if settings.defaults_revision < 1 {
        // The chrome now takes each Space's colour.
        settings.appearance.workspace_accent = true;
    }
    let redesigned = settings.defaults_revision < 2;
    settings.defaults_revision = DEFAULTS_REVISION;

    normalise_sidebar_tools(&mut settings.sidebar_tools);
    if let Some(widgets) = settings.legacy_new_tab_widgets.take() {
        settings.new_tab_widgets = crate::newtab_widgets::migrate_wide_cells(widgets);
    }
    if redesigned {
        // How strong the accent is in the chrome was a slider. Whoever had it
        // all the way down wanted none, which is a base now.
        if settings.appearance.candy <= 0.0 {
            settings.appearance.base = crate::theme::Base::Basic;
        }
        // The start page has its own clock now and stands its cards along the
        // foot of the page. Cards nobody moved take their new places; an
        // arrangement somebody made stays as they made it. The dot grid was
        // the background everyone started with, so it gives way to the one
        // that came with the redesign.
        if settings.new_tab_widgets == crate::newtab_widgets::first_defaults() {
            settings.new_tab_widgets = crate::newtab_widgets::defaults();
        }
        if settings.new_tab_background == NewTabBackground::Grid {
            settings.new_tab_background = NewTabBackground::Horizon;
        }
    }
    crate::newtab_custom::normalize(&mut settings.new_tab_custom_widgets);

    let Some(translucency) = settings.legacy_translucency.take() else {
        return;
    };
    // Profiles with the legacy top-level field predate this branch's
    // material. Interpret it against the preset those profiles started with.
    if settings.appearance == sidebar_default_appearance() {
        settings.appearance = Preset::Heion.appearance();
    }
    if translucency != settings.appearance.translucency {
        settings.appearance.translucency = translucency;
        settings.appearance.customised();
    }
}

impl Settings {
    pub fn save(&self) {
        let _ = crate::store::save(settings_path(), self);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::{Preset, Translucency};

    #[test]
    fn obsolete_new_tab_background_keeps_the_rest_of_the_profile() {
        let settings: Settings = serde_json::from_value(serde_json::json!({
            "new_tab_background": "Photo",
            "search_engine": "Bing",
            "newtab_widgets": ["Clock", "Recent"]
        }))
        .unwrap();
        assert_eq!(settings.new_tab_background, NewTabBackground::Grid);
        assert_eq!(settings.search_engine, SearchEngine::Bing);
    }

    #[test]
    fn a_new_install_opens_on_the_fjord_and_nothing_over_it() {
        let mut settings = Settings::new_install();
        migrate(&mut settings);
        assert_eq!(settings.new_tab_background, NewTabBackground::Fjord);
        assert!(!settings.new_tab_show_widgets);
        // Whoever turns the cards on finds them laid out.
        assert_eq!(settings.new_tab_widgets, crate::newtab_widgets::defaults());
    }

    #[test]
    fn old_glass_tiles_follow_the_window_after_migration() {
        for background in ["Plain", "Frosted", "LiquidGlass", "Window"] {
            for material in [SidebarMaterial::Glass, SidebarMaterial::Solid] {
                let mut settings: Settings = serde_json::from_value(serde_json::json!({
                    "defaults_revision": 2,
                    "appearance": {"base": "Crisp"},
                    "sidebar_material": material,
                    "new_tab_background": background,
                }))
                .unwrap();
                migrate(&mut settings);
                use_platform_material(&mut settings.appearance);
                assert_eq!(settings.appearance.base, crate::theme::Base::Neutral);
                assert_eq!(settings.new_tab_background, NewTabBackground::Window);
                let frosted =
                    cfg!(target_os = "macos") && matches!(background, "Plain" | "Frosted");
                assert_eq!(
                    settings.sidebar_material,
                    if frosted {
                        SidebarMaterial::Solid
                    } else {
                        material
                    }
                );

                settings.sidebar_material = SidebarMaterial::Glass;
                let saved = serde_json::to_value(&settings).unwrap();
                assert_eq!(saved["new_tab_background"], "Window");
                let mut reopened: Settings = serde_json::from_value(saved).unwrap();
                migrate(&mut reopened);
                assert_eq!(reopened.sidebar_material, SidebarMaterial::Glass);
            }
        }
    }

    #[test]
    fn only_a_matching_backdrop_tracks_the_window() {
        use Translucency::{Frosted, LiquidGlass, Solid};
        assert_eq!(
            NewTabBackground::STILL,
            [NewTabBackground::Grid, NewTabBackground::Window]
        );
        for (native, liquid, opaque, glass) in [
            (false, false, Solid, Solid),
            (true, false, Solid, Frosted),
            (true, true, Frosted, LiquidGlass),
        ] {
            assert_eq!(SidebarMaterial::Solid.material(native, liquid), opaque);
            assert_eq!(SidebarMaterial::Glass.material(native, liquid), glass);
            for window in [opaque, glass] {
                assert_eq!(NewTabBackground::Window.material(window, false), window);
                assert_eq!(NewTabBackground::Window.material(window, true), Solid);
                for scene in NewTabBackground::MOVING
                    .into_iter()
                    .chain([NewTabBackground::Grid, NewTabBackground::CustomImage])
                {
                    assert_eq!(scene.material(window, false), LiquidGlass);
                    assert_eq!(scene.material(window, true), Solid);
                }
            }
        }
    }

    #[test]
    fn a_profile_keeps_the_start_page_it_was_saved_with() {
        for background in NewTabBackground::MOVING {
            let mut settings: Settings = serde_json::from_value(serde_json::json!({
                "defaults_revision": DEFAULTS_REVISION,
                "new_tab_background": background,
            }))
            .unwrap();
            migrate(&mut settings);
            assert_eq!(settings.new_tab_background, background);
            assert!(settings.new_tab_show_widgets, "its cards were showing");
        }
    }

    #[test]
    fn the_new_start_page_leaves_an_arrangement_somebody_made() {
        let mut untouched = Settings {
            defaults_revision: 1,
            new_tab_background: NewTabBackground::Grid,
            new_tab_widgets: crate::newtab_widgets::first_defaults(),
            ..Settings::default()
        };
        migrate(&mut untouched);
        assert_eq!(untouched.new_tab_background, NewTabBackground::Horizon);
        assert_eq!(untouched.new_tab_widgets, crate::newtab_widgets::defaults());

        let mut moved = crate::newtab_widgets::first_defaults();
        moved.pop();
        let mut own = Settings {
            defaults_revision: 1,
            new_tab_background: NewTabBackground::Tidelight,
            new_tab_widgets: moved.clone(),
            ..Settings::default()
        };
        migrate(&mut own);
        assert_eq!(own.new_tab_background, NewTabBackground::Tidelight);
        assert_eq!(own.new_tab_widgets, moved);

        // Once brought up to date, the dot grid is a choice like any other.
        own.new_tab_background = NewTabBackground::Grid;
        migrate(&mut own);
        assert_eq!(own.new_tab_background, NewTabBackground::Grid);
    }

    #[test]
    fn an_old_translucency_choice_is_carried_across() {
        for (chose, expected, custom) in [
            (Translucency::Solid, Translucency::Solid, true),
            // Already what the default arrangement uses, so it is not a
            // deviation from the preset and must not relabel it "Custom".
            (Translucency::Frosted, Translucency::Frosted, false),
        ] {
            let old =
                format!(r#"{{"theme":"Auto","accent":"Lavender","translucency":"{chose:?}"}}"#);
            let mut settings: Settings =
                serde_json::from_str(&old).expect("an old settings file still parses");
            assert_eq!(settings.legacy_translucency, Some(chose));
            migrate(&mut settings);
            assert_eq!(settings.appearance.translucency, expected);
            assert_eq!(settings.legacy_translucency, None, "read once, then gone");
            assert_eq!(
                settings.appearance.preset.is_none(),
                custom,
                "{chose:?}: whether this counts as the reader's own arrangement"
            );
        }
    }

    #[test]
    fn only_the_builtin_legacy_glass_preset_migrates() {
        for (preset, expected) in [
            (r#""LiquidGlass""#, Translucency::LiquidGlass),
            ("null", Translucency::Frosted),
        ] {
            let old = format!(
                r#"{{"appearance":{{"preset":{preset},"translucency":"Frosted","blur":0}}}}"#
            );
            let mut settings: Settings =
                serde_json::from_str(&old).expect("legacy glass settings parse");
            migrate(&mut settings);
            assert_eq!(settings.appearance.translucency, expected);
            assert_eq!(
                settings.appearance.blur,
                if expected == Translucency::LiquidGlass {
                    Preset::LiquidGlass.appearance().blur
                } else {
                    0.0
                }
            );
        }
    }

    /// And it is never written back out, or the next version would keep
    /// migrating a value that has already moved.
    #[test]
    fn the_old_field_is_not_written_back() {
        let written: serde_json::Value =
            serde_json::to_value(Settings::default()).expect("settings serialise");
        let top = written.as_object().expect("settings are an object");
        assert!(
            !top.contains_key("translucency"),
            "the old top-level field came back"
        );
        // It lives one level down now, which is the whole point of the move.
        assert!(top["appearance"]["translucency"].is_string());
    }

    #[test]
    fn the_sidebar_uses_the_platform_material_by_default() {
        let appearance = Settings::default().appearance;
        assert_eq!(appearance.seam, crate::theme::Seam::Card);
        assert_eq!(
            appearance.translucency,
            if cfg!(target_os = "macos") {
                Translucency::LiquidGlass
            } else {
                Translucency::Solid
            }
        );
        assert!(Preset::ALL.contains(&Preset::Heion));
    }

    #[test]
    fn site_storage_moves_to_the_engines_new_folder() {
        let profile = tempfile::tempdir().expect("a temporary profile");
        let old = profile.path().join("clientstorage").join("default_v1");
        std::fs::create_dir_all(&old).unwrap();
        std::fs::write(old.join("reg.sqlite"), b"sites").unwrap();
        std::fs::create_dir_all(profile.path().join("clientstorage").join("temporary")).unwrap();

        move_client_storage(profile.path());
        let moved = profile.path().join("client-storage-v1").join("reg.sqlite");
        assert_eq!(std::fs::read(moved).unwrap(), b"sites");
        assert!(!profile.path().join("clientstorage").exists());

        // Once moved, a second launch leaves it alone.
        move_client_storage(profile.path());
        assert!(
            profile
                .path()
                .join("client-storage-v1")
                .join("reg.sqlite")
                .exists()
        );
    }

    #[test]
    fn site_storage_already_moved_is_not_replaced() {
        let profile = tempfile::tempdir().expect("a temporary profile");
        let old = profile.path().join("clientstorage").join("default_v1");
        let current = profile.path().join("client-storage-v1");
        std::fs::create_dir_all(&old).unwrap();
        std::fs::create_dir_all(&current).unwrap();
        std::fs::write(old.join("reg.sqlite"), b"old").unwrap();
        std::fs::write(current.join("reg.sqlite"), b"new").unwrap();

        move_client_storage(profile.path());
        assert_eq!(std::fs::read(current.join("reg.sqlite")).unwrap(), b"new");
        assert!(
            old.join("reg.sqlite").exists(),
            "nothing is deleted that was not moved"
        );
    }

    #[test]
    fn default_accent_is_light_blue_at_a_fifth_following_the_space() {
        let settings = Settings::default();
        assert_eq!(settings.accent, AccentColor::Custom(90, 165, 210));
        assert_eq!(
            crate::theme::workspace_color(settings.space_colour),
            egui::Color32::from_rgb(90, 165, 210)
        );
        assert_eq!(settings.appearance.candy, 0.2);
        assert!(settings.appearance.workspace_accent);
    }

    #[test]
    fn older_settings_take_the_space_colour_once() {
        let mut settings: Settings = serde_json::from_value(serde_json::json!({
            "appearance": {"workspace_accent": false},
        }))
        .unwrap();
        migrate(&mut settings);
        assert!(settings.appearance.workspace_accent);

        // Turned off again afterwards, it stays off.
        settings.appearance.workspace_accent = false;
        migrate(&mut settings);
        assert!(!settings.appearance.workspace_accent);
    }

    #[test]
    fn the_base_takes_over_from_the_accent_strength() {
        use crate::theme::Base;
        for (saved, base) in [
            (0.0, Base::Basic),
            (0.05, Base::Neutral),
            (0.4, Base::Neutral),
        ] {
            let mut settings: Settings = serde_json::from_value(serde_json::json!({
                "defaults_revision": 1,
                "appearance": {"candy": saved},
            }))
            .unwrap();
            migrate(&mut settings);
            use_platform_material(&mut settings.appearance);
            assert_eq!(settings.appearance.base, base, "{saved}");
            assert_eq!(settings.appearance.candy, ACCENT_STRENGTH);

            // Chosen again afterwards, the base is the reader's.
            let other = if base == Base::Basic {
                Base::Neutral
            } else {
                Base::Basic
            };
            settings.appearance.base = other;
            migrate(&mut settings);
            use_platform_material(&mut settings.appearance);
            assert_eq!(settings.appearance.base, other);
        }
    }

    #[test]
    fn legacy_icon_and_glow_settings_are_ignored() {
        let settings: Settings = serde_json::from_value(serde_json::json!({
            "accent": "Teal",
            "appearance": {"candy": 0.2, "workspace_accent": true},
            "app_icon": "Transparent",
            "top_glow": 0.8,
            "content_halo": true,
            "content_halo_tint": "Chrome",
            "content_halo_amount": 1.2,
            "content_border": false,
            "content_shadow": true,
            "content_shadow_amount": 1.5,
        }))
        .unwrap();
        assert_eq!(settings.accent, AccentColor::Teal);
        assert_eq!(settings.appearance.candy, 0.2);
        assert!(settings.appearance.workspace_accent);
        assert!(!settings.content_border);
        assert!(settings.content_shadow);
        assert_eq!(settings.content_shadow_amount, 1.5);

        let written = serde_json::to_value(settings).unwrap();
        for key in [
            "app_icon",
            "top_glow",
            "content_halo",
            "content_halo_tint",
            "content_halo_amount",
            "corners",
        ] {
            assert!(written.get(key).is_none());
        }
    }

    #[cfg(not(target_os = "macos"))]
    #[test]
    fn an_older_appearance_page_s_choices_give_way_to_the_shipped_heion() {
        let mut appearance = Preset::LiquidGlass.appearance();
        appearance.seam = crate::theme::Seam::OneSurface;
        appearance.gap = 11.0;
        appearance.workspace_accent = false;
        use_shipped_material(&mut appearance);
        let shipped = sidebar_default_appearance();
        assert_eq!(appearance.preset, shipped.preset);
        assert_eq!(appearance.translucency, shipped.translucency);
        assert_eq!(appearance.edge, shipped.edge);
        assert_eq!(appearance.seam, crate::theme::Seam::EdgeToEdge);
        assert_eq!(appearance.gap, 11.0);
        assert!(!appearance.workspace_accent);

        appearance.seam = crate::theme::Seam::Frosted;
        use_shipped_material(&mut appearance);
        assert_eq!(appearance.seam, crate::theme::Seam::Card);

        let mut fresh = shipped;
        use_shipped_material(&mut fresh);
        assert_eq!(fresh, shipped);
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn native_material_applies_to_existing_appearances() {
        let mut appearance = Preset::Flat.appearance();
        appearance.seam = crate::theme::Seam::OneSurface;
        appearance.gap = 11.0;
        appearance.workspace_accent = true;
        use_native_material(&mut appearance);
        assert_eq!(appearance.translucency, Translucency::LiquidGlass);
        assert_eq!(appearance.seam, crate::theme::Seam::EdgeToEdge);
        assert_eq!(appearance.gap, 11.0);
        assert!(appearance.workspace_accent);
    }

    #[test]
    fn legacy_bar_profiles_use_sidebar_and_drop_the_widget_shelf() {
        let mut settings: Settings = serde_json::from_str(r#"{
            "layout": "Bar",
            "sidebar_width": 280.0,
            "appearance": { "shelf": "Bar", "liquid": true, "align_nav": false },
            "navbar_widgets": [
                { "kind": "Clock", "size": { "w": { "Cells": 2 }, "h": { "Cells": 1 } }, "col": 1 },
                { "kind": "Transport", "size": { "w": { "Cells": 1 }, "h": { "Cells": 1 } }, "col": 0 }
            ]
        }"#).unwrap();
        migrate(&mut settings);
        assert_eq!(settings.layout, Layout::Sidebar);
        assert_eq!(settings.sidebar_width, 280.0);
        let written = serde_json::to_value(settings).unwrap();
        assert!(written.get("navbar_widgets").is_none());
        assert!(written["appearance"].get("shelf").is_none());
        assert!(written["appearance"].get("liquid").is_none());
        assert!(written["appearance"].get("align_nav").is_none());
    }

    #[test]
    fn sidebar_layout_keeps_legacy_visibility() {
        let mut settings: Settings = serde_json::from_str(
            r#"{"show_essentials":false,"sidebar_sections":["Pinned","Pinned","Tabs"]}"#,
        )
        .unwrap();
        migrate(&mut settings);
        assert!(!settings.show_essentials);
        settings.reset_sidebar_sections();
        assert!(settings.show_essentials);
    }
}

#[cfg(test)]
mod first_run_tests {
    use super::*;

    #[cfg(target_os = "macos")]
    #[test]
    fn macos_install_starts_with_the_bundled_preferences() {
        let mut settings = Settings::new_install();
        migrate(&mut settings);
        use_native_material(&mut settings.appearance);
        // The setup is deliberately the one piece of state not copied from
        // the maintainer's profile. A new person still gets the first-run
        // tour, while every choice they make starts from this same profile.
        assert!(!settings.seen_setup);
        assert!(settings.downloads_auto);
        assert_eq!(settings.search_engine, SearchEngine::Google);
        assert_eq!(settings.appearance.spine, crate::theme::Spine::Favicons);
        assert_eq!(settings.appearance.candy, 0.2);
        assert!(settings.appearance.workspace_accent);
        assert!(!settings.show_pinned_section);
        assert!(settings.show_tab_favicons);
    }

    /// An update that adds a field must not turn into an interrogation.
    ///
    /// `seen_setup` defaults to true precisely so that a settings file which
    /// predates the setup — every existing profile — is left alone. Only the
    /// absence of a file is a first run, and that is decided in `load` rather
    /// than by the default.
    #[test]
    fn an_existing_profile_is_not_a_first_run() {
        let old = r#"{"theme":"Auto","accent":"Lavender"}"#;
        let settings: Settings = serde_json::from_str(old).expect("an old file still parses");
        assert!(
            settings.seen_setup,
            "a profile that predates the setup would be shown it"
        );
    }

    /// And the answers it collects are ones that survive being closed. The
    /// space name in particular: workspaces are session state, so if this were
    /// not persisted the wizard would ask for a name and forget it.
    #[test]
    fn the_setup_writes_only_fields_that_persist() {
        let written: serde_json::Value =
            serde_json::to_value(Settings::default()).expect("settings serialise");
        let top = written.as_object().expect("settings are an object");
        for key in [
            "appearance",
            "layout",
            "first_space",
            "space_colour",
            "seen_setup",
        ] {
            assert!(top.contains_key(key), "{key} is not written out");
        }
    }
}
