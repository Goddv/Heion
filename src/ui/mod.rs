//! Window chrome, the workspace sidebar and Heion's built-in pages.
//! UI emits actions. The host routes input to the same content rectangle
//! used to size and composite the active webview.

use crate::l10n::text as tr;
use crate::overlay_glass::ComboBoxGlassExt;
use std::collections::HashMap;

use egui::emath::GuiRounding as _;
use egui::epaint::Mesh;
use egui::{
    Align2, Color32, CornerRadius, CursorIcon, FontId, Frame, Id, Key, Margin, Panel, Rect,
    RichText, Sense, Shape, Stroke, StrokeKind, TextEdit, TextureHandle, Ui, pos2, vec2,
};

use crate::glass::{self, Glass};
use crate::icons::{self, Icon};
use crate::settings::{Settings, SidebarTool};
use crate::state::{BrowserState, TabId, TabKind};
use crate::theme::{self, Palette, Surface, Tier};

mod capture;
mod command;
mod frame;
mod motion;
mod settings_page;
mod setup;
mod spaces;
mod tabs_page;
pub(crate) use spaces::{animate_folder_creation, animate_workspace_switch};
mod address_pill;
mod afterglow;
pub(crate) use afterglow::chrome as paint_window_wash;
mod art;
pub(crate) mod backdrops;
mod downloads_card;
mod downloads_page;
mod extension_menu;
pub(crate) mod extension_popup;
mod favourites_card;
mod history_page;
mod notifications_ui;
pub(crate) mod permission;
mod sidebar;
mod sidebar_tools;
mod tab_preview;
mod toolbar;

pub const TAB_PREVIEW_WIDTH: f32 = 272.0;

/// The shape of a tab's picture on its hover card: height over width.
pub const TAB_PICTURE_ASPECT: f32 = 10.0 / 16.0;
mod tab_row;
mod tab_volume;
mod text;
mod updates_page;

pub(crate) use address_pill::*;
pub(crate) use art::*;
use downloads_card::*;
pub(crate) use downloads_page::*;
use favourites_card::*;
pub(crate) use history_page::*;
use notifications_ui::*;
pub(crate) use sidebar::*;
pub(crate) use sidebar_tools::*;
pub(crate) use tab_row::*;

// The chrome stays one namespace, to itself and to everything outside it:
// `ui::ellipsize`, `ui::finish_content_frame`, `ui::paint_newtab_background`
// and the rest are where they always were, whichever file they now live in.
// The globs are for this module's own use; the named re-exports are the ones
// the rest of the tree asks for by name.
use frame::*;
use settings_page::*;
pub(crate) use settings_page::{setting_destination, settings_address};
use text::*;

pub use command::{CommandBar, CommandMode};
pub use frame::{CardFrame, Corners, PANEL_REACH, finish_content_frame, window_chrome_tint};
pub(crate) use frame::{
    builtin_card, new_tab_fills_native_window, paint_builtin_page, paint_card, show_card,
};
pub use text::{
    anchored_popup, clamp_into, display_name, ellipsize, host_of, initial, normalize_url,
};

#[derive(Debug)]
pub enum UiAction {
    OpenCommand(CommandMode),
    OpenCommandFrom(Rect),
    OpenAddress(String),
    Navigate(String),
    Back,
    Forward,
    Reload,
    StopLoading,
    SelectTab(TabId),
    NewTab {
        workspace: usize,
    },
    CloseTab(TabId),
    /// Bring back the most recently closed tab.
    ReopenClosedTab,
    TogglePin(TabId),
    SetTabSound(TabId, crate::state::TabSound),
    StopCapture(TabId),
    /// The tab management page, in the active Space.
    OpenTabManager,
    /// Put a background tab to sleep.
    SuspendTab(TabId),
    /// Load a sleeping tab again without leaving the page in front.
    WakeTab(TabId),
    /// Put every background tab to sleep.
    SuspendIdleTabs,
    /// Close the later copies of pages open twice in one Space.
    CloseDuplicateTabs,
    /// Move a tab to the end of another Space's open tabs, staying here.
    SendTabToSpace {
        tab: TabId,
        workspace: usize,
    },
    /// Put the tab in a folder or at the root of the workspace.
    MoveTab {
        tab: TabId,
        workspace: usize,
        index: usize,
        folder: Option<crate::state::FolderId>,
    },
    /// Dropped one tab onto another in the same workspace.
    GroupTabs {
        onto: TabId,
        dragged: TabId,
    },
    NewFolder(Option<TabId>),
    RenameFolder(crate::state::FolderId, String),
    ToggleFolder(crate::state::FolderId),
    RemoveFolder(crate::state::FolderId),
    RenameWorkspace(usize, String),
    NewWorkspace,
    /// A private Space, in front.
    NewPrivateWorkspace,
    /// Close a private Space and all its tabs.
    ClosePrivateSpace(usize),
    RemoveWorkspace(usize),
    /// Put every setting back to what a new install starts with, keeping
    /// tabs, history, logins and site data.
    RestoreDefaultSettings,
    /// Erase every setting, tab, history entry, login and piece of site data,
    /// then reopen Heion at its first-run setup.
    EraseEverything,
    /// Make this profile the one Heion opens on, and reopen Heion on it.
    SwitchProfile(String),
    /// Show the page's article alone, or the page again.
    ToggleQuiet,
    /// Split the active tab with the web tab last in front, or end the split.
    ToggleSplit,
    /// Show this tab beside the active one.
    SplitWith(crate::state::TabId),
    /// Back to one page.
    EndSplit,
    /// Trade the panes' places.
    SwapSplit,
    /// Share a tab's page, or the active one's, from a menu under the
    /// rect: the system's on macOS, a copied link elsewhere.
    Share(Option<crate::state::TabId>, egui::Rect),
    /// Panes one above the other, or side by side.
    StackSplit(bool),
    /// Let the DevTools client waiting to connect in, or turn it away.
    AnswerDevtools(bool),
    /// Quit and open Heion again, for a setting read only at launch.
    Relaunch,
    /// Keep this list of profiles: one was added, renamed or removed.
    SaveProfiles(crate::profiles::Registry),
    /// Delete a removed profile's folders.
    EraseProfile(String),
    /// Go back to a profile's initial in place of its photo.
    RemoveProfilePhoto(String),
    /// Choose a Space's colour; `None` goes back to the automatic one.
    SetSpaceColour(usize, Option<[u8; 3]>),
    SelectWorkspace(usize),
    CycleWorkspace {
        forward: bool,
    },
    OpenSettings,
    /// Open Settings at one category.
    OpenSettingsSection(crate::state::SettingsSection),
    /// Reveal a setting using its stable message key, never its translated text.
    OpenSetting(&'static str),
    #[cfg(target_os = "macos")]
    OpenSystemAppearance,
    CustomizeChrome,
    /// Dismiss the notification with this id.
    DismissNotification(u64),
    /// Show the tab a clicked notification came from.
    ShowNotifiedTab(TabId),
    /// Open or shut the notification tray behind the bell.
    ToggleNotifications,
    /// Throw away every notification being kept.
    ClearNotifications,
    /// Fill the saved login for the page in the active tab.
    ///
    /// Only ever raised by a deliberate keypress or choice in the command
    /// bar — see `AppState::fill_saved_login`.
    FillSavedLogin,
    /// Open the find bar on the page in the active tab.
    FindInPage,
    /// Ask a secure site for its certificate, for the lock's panel. Asked
    /// once per site; the answer arrives in [`ChromeContext::certificate`].
    LookUpCertificate {
        host: String,
        port: u16,
    },
    OpenDownloads,
    /// Show the downloads folder in the file manager.
    OpenDownloadsFolder,
    /// Zoom the page in front one step, or back to actual size.
    Zoom(crate::app::ZoomStep),
    /// Zoom the page in front to this level, 1.0 being actual size.
    SetZoom(f32),
    /// Carry a finished download out of the window, to wherever it is
    /// dropped. Only the Mac does this so far.
    DragDownloadOut(crate::downloads::DownloadId),
    OpenUpdates,
    CheckForUpdates,
    ConfigureUpdates(crate::updates::Preference),
    /// Download and install the update the Linux or Windows updater found.
    InstallUpdate,
    /// Quit and start the version the Linux or Windows updater installed.
    RestartToUpdate,
    OpenHistory,
    /// Add or remove the active page from favourites.
    ToggleFavourite,
    /// Pin a site the reader picked from a list, rather than the page they
    /// happen to be on. Same favourites as the sidebar's star keeps — one
    /// list, reachable from the new tab page's chip row as well.
    /// Open one of the four pages a page that will not load lands on. The
    /// string is the whole address, query and all: what is known about the
    /// failure travels in it rather than in a field beside it.
    OpenTrouble(crate::trouble::Trouble, String),
    RemoveFavourite(String),
    RenameFavourite(String, String),
    ForgetVisit(usize),
    ClearHistory,
    ImportWallpaper,
    Backdrop(crate::pictures::Change),
    #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
    GenerateWallpaper,
    #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
    OpenWidgetComposer {
        speak: bool,
    },
    #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
    StartWidgetDictation,
    #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
    StopWidgetDictation,
    #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
    GenerateWidget,
    #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
    SaveCustomWidget,
    #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
    CloseWidgetComposer,
    ClearBrowsingData(crate::browsing_data::Selection),
    /// Read which sites keep data, for the privacy settings.
    LoadSiteData,
    /// Remove one site's cookies and storage.
    ClearSite(String),
    SavePassword,
    RemovePassword(String, String),
    /// Choose what an origin may do from now on.
    SetPermission(
        String,
        crate::site_permissions::Kind,
        crate::site_permissions::Decision,
    ),
    /// Take an origin's answer off the list, so it asks again.
    ForgetPermission(String, crate::site_permissions::Kind),
    SetBlockingEnabled(bool),
    SetBlockingException {
        host: String,
        excepted: bool,
    },
    ResetBlockingExceptions,
    ChooseExtensionFolder,
    InstallStoreExtension(String),
    SetExtensionEnabled {
        id: u64,
        enabled: bool,
    },
    SetExtensionPinned {
        id: u64,
        pinned: bool,
    },
    RemoveExtension(u64),
    /// Forget a site's offer to open links of a scheme: the scheme and the
    /// handler address.
    ForgetProtocolHandler(String, String),
    /// Tell a site this browser is something else, or `None` to follow
    /// Settings; the page loads again.
    SetSiteIdentity(String, Option<crate::site_compat::Identity>),
    /// Open a new issue about the page in front, filled in to check and send.
    ReportBrokenSite,
    ExportPasswords,
    ImportPasswords,
    ExportBookmarks,
    ImportBookmarks,
    /// Ask for a file to use as this profile's photo.
    ChooseProfilePhoto(String),
    /// Make this profile's photo with Image Playground.
    GenerateProfilePhoto(String),
    /// Ask for a folder to save downloads in.
    ChooseDownloadsFolder,
    /// Save downloads in the system's Downloads folder again.
    ResetDownloadsFolder,
    ToggleSidebar,
    CancelDownload(crate::downloads::DownloadId),
    RemoveDownload(crate::downloads::DownloadId),
    RevealDownload(crate::downloads::DownloadId),
    OpenDownload(crate::downloads::DownloadId),
    ClearDownloads,
    RestartDownload(crate::downloads::DownloadId),
    ResetLayout,
    /// Pointer started dragging empty chrome — move the OS window.
    DragWindow,
    /// Empty chrome was double-clicked, which maximises or restores a window
    /// that has no title bar of the desktop's.
    #[cfg(not(target_os = "macos"))]
    ToggleMaximize,
    /// Empty chrome was right-clicked: the desktop's window menu, there.
    #[cfg(not(target_os = "macos"))]
    WindowMenu(egui::Pos2),
    /// A setting changed: persist and re-apply (theme, etc.).
    SettingsChanged,
    ChangeLanguage,
    /// A setting changed that needs nothing re-applied — just write it out.
    PersistSettings,
}

/// AppKit surfaces positioned beneath the browser chrome.
#[derive(Default)]
pub struct NativeGlass {
    pub vibrancy_available: bool,
    pub reduce_transparency: bool,
    pub window_backdrop: bool,
    pub new_tab_backdrop: bool,
    pub sidebar: Option<Rect>,
    pub address: Option<(Rect, f32)>,
    pub sidebar_captured: bool,
    #[cfg(target_os = "macos")]
    pub unified_toolbar: bool,
}

pub struct UiOutput {
    pub actions: Vec<UiAction>,
    #[cfg(target_os = "macos")]
    pub native_glass: NativeGlass,
    /// Window-space rect of the web-content card, in logical points,
    /// snapped to the physical pixel grid so the blit and masks align.
    pub content_rect: egui::Rect,
    /// Layout size of the engine page. The moving sidebar clips this viewport.
    pub webview_size: egui::Vec2,
    /// How far the band that moves the window reaches into the page, in
    /// points. Zero under the window's top row, which is title bar enough.
    pub drag_band: f32,
    /// The surface the page is painted on.
    ///
    /// The same rectangle, except at the last step of the seam, where the
    /// chrome is a tint laid on the page and the page reaches back underneath
    /// it. What every surface frosts against is a copy of *this*, so the two
    /// have to be told apart: sampling the card's rectangle for a sidebar that
    /// is sitting outside it finds nothing at all.
    pub page_rect: egui::Rect,
    /// When true an internal page covers the content area — skip the blit.
    pub settings_open: bool,
    /// Visible portion of the revealed sidebar, including its non-widget space.
    pub sidebar_overlay: Option<Rect>,
    /// The docked or revealed sidebar, in window coordinates.
    pub sidebar_bounds: Option<Rect>,
    /// True while a page-initiated dialog or menu is up; the chrome owns the
    /// pointer over the content area for as long as it is.
    pub controls_open: bool,
    /// The saved-login list under a sign-in field, which takes the pointer
    /// over the page without taking the keyboard from it.
    pub login_offer: Option<Rect>,
}

/// Servo's DevTools server, as the chrome shows it.
#[derive(Clone, Copy, Debug, Default)]
pub struct DevtoolsView {
    /// This launch asked for the server.
    pub launched: bool,
    /// The port it listens on, once started.
    pub port: Option<u16>,
    /// It was asked for and could not start.
    pub failed: bool,
    /// A client is waiting to be let in.
    pub asking: bool,
}

pub struct ChromeContext<'a> {
    pub devtools: DevtoolsView,
    /// Whether the active tab is in Quiet Mode, or `None` when it is not a
    /// web page that could be.
    pub quiet: Option<bool>,
    /// The profiles, the one in use and their photos, read by the app.
    pub profiles: &'a crate::profiles::Shown,
    /// The active page is fullscreen: it takes the whole window, chrome and
    /// all, until it leaves or asks something of the reader.
    pub page_fullscreen: bool,
    #[cfg(servo_tooltip)]
    pub page_pointer: Option<egui::Pos2>,
    pub browser: &'a mut BrowserState,
    /// Page-initiated dialogs, pickers and context menus awaiting an answer.
    pub controls: &'a mut crate::controls::Controls,
    /// Favourites and history.
    pub library: &'a mut crate::library::Library,
    /// Saved logins.
    pub vault: &'a mut crate::passwords::Vault,
    /// What each site was allowed or blocked from.
    pub site_permissions: &'a crate::site_permissions::SitePermissions,
    pub blocking: &'a crate::blocking::Blocker,
    pub extensions: &'a crate::extensions::Extensions,
    /// Sites that open links of a scheme, and those turned down.
    pub protocol_handlers: &'a crate::protocol_handlers::ProtocolHandlers,
    pub site_compat: &'a crate::site_compat::SiteCompat,
    /// The pages of tabs as they last looked, for their hover cards.
    pub tab_previews: &'a HashMap<TabId, egui::TextureId>,
    pub settings: &'a mut Settings,
    pub palette: Palette,
    pub window_controls: Option<Rect>,
    /// The window buttons at the top right, where the desktop puts them
    /// there. The sidebar never takes these over.
    pub end_window_controls: Option<Rect>,
    pub sidebar_presence: f32,
    pub device_pixels_per_css_pixel: f32,
    pub native_glass: NativeGlass,
    pub favicons: &'a HashMap<TabId, crate::favicons::LiveIcon>,
    pub saved_favicons: &'a crate::favicons::Store,
    pub wallpaper: &'a crate::pictures::State,
    #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
    pub widget_composer: &'a mut crate::widget_composer::Composer,
    pub downloads: &'a crate::downloads::DownloadList,
    pub updates: &'a crate::updates::Snapshot,
    /// Where to take the blurred copy of the page, when one is due this frame.
    ///
    /// Handed to the page rather than taken by the window, because only the
    /// page knows the moment it has finished its background and not yet drawn
    /// anything that sits on it.
    pub capture: Option<crate::backdrop::Capture>,
    /// The page that is on its way out, if one is. See [`crate::transition`].
    pub crossing: Option<&'a crate::transition::Crossing>,
    /// What the page says the pointer is over — a link's target, mostly.
    pub status: Option<&'a str>,
    /// Notifications raised by pages.
    pub notifications: crate::notifications::View<'a>,
    /// What is known so far of the active page's certificate: `None` until
    /// it has been asked for, and always `None` for a page that is not
    /// `https`.
    pub certificate: Option<crate::site_security::Lookup>,
    /// How much memory Heion is using, in bytes, while the Tabs page is in
    /// front and the system says.
    pub memory_footprint: Option<u64>,
    /// How far the page in front is zoomed, page zoom and pinch together;
    /// 1.0 at actual size.
    pub page_zoom: f32,
}

impl ChromeContext<'_> {
    /// The backdrop New Tab, setup and Settings can actually display.
    pub(crate) fn background(&self) -> crate::settings::NewTabBackground {
        self.wallpaper.background(self.settings.new_tab_background)
    }

    pub(crate) fn tab_icon(
        &self,
        ctx: &egui::Context,
        tab: &crate::state::Tab,
    ) -> Option<crate::favicons::SiteIcon> {
        if !self.settings.show_tab_favicons || tab.kind != TabKind::Web {
            return None;
        }
        self.favicons
            .get(&tab.id)
            .and_then(|icon| icon.for_url(&tab.url))
            .or_else(|| self.saved_favicons.get(ctx, &tab.url))
    }

    fn uses_native_sidebar(&self) -> bool {
        // Liquid Glass keeps the sidebar on its native layer in both
        // materials, so the tab rows stay frosted over the solid backdrop.
        // Only AppKit has such a layer: on Windows the window's own backdrop
        // is the sidebar's material, and the chrome is drawn over it.
        cfg!(target_os = "macos")
            && self.native_glass.vibrancy_available
            && self.palette.translucency.is_translucent()
            && self.settings.layout.is_sidebar()
            && (self.native_glass.window_backdrop || self.settings.sidebar_material.is_glass())
    }

    /// How far the content of one of Heion's own pages starts below the top
    /// of its card, to stay clear of the window buttons. A docked sidebar
    /// takes over the start-side ones, as it does the Mac's traffic lights,
    /// and a card that starts below the window's top row is clear of them all.
    pub(crate) fn window_controls_room(&self, card: Rect) -> f32 {
        let start = self.window_controls.map_or(0.0, |controls| {
            (controls.bottom() + 8.0) * (1.0 - self.sidebar_presence)
        });
        let end = self
            .end_window_controls
            .map_or(0.0, |controls| controls.bottom() + 8.0);
        let room = start.max(end);
        #[cfg(not(target_os = "macos"))]
        let room = (room - card.top()).max(0.0);
        #[cfg(target_os = "macos")]
        let _ = card;
        room
    }

    /// How much of its own tone the window lays over its base. It comes with
    /// a docked sidebar, and stays without one where the material behind the
    /// window still shows: round a New Tab page that is the window's own
    /// backdrop, and on Windows in the row above a website.
    pub(crate) fn window_wash(&self) -> f32 {
        if self.native_glass.new_tab_backdrop || cfg!(target_os = "windows") {
            1.0
        } else {
            self.sidebar_presence
        }
    }

    /// The window's top row as it stands with the sidebar this far out.
    #[cfg(not(target_os = "macos"))]
    fn window_row(&self, sidebar_presence: f32) -> f32 {
        window_row(
            self.window_controls.is_some(),
            self.end_window_controls.is_some(),
            sidebar_presence,
        )
    }

    /// The Mac has no such row: its traffic lights float.
    #[cfg(target_os = "macos")]
    fn window_row(&self, _: f32) -> f32 {
        0.0
    }
}

/// How deep a band along the page's top edge moves the window, in points.
/// Clears the resize border along the top, which takes the first six points
/// on Linux and Windows.
pub(crate) const WINDOW_DRAG_EDGE: f32 = 14.0;

/// How deep the window's top row is on Linux and Windows, in points.
///
/// The window's buttons stand in it, level with the sidebar's own, and it is
/// made of the window's material, like the sidebar. A website always starts
/// below it, whatever the layout and the page frame, so a button never covers
/// one. The same on both systems: Windows' caption buttons fill it, and
/// Linux's round ones have 8 points above and below.
pub(crate) const WINDOW_ROW: f32 = 40.0;

/// How much of [`WINDOW_ROW`] the page's column keeps. Buttons at the end
/// always need it. Those at the start need it only while no sidebar is there
/// to take them in, so it opens as the sidebar leaves. A fullscreen window
/// has no buttons and no row.
#[cfg(any(not(target_os = "macos"), test))]
pub(crate) fn window_row(start: bool, end: bool, sidebar_presence: f32) -> f32 {
    if end {
        WINDOW_ROW
    } else if start {
        WINDOW_ROW * (1.0 - sidebar_presence)
    } else {
        0.0
    }
}

/// Keep one viewport through the slide, wide and tall enough for every
/// intermediate crop. A start-side row vanishes as the sidebar takes its
/// buttons, so only end-side buttons cost height throughout the slide.
fn sliding_viewport(window: egui::Vec2, end_buttons: bool) -> egui::Vec2 {
    let fixed_row = if end_buttons { WINDOW_ROW } else { 0.0 };
    window - vec2(0.0, fixed_row)
}

/// The card's distance from the window's top edge, for a gap of `gap` round
/// it and a top row of `row`.
///
/// A website starts below the row in every layout. So does every page while
/// it is a card, so the card stays where it is from one tab to the next. One
/// of Heion's own pages that reaches the window's edges runs up to the top
/// behind the buttons, where its backdrop goes on and its content keeps clear
/// of them by itself.
#[cfg(any(not(target_os = "macos"), test))]
fn card_top(gap: f32, row: f32, sidebar_presence: f32, website: bool) -> f32 {
    if website {
        row.max(gap * sidebar_presence)
    } else if gap > 0.0 {
        row.max(gap) * sidebar_presence
    } else {
        0.0
    }
}

/// How much of the card's top the window's end-side buttons cover, in
/// points. Zero where the card already sits clear of them, and where there
/// are none.
fn covered_by_buttons(controls: Option<Rect>, card: Rect) -> f32 {
    controls
        .filter(|controls| controls.left() < card.right() && controls.right() > card.left())
        .map_or(0.0, |controls| {
            (controls.bottom() - card.top()).clamp(0.0, card.height())
        })
}

/// Make `rect` act as the window's title bar wherever nothing drawn later
/// takes the pointer: a drag moves the window, and on Linux and Windows a
/// double click maximises and a right click opens the system's window menu.
fn title_bar(ui: &Ui, rect: Rect, id: Id, actions: &mut Vec<UiAction>) {
    // Window drag strips have no keyboard action. Keep them out of the
    // Tab order, including each strip around a web page.
    #[cfg(not(target_os = "macos"))]
    let sense = Sense::CLICK | Sense::DRAG;
    #[cfg(target_os = "macos")]
    let sense = Sense::DRAG;
    let response = ui.interact(rect, id, sense);
    #[cfg(any(target_os = "windows", test))]
    mark_title_bar(ui.ctx(), id);
    if response.drag_started() {
        actions.push(UiAction::DragWindow);
    }
    #[cfg(not(target_os = "macos"))]
    {
        if response.double_clicked() {
            actions.push(UiAction::ToggleMaximize);
        }
        if response.secondary_clicked()
            && let Some(point) = response.interact_pointer_pos()
        {
            actions.push(UiAction::WindowMenu(point));
        }
    }
}

/// Remember that dragging `id` moves the window, for [`moves_window`].
#[cfg(any(target_os = "windows", test))]
fn mark_title_bar(ctx: &egui::Context, id: Id) {
    ctx.data_mut(|data| data.insert_temp(id.with("moves_window"), true));
}

/// Whether a drag from `at` would move the window, going by the last frame:
/// what egui would answer once it had drawn another. It gives a title bar up
/// for a handle close to the pointer, so with one there this says no and
/// leaves it to egui.
#[cfg(any(target_os = "windows", test))]
pub(crate) fn moves_window(ctx: &egui::Context, at: egui::Pos2) -> bool {
    let layer = ctx
        .layer_id_at(at)
        .unwrap_or_else(egui::LayerId::background);
    let reach = ctx.global_style().interaction.interact_radius;
    let near: Vec<_> = ctx.viewport(|viewport| {
        viewport
            .prev_pass
            .widgets
            .get_layer(layer)
            .filter(|widget| widget.enabled && widget.sense.senses_drag())
            .filter(|widget| widget.interact_rect.distance_to_pos(at) <= reach)
            .map(|widget| (widget.id, widget.interact_rect.contains(at)))
            .collect()
    });
    let mut moves = false;
    for (id, under) in near {
        let title_bar = ctx.data(|data| data.get_temp::<bool>(id.with("moves_window")).is_some());
        match (title_bar, under) {
            (true, true) => moves = true,
            (false, true) => moves = false,
            (false, false) => return false,
            (true, false) => {},
        }
    }
    moves
}

/// Draw the chrome into the root `Ui` handed to us by `EguiGlow::run`. The
/// caller registers the webview blit at `content_rect` (unless an internal
/// page is open), then calls [`finish_content_frame`].
/// The language of the interface. Without its `label` it shows the language
/// that is in use by its own name, which needs none.
/// The language Heion is shown in. Until one is chosen it reads "System
/// default" or, unless `system` is set, the language that comes to.
fn language_picker(
    ui: &mut Ui,
    settings: &mut Settings,
    system: bool,
    actions: &mut Vec<UiAction>,
) {
    let languages = crate::l10n::languages();
    let selected = languages
        .iter()
        .find(|(locale, _)| *locale == settings.language)
        .map_or_else(
            || {
                if system {
                    tr("language-system")
                } else {
                    crate::l10n::language()
                }
            },
            |(_, name)| *name,
        );
    let mut chosen = None;
    let picker = egui::ComboBox::from_id_salt("interface-language")
        .selected_text(selected)
        .show_glass(ui, |ui| {
            if ui
                .selectable_label(settings.language.is_empty(), tr("language-system"))
                .clicked()
            {
                chosen = Some("");
            }
            for (locale, name) in languages {
                if ui
                    .selectable_label(settings.language == locale, name)
                    .clicked()
                {
                    chosen = Some(locale);
                }
            }
        });
    ui.ctx().accesskit_node_builder(picker.response.id, |node| {
        node.set_label(tr("ui-language"));
    });
    if let Some(locale) = chosen
        && locale != settings.language
    {
        settings.language = locale.to_owned();
        actions.push(UiAction::ChangeLanguage);
    }
}

pub fn draw(root: &mut Ui, chrome: &mut ChromeContext) -> UiOutput {
    let mut actions = Vec::new();
    // A hidden or half-clipped toolbar cannot anchor the next command.
    clear_address_pill(root.ctx());
    crate::rim::Light::follow(root, &chrome.palette, chrome.palette.accent);

    #[cfg(target_os = "macos")]
    {
        crate::aerial::picker::tick(root.ctx(), chrome, &mut actions);
        let selected = (chrome.settings.new_tab_background
            == crate::settings::NewTabBackground::Aerial)
            .then_some(chrome.settings.aerial_id.as_str());
        crate::aerial::selected(root.ctx(), selected);
    }

    // First run takes the whole frame, chrome and page both. There is nothing
    // behind it worth clicking on by accident, and a half-configured browser
    // showing through a setup screen would be answering questions it has not
    // asked yet.
    if setup::draw(root, chrome, &mut actions) {
        let window = root.ctx().content_rect();
        return UiOutput {
            actions,
            #[cfg(target_os = "macos")]
            native_glass: std::mem::take(&mut chrome.native_glass),
            content_rect: window,
            webview_size: window.size(),
            drag_band: 0.0,
            page_rect: window,
            settings_open: true,
            sidebar_overlay: None,
            sidebar_bounds: None,
            controls_open: false,
            login_offer: None,
        };
    }

    // A fullscreen page has the window to itself. A dialog or prompt from it
    // brings the chrome back to be answered over, so nothing it asks is ever
    // hidden.
    if chrome.page_fullscreen && chrome.controls.is_empty() && chrome.browser.command_bar.is_none()
    {
        let window = root.ctx().content_rect();
        return UiOutput {
            actions,
            #[cfg(target_os = "macos")]
            native_glass: std::mem::take(&mut chrome.native_glass),
            content_rect: window,
            webview_size: window.size(),
            drag_band: 0.0,
            page_rect: window,
            settings_open: false,
            sidebar_overlay: None,
            sidebar_bounds: None,
            controls_open: false,
            login_offer: None,
        };
    }

    if chrome.controls.is_empty() {
        for (key, mode) in [
            (Key::L, CommandMode::CurrentTab),
            (Key::T, CommandMode::NewTab),
        ] {
            if root.input_mut(|input| input.consume_key(egui::Modifiers::COMMAND, key)) {
                chrome.browser.command_bar =
                    Some(CommandBar::new(mode, chrome.browser.address_bar()));
            }
        }
    }

    // Autohide reveal: decided before the sidebar is drawn, but painted last
    // as a floating overlay. The collapsed handle stays allocated underneath
    // either way, so revealing never reflows the content card — and so never
    // resizes the webview, which would relayout the page.
    // Where the window begins, before the sidebar has taken its share of it.
    // The page reaches back to here once the chrome is floating over it.
    let window = root.available_rect_before_wrap();
    let layout = chrome.settings.layout;
    let motion = chrome.palette.material.animation;
    let present = root.ctx().animate_bool_with_time_and_easing(
        Id::unique("heion_chrome_present"),
        layout.is_sidebar(),
        motion * 1.45,
        |t| t * t * (3.0 - 2.0 * t),
    );
    chrome.sidebar_presence = present;
    let peek = sidebar_peek(root, chrome, present);
    let docking_from_peek = layout.is_sidebar() && peek.is_some_and(|(_, open)| open);
    let active_kind = chrome.browser.active_tab().map(|tab| tab.kind);
    let search_target = chrome.browser.active_tab.filter(|_| {
        chrome.controls.is_empty()
            && chrome.browser.command_bar.is_none()
            && active_kind.is_some_and(|kind| {
                kind != TabKind::Web
                    && crate::find::has_search(kind, !chrome.downloads.items.is_empty())
            })
    });
    crate::find::route_page_search(root.ctx(), search_target);
    let will_float = layout.is_sidebar()
        && !chrome.uses_native_sidebar()
        && chrome.palette.appearance.seam.chrome_floats()
        && matches!(active_kind, Some(TabKind::NewTab));
    let chrome_tint = window_chrome_tint(
        &chrome.palette,
        chrome.native_glass.window_backdrop,
        chrome.settings.sidebar_material,
    );
    paint_chrome_base(root, &chrome.palette, chrome_tint, chrome.window_wash());
    // The docked and revealed sidebar share widget IDs. Draw only one per frame.
    let sidebar_docked = present > 0.0;
    let toolbar = toolbar::available(root.ctx(), chrome);
    #[cfg(target_os = "macos")]
    {
        chrome.native_glass.unified_toolbar = toolbar;
    }
    let floating_sidebar = if sidebar_docked {
        draw_sidebar(
            root,
            chrome,
            &mut actions,
            present,
            will_float || docking_from_peek,
            toolbar,
        )
        .filter(|_| will_float)
    } else {
        None
    };

    let outer = root.available_rect_before_wrap();
    let row = chrome.window_row(present);
    #[cfg(target_os = "macos")]
    let top_margin = theme::content_margin(&chrome.palette) * present;
    #[cfg(not(target_os = "macos"))]
    let top_margin = card_top(
        theme::content_margin(&chrome.palette),
        row,
        present,
        active_kind == Some(TabKind::Web),
    );
    let top_margin = if toolbar {
        egui::lerp(top_margin..=toolbar::HEIGHT, present)
    } else {
        top_margin
    };
    #[cfg(not(target_os = "macos"))]
    if toolbar && active_kind == Some(TabKind::Web) {
        chrome.palette = chrome.palette.below_row(true);
    }
    let content_rect = paint_content_backdrop(root, outer, &chrome.palette, top_margin);
    // Reveal a top-left crop at native scale to keep input aligned with text.
    let webview_size = if present != f32::from(layout.is_sidebar()) {
        sliding_viewport(window.size(), chrome.end_window_controls.is_some())
    } else {
        content_rect.size()
    };

    // The last step of the seam: the chrome stops being a panel beside the
    // page and becomes a tint laid on it. The sidebar keeps its own layout
    // space — it is still a `Panel`, so it still resizes and still remembers
    // its width — but the page is painted back underneath it, and the sidebar
    // frosts against that rather than against grey.
    //
    // The new tab page only. A web page arrives as a blit into the rectangle
    // the engine was given and there is no way to ask it to leave a margin
    // down its left side; the other internal pages are cards in their own
    // right and fill the rectangle they are handed. In every one of those
    // cases the sidebar sits beside the page exactly as it does one step
    // earlier — and, crucially, in the same place, so nothing moves when the
    // kind of page changes.
    let page_rect = if will_float {
        Rect::from_min_max(pos2(window.min.x, content_rect.min.y), content_rect.max)
    } else {
        content_rect
    };
    // Without a title bar of its own, the whole window is one on Linux and
    // Windows: any empty part of the chrome or of Heion's own pages moves it.
    // Registered before the page, so every control on it comes first. A
    // website's rectangle stays the page's own, for its clicks and drags; the
    // frame round it still moves the window.
    #[cfg(not(target_os = "macos"))]
    {
        let id = Id::unique("heion_window_drag");
        if active_kind.is_some_and(|kind| kind != TabKind::Web) {
            title_bar(root, outer, id, &mut actions);
        } else {
            let page = content_rect.intersect(outer);
            let frame = [
                Rect::from_min_max(outer.min, pos2(outer.max.x, page.min.y)),
                Rect::from_min_max(pos2(outer.min.x, page.max.y), outer.max),
                Rect::from_min_max(pos2(outer.min.x, page.min.y), pos2(page.min.x, page.max.y)),
                Rect::from_min_max(pos2(page.max.x, page.min.y), pos2(outer.max.x, page.max.y)),
            ];
            for (index, strip) in frame.into_iter().enumerate() {
                if strip.is_positive() {
                    title_bar(root, strip, id.with(index), &mut actions);
                }
            }
        }
    }
    match active_kind {
        Some(TabKind::Settings) => {
            draw_settings_page(root, chrome, content_rect, &mut actions);
        },
        Some(TabKind::NewTab) => {
            crate::newtab::draw(root, chrome, page_rect, content_rect, &mut actions);
        },
        Some(TabKind::Downloads) => {
            draw_downloads_page(root, chrome, content_rect, &mut actions);
        },
        Some(TabKind::Updates) => {
            updates_page::draw(root, chrome, content_rect, &mut actions);
        },
        Some(TabKind::History) => {
            draw_history_page(root, chrome, content_rect, &mut actions);
        },
        Some(TabKind::Tabs) => {
            tabs_page::draw(root, chrome, content_rect, &mut actions);
        },
        Some(TabKind::Trouble(trouble)) => {
            crate::trouble::draw(root, chrome, trouble, content_rect, &mut actions);
        },
        _ => {},
    }
    // The top edge of the page moves the window everywhere: on every page,
    // with the sidebar pinned or hidden, on every platform. The event loop
    // keeps presses there from the website (`pointer_hits_page`), and this is
    // registered after the page so its drags come before a scrolling page's.
    // It takes clicks as well as drags: egui gives none to what lies under a
    // widget that only drags, so the title bar below would not hear a double
    // click. The window buttons are drawn later still. Not while a page is
    // fullscreen. Under the window's top row the page keeps its own top edge:
    // the row is there to drag.
    let drag_band = if toolbar || chrome.page_fullscreen || row > 0.0 {
        0.0
    } else {
        WINDOW_DRAG_EDGE
    };
    if !chrome.page_fullscreen {
        let bottom = content_rect.min.y.max(outer.min.y + row) + drag_band;
        let strip = Rect::from_min_max(outer.min, pos2(outer.max.x, bottom));
        title_bar(
            root,
            strip,
            Id::unique("heion_window_top_edge"),
            &mut actions,
        );
    }
    // Register controls after the window drag target. The space between
    // them remains available for moving or double-clicking the window.
    if toolbar {
        toolbar::draw(root, chrome, &mut actions, content_rect);
    }
    // ── The page that is leaving, over the one that has arrived.
    //
    // In an `Area` at `Order::Background`, which is above the background layer
    // the page is painted into and below the `Order::Middle` the floating
    // sidebar uses — so under the seam that floats the chrome, the old page
    // travels *under* the glass, which is the whole of what "pass under"
    // means. Clipped to where the page was, so a frame sliding out disappears
    // at the page's own edge rather than over the sidebar beside it.
    if let Some(crossing) = chrome.crossing {
        let ctx = root.ctx().clone();
        let clip = crossing.clip();
        egui::Area::new(Id::unique("heion_crossing"))
            .order(egui::Order::Background)
            .fixed_pos(clip.min)
            .constrain(false)
            // An `Area` fades itself in over the style's animation time, which
            // here is the material's settle — 0.14s of a 0.26s crossing. So the
            // departing page started *invisible* and was still ramping up as it
            // was meant to be fading out: two opposed curves, and the visible
            // result was a faint smear rather than a page leaving.
            .fade_in(false)
            .show(&ctx, |ui| {
                ui.set_clip_rect(clip);
                crossing.draw(ui.painter(), &chrome.palette);
            });
        ctx.request_repaint();
    }

    let settings_open = matches!(
        active_kind,
        Some(
            TabKind::Settings
                | TabKind::NewTab
                | TabKind::Downloads
                | TabKind::Updates
                | TabKind::History
                | TabKind::Tabs
                | TabKind::Trouble(_)
        )
    );

    // The sidebar's own material, laid on the page it is floating over.
    //
    // Painted after the page and into the same layer, so it covers it — while
    // the sidebar's rows and text went into the panel's layer earlier and stay
    // on top of it. `reaching` is what makes the frost work: the blurred copy
    // is of the page, the sidebar is beside the page rather than on it, and
    // the sampler clamps, so what the sidebar gets is the page's own left edge
    // carried out to it.
    //
    // No hairline down the join. The hairline *is* the seam, and this is the
    // step that gets rid of it.
    //
    // Drawn into an `Area` above the background layer rather than into the
    // background layer itself. That was the bug that made the whole sidebar a
    // ghost: `Panel::show_inside(root, …)` puts the sidebar's rows and text
    // into *root's* layer, which is the background layer, so a tint added to
    // that layer after the page was also added after the sidebar's own
    // contents — and painted over them. Shapes within a layer are drawn in the
    // order they were added, and there is no order in one layer that puts the
    // tint above the page and below the sidebar. It needs a layer of its own,
    // which is what "the sidebar floats over the content" meant all along.
    if let Some(over) = floating_sidebar {
        let ctx = root.ctx().clone();
        let clip = ctx.content_rect();
        egui::Area::new(Id::unique("heion_sidebar_float"))
            .order(egui::Order::Middle)
            .fixed_pos(over.min)
            .constrain(false)
            .show(&ctx, |ui| {
                ui.set_clip_rect(clip);
                let radius = crate::overlay_glass::Role::Sidebar.radius();
                let panel = crate::overlay_glass::Role::Sidebar.paint_rect(over);
                ui.painter().extend(glass::shapes(
                    panel,
                    &chrome.palette.reaching(PANEL_REACH),
                    Glass::of(Surface::Menu)
                        .radius_exact(radius)
                        .no_shadow()
                        .tint(chrome.palette.pane_tint()),
                ));
                paint_edge_shadow(ui.painter(), panel, radius, chrome.palette.shadow);
                let inner = Rect::from_min_max(
                    over.min
                        + vec2(
                            f32::from(SIDEBAR_MARGIN.left),
                            f32::from(SIDEBAR_MARGIN.top),
                        ),
                    over.max
                        - vec2(
                            f32::from(SIDEBAR_MARGIN.right),
                            f32::from(SIDEBAR_MARGIN.bottom),
                        ),
                );
                let mut body = ui.new_child(
                    egui::UiBuilder::new()
                        .max_rect(inner)
                        .layout(egui::Layout::top_down(egui::Align::Min)),
                );
                afterglow::chrome(ui.painter(), &chrome.palette, panel, radius, 1.0);
                sidebar_body(&mut body, chrome, &mut actions, false, toolbar);
                ui.advance_cursor_after_rect(over);
            });
    }

    let sidebar_overlay = if !sidebar_docked || docking_from_peek {
        draw_sidebar_peek(root, chrome, &mut actions, peek)
    } else {
        if layout.is_sidebar() {
            root.ctx().data_mut(|data| {
                data.remove::<PeekMotion>(Id::unique("heion_sidebar_peek_slide"));
            });
        }
        None
    };
    if sidebar_overlay.is_none_or(|rect| rect.width() < spine_width(&chrome.palette.appearance)) {
        draw_spine(root, chrome);
    }

    if let Some(status) = chrome.status
        && chrome.controls.is_empty()
        && chrome.browser.command_bar.is_none()
    {
        draw_status_text(root, &chrome.palette, content_rect, status);
    }

    // Page-initiated UI last, over everything else it might overlap.
    let origin = chrome
        .browser
        .active_tab()
        .and_then(|tab| url::Url::parse(&tab.url).ok())
        .and_then(|url| url.host_str().map(str::to_owned))
        .unwrap_or_else(|| tr("chrome-this-page").to_owned());
    let scale = root.pixels_per_point();
    chrome.controls.draw(
        root,
        &chrome.palette,
        crate::controls::PageCoordinates {
            bounds: content_rect,
            points_per_device_pixel: scale.recip(),
            points_per_css_pixel: chrome.device_pixels_per_css_pixel / scale,
            #[cfg(servo_tooltip)]
            webview: chrome
                .browser
                .active_tab()
                .and_then(|tab| tab.webview.as_ref())
                .map(servo::WebView::id),
            #[cfg(servo_tooltip)]
            pointer: chrome.page_pointer,
        },
        &origin,
        chrome.vault,
        #[cfg(feature = "engine-downloads")]
        chrome.settings.downloads_auto,
    );
    // Stacked below the window's own buttons wherever they reach into the
    // card, on Heion's pages as well as over websites.
    let mut toast_area = content_rect;
    toast_area.min.y += covered_by_buttons(chrome.end_window_controls, content_rect);
    draw_toasts(
        root,
        &chrome.palette,
        toast_area,
        &chrome.notifications,
        &mut actions,
    );
    if chrome.devtools.asking {
        devtools_prompt(root.ctx(), &chrome.palette, &mut actions);
    }
    let controls_open = !chrome.controls.is_empty() || command::draw(root, chrome, &mut actions);

    let sidebar_bounds = sidebar_overlay.or_else(|| {
        sidebar_docked.then(|| Rect::from_min_max(window.min, pos2(outer.left(), window.bottom())))
    });
    UiOutput {
        actions,
        #[cfg(target_os = "macos")]
        native_glass: std::mem::take(&mut chrome.native_glass),
        content_rect,
        webview_size,
        drag_band,
        page_rect,
        settings_open,
        sidebar_overlay,
        sidebar_bounds,
        controls_open,
        login_offer: chrome.controls.login_offer_rect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_website_never_runs_under_the_window_buttons() {
        let docked = [0.0, 0.3, 1.0];
        for gap in [0.0, 8.0, 20.0] {
            for presence in docked {
                // At the end of the row, whatever the sidebar does.
                let row = window_row(false, true, presence);
                assert!(card_top(gap, row, presence, true) >= WINDOW_ROW);
            }
            // At the start, once no sidebar is there to take them in.
            let row = window_row(true, false, 0.0);
            assert!(card_top(gap, row, 0.0, true) >= WINDOW_ROW);
            // Docked, it does, and the page has the height back.
            let row = window_row(true, false, 1.0);
            assert_eq!(card_top(gap, row, 1.0, true), gap);
            // Fullscreen has no buttons, so no row.
            let row = window_row(false, false, 0.0);
            assert_eq!(card_top(gap, row, 0.0, true), 0.0);
        }
    }

    #[test]
    fn sliding_sidebar_never_crops_outside_the_page_texture() {
        let window = vec2(1200.0, 800.0);
        for (start, end) in [(true, false), (false, true), (true, true), (false, false)] {
            let viewport = sliding_viewport(window, end);
            assert_eq!(viewport.y, if end { 760.0 } else { 800.0 });
            for presence in [0.0, 0.25, 0.5, 0.75, 1.0] {
                let row = window_row(start, end, presence);
                for gap in [0.0, 8.0, 20.0] {
                    let visible = window.y - card_top(gap, row, presence, true) - gap;
                    let crop = crate::compositor::page_crop(
                        viewport.y as i32,
                        window.x as i32,
                        visible as i32,
                    );
                    assert!(crop[1] >= 0);
                    assert_eq!(crop[3] - crop[1], visible as i32);
                }
            }
        }
    }

    #[test]
    fn a_card_stays_put_between_websites_and_heions_own_pages() {
        let row = window_row(false, true, 1.0);
        assert_eq!(
            card_top(8.0, row, 1.0, true),
            card_top(8.0, row, 1.0, false)
        );
        // At the window's edge Heion's own page goes on behind the buttons.
        assert_eq!(card_top(0.0, row, 1.0, false), 0.0);
        assert_eq!(card_top(8.0, row, 0.0, false), 0.0);
    }

    #[test]
    fn tells_local_and_internal_pages_from_insecure_ones() {
        assert_eq!(connection_kind("https://example.com/"), Connection::Secure);
        assert_eq!(connection_kind("http://example.com/"), Connection::Plain);
        assert_eq!(connection_kind("http://192.168.1.4/"), Connection::Plain);
        for local in [
            "http://localhost:8080/",
            "http://LOCALHOST./",
            "http://app.localhost/",
            "http://127.0.0.1:3000/",
            "http://[::1]/",
        ] {
            assert_eq!(connection_kind(local), Connection::Loopback, "{local}");
        }
        assert_eq!(connection_kind("file:///tmp/a.html"), Connection::File);
        assert_eq!(connection_kind("heion://settings"), Connection::Internal);
        assert_eq!(connection_kind("ZERVO://history"), Connection::Internal);
        assert_eq!(connection_kind("about:blank"), Connection::Other);
    }

    #[test]
    fn sidebar_hover_lingers_from_pointer_exit_and_can_reverse() {
        let mut peek = PeekState::default();
        assert_eq!(peek.update(true, 0.0), None);
        assert_eq!(peek.update(false, 10.0), Some(PEEK_LINGER));
        assert!(peek.open);
        assert_eq!(peek.update(false, 10.0 + PEEK_LINGER), None);
        assert!(!peek.open);
        assert_eq!(peek.update(true, 10.3), None);
        assert!(peek.open);
        assert!(peek.close_at.is_none());
    }

    /// What a press can land on: a title bar over everything, with a button, a
    /// handle and a menu on it.
    fn title_bar_with_things_on_it(ui: &mut Ui, actions: &mut Vec<UiAction>) {
        let at = |x: f32| Rect::from_min_size(pos2(x, 40.0), vec2(60.0, 30.0));
        title_bar(ui, ui.ctx().content_rect(), Id::unique("bar"), actions);
        ui.interact(at(100.0), Id::unique("button"), Sense::click());
        ui.interact(at(200.0), Id::unique("handle"), Sense::drag());
        egui::Area::new(Id::unique("menu"))
            .fixed_pos(at(300.0).min)
            .show(ui.ctx(), |ui| {
                ui.allocate_exact_size(at(300.0).size(), Sense::click());
            });
    }

    #[test]
    fn the_window_moves_from_where_egui_would_move_it() {
        let input = |time: f64, events: Vec<egui::Event>| egui::RawInput {
            screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(600.0, 200.0))),
            time: Some(time),
            events,
            ..Default::default()
        };
        for (at, moves) in [
            (pos2(30.0, 150.0), true),
            // A button there still has its click; dragging it moves the window.
            (pos2(130.0, 55.0), true),
            (pos2(230.0, 55.0), false),
            (pos2(330.0, 55.0), false),
            (pos2(700.0, 55.0), false),
        ] {
            let ctx = egui::Context::default();
            assert!(!moves_window(&ctx, at), "nothing has been drawn yet");
            let mut actions = Vec::new();
            let mut pass = |time: f64, events: Vec<egui::Event>| {
                actions.clear();
                let mut output = ctx.run_ui(input(time, events), |ui| {
                    title_bar_with_things_on_it(ui, &mut actions);
                });
                output.textures_delta.clear();
                actions
                    .iter()
                    .any(|action| matches!(action, UiAction::DragWindow))
            };
            pass(0.0, Vec::new());
            pass(0.1, vec![egui::Event::PointerMoved(at)]);
            assert_eq!(moves_window(&ctx, at), moves, "a press at {at:?}");
            let press = egui::Event::PointerButton {
                pos: at,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: egui::Modifiers::NONE,
            };
            // The Mac's title bar takes hold at the press, the others' once
            // the pointer has moved.
            let mut dragged = pass(0.2, vec![press]);
            dragged |= pass(0.3, vec![egui::Event::PointerMoved(at + vec2(8.0, 0.0))]);
            assert_eq!(dragged, moves, "a drag from {at:?}, as egui has it");
        }
    }

    /// The strip along the top lies over the title bar of the page below it.
    #[cfg(not(target_os = "macos"))]
    #[test]
    fn the_top_strip_takes_double_and_right_clicks() {
        let ctx = egui::Context::default();
        let at = pos2(300.0, 20.0);
        let mut time = 0.0;
        let mut click = |button: egui::PointerButton, wait: f64| {
            time += wait;
            let mut found = Vec::new();
            for pressed in [true, false] {
                time += 0.05;
                let press = egui::Event::PointerButton {
                    pos: at,
                    button,
                    pressed,
                    modifiers: egui::Modifiers::NONE,
                };
                let input = egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(600.0, 200.0))),
                    time: Some(time),
                    events: vec![egui::Event::PointerMoved(at), press],
                    ..Default::default()
                };
                let mut output = ctx.run_ui(input, |ui| {
                    let window = ui.ctx().content_rect();
                    let strip = Rect::from_min_max(window.min, pos2(window.max.x, 54.0));
                    title_bar(ui, window, Id::unique("page"), &mut found);
                    title_bar(ui, strip, Id::unique("strip"), &mut found);
                });
                output.textures_delta.clear();
            }
            found
        };
        // The first of these draws the strip; a press lands on what was drawn.
        assert!(click(egui::PointerButton::Middle, 0.0).is_empty());
        assert!(click(egui::PointerButton::Primary, 1.0).is_empty());
        assert!(matches!(
            click(egui::PointerButton::Primary, 0.0)[..],
            [UiAction::ToggleMaximize]
        ));
        assert!(matches!(
            click(egui::PointerButton::Secondary, 1.0)[..],
            [UiAction::WindowMenu(point)] if point == at
        ));
    }

    #[test]
    fn a_handle_close_by_keeps_the_window_still() {
        let ctx = egui::Context::default();
        for _ in 0..2 {
            let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
                title_bar_with_things_on_it(ui, &mut Vec::new());
            });
            output.textures_delta.clear();
        }
        assert!(!moves_window(&ctx, pos2(197.0, 55.0)));
        assert!(moves_window(&ctx, pos2(190.0, 55.0)));
    }

    #[test]
    fn sidebar_slide_advances_in_steps_after_a_slow_frame() {
        let mut motion = PeekMotion::default();
        assert_eq!(motion.advance(0.0, 1.0, PEEK_SLIDE), 0.0);
        let first = motion.advance(1.0, 2.0, PEEK_SLIDE);
        assert!(first > 0.0 && first < 0.13);
        assert_eq!(motion.advance(1.0, 2.0, PEEK_SLIDE), first);
        let second = motion.advance(1.0, 2.5, PEEK_SLIDE);
        assert!(second > first && second < 0.25);
        assert!(motion.advance(0.0, 2.51, PEEK_SLIDE) < second);
        assert_eq!(motion.advance(0.0, 2.52, 0.0), 0.0);
    }

    #[test]
    fn sidebar_navigation_aligns_unless_the_buttons_would_overlap() {
        let controls = Rect::from_min_max(pos2(19.0, 19.0), pos2(79.0, 33.0));
        let width_needed = 75.0 + 5.0 * (SIDEBAR_ICON + 12.0);
        let aligned = sidebar_nav_offset(controls, 12.0, width_needed, 5);
        assert_eq!(aligned.x, 75.0);
        assert_eq!(aligned.y + NAV_ROW_HEIGHT * 0.5, controls.center().y);
        assert_eq!(
            sidebar_nav_offset(controls, 12.0, width_needed - 1.0, 5),
            vec2(0.0, 41.0),
        );
        assert_eq!(
            sidebar_nav_offset(controls, 12.0, width_needed - 1.0, 4),
            aligned,
        );
    }

    /// `Ui::set_min_width` carries `debug_assert!(0.0 <= width)`, and the
    /// sidebar hands it `ui.available_width()` — from a panel that is
    /// `exact_size(stored * reveal)` and therefore sweeps through every width
    /// between nothing and its own twenty-two points of margin every time the
    /// layout changes.
    ///
    /// egui clamps that at zero rather than going negative, so the call is
    /// safe. This pins that: if a future egui stops clamping, the sidebar
    /// starts panicking on the first frame of every morph, in every build with
    /// debug assertions on — which is the profile this is developed in.
    #[test]
    fn a_panel_narrower_than_its_margins_reports_no_width_rather_than_negative() {
        let margins = f32::from(SIDEBAR_MARGIN.left + SIDEBAR_MARGIN.right);
        let ctx = egui::Context::default();
        let mut seen: Vec<f32> = Vec::new();
        let mut frame = ctx.run_ui(egui::RawInput::default(), |ui| {
            for width in [0.0_f32, 2.0, 12.0, margins, 248.0] {
                Panel::left(Id::unique("t").with(width.to_bits()))
                    .resizable(false)
                    .exact_size(width)
                    .frame(Frame::NONE.inner_margin(SIDEBAR_MARGIN))
                    .show(ui, |ui| {
                        seen.push(ui.available_width());
                        // The call the sidebar makes. Without the clamp this
                        // line is the crash.
                        ui.set_min_width(ui.available_width().max(0.0));
                    });
            }
        });
        frame.textures_delta.clear();
        assert_eq!(seen.len(), 5, "every panel ran");
        assert!(
            seen.iter().all(|width| *width >= 0.0),
            "egui has stopped clamping, and `set_min_width` will now assert: {seen:?}"
        );
        assert!(
            seen.last().is_some_and(|width| *width > 0.0),
            "and a panel wider than its margins still has room in it: {seen:?}"
        );
    }
}
