//! What the Linux desktop supplies, asked for the way the desktop wants.
//!
//! Heion draws its own interface with egui on every platform. What a desktop
//! owns comes from the desktop: the file chooser, light or dark, the accent
//! colour, the interface font, which window buttons there are and in what
//! order, notifications and showing a file in the file manager.
//!
//! Almost all of it goes through xdg-desktop-portal over D-Bus. The portal
//! is answered by whatever the session runs, so the same call shows GNOME's
//! GTK file chooser on GNOME and Dolphin's Qt dialog on Plasma, and keeps
//! working inside Flatpak. Where no portal answers, zenity or kdialog stand
//! in for the file chooser and the old defaults stand in for the rest.
//!
//! Portal calls can wait on the user, so they run on threads of their own
//! and come back to the event loop as [`Event`]s.

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};

use winit::event_loop::EventLoopProxy;
use zbus::blocking::{Connection, Proxy};
use zbus::zvariant::{OwnedValue, Value};

use crate::WakerEvent;

/// The application id: the Wayland app id, the X11 window class and the name
/// of the desktop file, which is how the desktop finds Heion's icon and name.
pub const APP_ID: &str = "io.github.Goddv.Heion";

const PORTAL: &str = "org.freedesktop.portal.Desktop";
const PORTAL_PATH: &str = "/org/freedesktop/portal/desktop";

/// Something the desktop answered, for the event loop.
#[derive(Debug)]
pub enum Event {
    /// A file chooser closed: what was chosen, empty if nothing.
    Chosen(u64, Vec<PathBuf>),
    /// The desktop's appearance changed; [`look`] has the new one.
    LookChanged,
}

/// One of the window's buttons.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Button {
    Minimize,
    Maximize,
    Close,
}

/// How the desktop looks, as far as Heion follows it.
#[derive(Clone, Debug, PartialEq)]
pub struct Look {
    /// Whether the desktop prefers dark, or `None` if it says nothing.
    pub dark: Option<bool>,
    /// The desktop's accent colour, if it has one.
    pub accent: Option<[u8; 3]>,
    /// The window buttons at the start and at the end of a title bar, in
    /// order.
    pub buttons: (Vec<Button>, Vec<Button>),
    /// The interface font, as family and size in points.
    pub font: Option<(String, f32)>,
}

impl Default for Look {
    fn default() -> Self {
        Self {
            dark: None,
            accent: None,
            buttons: parse_button_layout(default_button_layout()),
            font: None,
        }
    }
}

static PROXY: OnceLock<Mutex<EventLoopProxy<WakerEvent>>> = OnceLock::new();
static LOOK: OnceLock<Mutex<Look>> = OnceLock::new();
static PARENT: Mutex<String> = Mutex::new(String::new());
static TICKETS: AtomicU64 = AtomicU64::new(1);

/// What to do with a file chooser's answer.
type Answer = Box<dyn FnOnce(Vec<PathBuf>)>;

thread_local! {
    /// What to do with each file chooser's answer, on the main thread.
    static WAITING: RefCell<HashMap<u64, Answer>> = RefCell::new(HashMap::new());
}

fn look_slot() -> &'static Mutex<Look> {
    LOOK.get_or_init(|| Mutex::new(Look::default()))
}

/// Read how the desktop looks, and keep reading it as it changes.
///
/// Blocks for one portal round trip, so the first frame is already drawn in
/// the desktop's colours; after that a thread listens for changes.
pub(crate) fn start(proxy: EventLoopProxy<WakerEvent>) {
    let _ = PROXY.set(Mutex::new(proxy));
    let Ok(connection) = Connection::session() else {
        log::info!("no D-Bus session bus: not following the desktop's appearance");
        return;
    };
    if let Some(look) = read_look(&connection) {
        *look_slot()
            .lock()
            .unwrap_or_else(|poison| poison.into_inner()) = look;
    }
    let spawned = std::thread::Builder::new()
        .name("heion-desktop".into())
        .spawn(move || watch(&connection));
    if let Err(error) = spawned {
        log::warn!("could not watch the desktop's settings: {error}");
    }
}

/// How the desktop looks now.
pub fn look() -> Look {
    look_slot()
        .lock()
        .unwrap_or_else(|poison| poison.into_inner())
        .clone()
}

/// The window the portal's dialogs belong to, as the portal spells it.
///
/// Only X11 has a handle that can be passed around like this; Wayland wants
/// an exported xdg-foreign handle, which winit does not make, so dialogs
/// there are shown on their own.
pub fn set_parent_window(window: &winit::window::Window) {
    use winit::raw_window_handle::{HasWindowHandle as _, RawWindowHandle};
    let handle = match window.window_handle().map(|handle| handle.as_raw()) {
        Ok(RawWindowHandle::Xlib(handle)) => format!("x11:{:x}", handle.window),
        Ok(RawWindowHandle::Xcb(handle)) => format!("x11:{:x}", handle.window.get()),
        _ => String::new(),
    };
    *PARENT.lock().unwrap_or_else(|poison| poison.into_inner()) = handle;
}

fn send(event: Event) {
    if let Some(proxy) = PROXY.get() {
        let proxy = proxy.lock().unwrap_or_else(|poison| poison.into_inner());
        let _ = proxy.send_event(WakerEvent::Desktop(event));
    }
}

/// Act on an [`Event`] on the main thread. True when the look changed.
pub fn handle(event: Event) -> bool {
    match event {
        Event::Chosen(ticket, paths) => {
            if let Some(done) = WAITING.with(|waiting| waiting.borrow_mut().remove(&ticket)) {
                done(paths);
            }
            false
        },
        Event::LookChanged => true,
    }
}

// ── Appearance ────────────────────────────────────────────────────────────

fn settings(connection: &Connection) -> zbus::Result<Proxy<'static>> {
    Proxy::new(
        connection,
        PORTAL,
        PORTAL_PATH,
        "org.freedesktop.portal.Settings",
    )
}

fn read_look(connection: &Connection) -> Option<Look> {
    let proxy = settings(connection).ok()?;
    let namespaces = [
        "org.freedesktop.appearance",
        "org.gnome.desktop.interface",
        "org.gnome.desktop.wm.preferences",
        "org.kde.kdeglobals.General",
    ];
    let all: HashMap<String, HashMap<String, OwnedValue>> =
        match proxy.call("ReadAll", &(namespaces.as_slice(),)) {
            Ok(all) => all,
            Err(error) => {
                log::info!("the desktop portal has no settings to read: {error}");
                return None;
            },
        };
    let get = |namespace: &str, key: &str| -> Option<&Value<'_>> {
        all.get(namespace)
            .and_then(|keys| keys.get(key))
            .map(|value| innermost(value))
    };

    let dark = match get("org.freedesktop.appearance", "color-scheme") {
        Some(Value::U32(1)) => Some(true),
        Some(Value::U32(2)) => Some(false),
        _ => None,
    };
    let buttons = match get("org.gnome.desktop.wm.preferences", "button-layout") {
        Some(Value::Str(layout)) => parse_button_layout(layout.as_str()),
        _ => parse_button_layout(default_button_layout()),
    };
    let font = match get("org.gnome.desktop.interface", "font-name") {
        Some(Value::Str(name)) => parse_gnome_font(name.as_str()),
        _ => match get("org.kde.kdeglobals.General", "font") {
            Some(Value::Str(name)) => parse_kde_font(name.as_str()),
            _ => None,
        },
    };
    let look = Look {
        dark,
        accent: get("org.freedesktop.appearance", "accent-color").and_then(accent),
        buttons,
        font,
    };
    Some(look)
}

/// The value inside however many variants the portal wrapped it in. The
/// old `Read` method wrapped twice; `ReadAll` once, which zvariant unpacks.
fn innermost<'a>(value: &'a Value<'a>) -> &'a Value<'a> {
    match value {
        Value::Value(inner) => innermost(inner),
        other => other,
    }
}

/// `accent-color` is three doubles from 0 to 1; anything outside means the
/// desktop has no accent.
fn accent(value: &Value<'_>) -> Option<[u8; 3]> {
    let Value::Structure(structure) = value else {
        return None;
    };
    let channels: Vec<f64> = structure
        .fields()
        .iter()
        .filter_map(|field| match innermost(field) {
            Value::F64(channel) => Some(*channel),
            _ => None,
        })
        .collect();
    let [red, green, blue] = channels.as_slice() else {
        return None;
    };
    let byte = |channel: f64| {
        (0.0..=1.0)
            .contains(&channel)
            .then(|| (channel * 255.0).round() as u8)
    };
    Some([byte(*red)?, byte(*green)?, byte(*blue)?])
}

fn watch(connection: &Connection) {
    let Ok(proxy) = settings(connection) else {
        return;
    };
    let Ok(changes) = proxy.receive_signal("SettingChanged") else {
        return;
    };
    for _ in changes {
        let Some(fresh) = read_look(connection) else {
            continue;
        };
        let changed = {
            let mut look = look_slot()
                .lock()
                .unwrap_or_else(|poison| poison.into_inner());
            let changed = *look != fresh;
            *look = fresh;
            changed
        };
        if changed {
            send(Event::LookChanged);
        }
    }
}

fn desktop_is(name: &str) -> bool {
    std::env::var("XDG_CURRENT_DESKTOP").is_ok_and(|desktops| {
        desktops
            .split(':')
            .any(|desktop| desktop.eq_ignore_ascii_case(name))
    })
}

/// What each desktop puts in a title bar when nothing says otherwise.
fn default_button_layout() -> &'static str {
    if desktop_is("GNOME") {
        "appmenu:close"
    } else {
        ":minimize,maximize,close"
    }
}

/// GNOME's `button-layout`: buttons before the colon go at the start, after
/// it at the end. Names Heion has no button for (`appmenu`, `icon`,
/// `spacer`) are passed over.
pub fn parse_button_layout(layout: &str) -> (Vec<Button>, Vec<Button>) {
    let side = |names: &str| {
        names
            .split(',')
            .filter_map(|name| match name.trim() {
                "minimize" => Some(Button::Minimize),
                "maximize" => Some(Button::Maximize),
                "close" => Some(Button::Close),
                _ => None,
            })
            .collect::<Vec<_>>()
    };
    match layout.split_once(':') {
        Some((start, end)) => (side(start), side(end)),
        None => (side(layout), Vec::new()),
    }
}

/// GNOME's `font-name`, such as `Adwaita Sans 11` or `Cantarell Bold 11`.
fn parse_gnome_font(name: &str) -> Option<(String, f32)> {
    let (family, size) = name.trim().rsplit_once(' ')?;
    let size: f32 = size.parse().ok()?;
    Some((family.trim().to_owned(), size))
}

/// KDE's `font`, such as `Noto Sans,10,-1,5,400,0,0,0,0,0,0,0,0,0,0,1`.
fn parse_kde_font(name: &str) -> Option<(String, f32)> {
    let mut parts = name.split(',');
    let family = parts.next()?.trim().to_owned();
    let size: f32 = parts.next()?.trim().parse().ok()?;
    (!family.is_empty()).then_some((family, size))
}

/// The file fontconfig resolves a family to, for egui, which reads font files
/// rather than asking the system.
pub fn font_file(family: &str) -> Option<PathBuf> {
    let output = std::process::Command::new("fc-match")
        .args(["--format=%{file}", family])
        .output()
        .ok()?;
    let path = PathBuf::from(String::from_utf8_lossy(&output.stdout).trim());
    // egui reads TrueType and OpenType; fontconfig can also answer with a
    // bitmap or Type 1 face nobody here can draw.
    let usable = path
        .extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| {
            ["ttf", "otf", "ttc"]
                .iter()
                .any(|known| extension.eq_ignore_ascii_case(known))
        });
    (output.status.success() && usable).then_some(path)
}

// ── File chooser ──────────────────────────────────────────────────────────

/// What to choose.
#[derive(Clone, Copy, Debug)]
pub enum Choose {
    File,
    Files,
    Folder,
    /// Where to write a new file. The chooser asks before replacing one.
    Save,
}

/// Show the desktop's file chooser and hand `done` what was chosen, empty if
/// the user cancelled, once they are finished. The window keeps running
/// meanwhile.
pub fn choose(what: Choose, done: impl FnOnce(Vec<PathBuf>) + 'static) {
    ask(what, String::new(), done);
}

/// Ask where to save a file, suggesting `name`, and hand `done` the chosen
/// path, `None` if the user cancelled.
pub fn save(name: &str, done: impl FnOnce(Option<PathBuf>) + 'static) {
    ask(Choose::Save, name.to_owned(), move |paths| {
        done(paths.into_iter().next());
    });
}

fn ask(what: Choose, name: String, done: impl FnOnce(Vec<PathBuf>) + 'static) {
    let ticket = TICKETS.fetch_add(1, Ordering::Relaxed);
    WAITING.with(|waiting| waiting.borrow_mut().insert(ticket, Box::new(done)));
    let parent = PARENT
        .lock()
        .unwrap_or_else(|poison| poison.into_inner())
        .clone();
    let title = crate::l10n::text(match what {
        Choose::Folder => "common-choose-folder",
        Choose::File | Choose::Files => "common-choose-file",
        Choose::Save => "common-save-as",
    });
    let spawned = std::thread::Builder::new()
        .name("heion-file-chooser".into())
        .spawn(move || {
            let paths = match portal_choose(what, &name, &parent, title) {
                Ok(paths) => paths,
                Err(error) => {
                    log::info!("no file chooser portal ({error}); trying zenity or kdialog");
                    command_choose(what, &name)
                },
            };
            send(Event::Chosen(ticket, paths));
        });
    if spawned.is_err() {
        handle(Event::Chosen(ticket, Vec::new()));
    }
}

fn portal_choose(
    what: Choose,
    name: &str,
    parent: &str,
    title: &str,
) -> zbus::Result<Vec<PathBuf>> {
    let connection = Connection::session()?;
    let token = format!("heion{}", TICKETS.fetch_add(1, Ordering::Relaxed));
    // Listen on the request's path before asking, as the portal documents,
    // so an answer that comes back at once is not missed.
    let sender = connection
        .unique_name()
        .map(|name| name.trim_start_matches(':').replace('.', "_"))
        .unwrap_or_default();
    let expected = format!("{PORTAL_PATH}/request/{sender}/{token}");
    let request = Proxy::new(
        &connection,
        PORTAL,
        expected.clone(),
        "org.freedesktop.portal.Request",
    )?;
    let mut responses = request.receive_signal("Response")?;

    let chooser = Proxy::new(
        &connection,
        PORTAL,
        PORTAL_PATH,
        "org.freedesktop.portal.FileChooser",
    )?;
    let mut options: HashMap<&str, Value<'_>> = HashMap::new();
    options.insert("handle_token", Value::from(token.as_str()));
    options.insert("modal", Value::from(true));
    let method = if matches!(what, Choose::Save) {
        options.insert("current_name", Value::from(name));
        "SaveFile"
    } else {
        options.insert("multiple", Value::from(matches!(what, Choose::Files)));
        options.insert("directory", Value::from(matches!(what, Choose::Folder)));
        "OpenFile"
    };
    let handle: zbus::zvariant::OwnedObjectPath =
        chooser.call(method, &(parent, title, options))?;
    // A portal older than the handle_token convention answers on a path of
    // its own choosing.
    if handle.as_str() != expected {
        let request = Proxy::new(
            &connection,
            PORTAL,
            handle.as_str().to_owned(),
            "org.freedesktop.portal.Request",
        )?;
        responses = request.receive_signal("Response")?;
    }
    let Some(message) = responses.next() else {
        return Ok(Vec::new());
    };
    let (response, results): (u32, HashMap<String, OwnedValue>) = message.body().deserialize()?;
    if response != 0 {
        return Ok(Vec::new());
    }
    let uris = results
        .get("uris")
        .map(|value| match innermost(value) {
            Value::Array(uris) => uris
                .iter()
                .filter_map(|uri| match innermost(uri) {
                    Value::Str(uri) => Some(uri.as_str().to_owned()),
                    _ => None,
                })
                .collect(),
            _ => Vec::new(),
        })
        .unwrap_or_default();
    Ok(uris
        .iter()
        .filter_map(|uri: &String| url::Url::parse(uri).ok()?.to_file_path().ok())
        .collect())
}

/// The file chooser without a portal: kdialog on Plasma, zenity elsewhere.
fn command_choose(what: Choose, name: &str) -> Vec<PathBuf> {
    let home = dirs::home_dir().unwrap_or_default();
    let mut command = if desktop_is("KDE") {
        let mut command = std::process::Command::new("kdialog");
        match what {
            Choose::Folder => command.arg("--getexistingdirectory").arg(&home),
            Choose::File => command.arg("--getopenfilename").arg(&home),
            Choose::Files => command
                .args(["--getopenfilename", "--multiple", "--separate-output"])
                .arg(&home),
            // kdialog asks before replacing a file on its own.
            Choose::Save => command.arg("--getsavefilename").arg(home.join(name)),
        };
        command
    } else {
        let mut command = std::process::Command::new("zenity");
        command.arg("--file-selection");
        match what {
            Choose::Folder => {
                command.arg("--directory");
            },
            Choose::Files => {
                command.args(["--multiple", "--separator=\n"]);
            },
            Choose::File => {},
            Choose::Save => {
                // Newer zenity always asks before replacing and ignores the
                // flag; older versions need it.
                command.args(["--save", "--confirm-overwrite"]);
                command.arg(format!("--filename={}", home.join(name).display()));
            },
        }
        command
    };
    let Ok(output) = command.output() else {
        log::warn!("no file chooser: install xdg-desktop-portal, zenity or kdialog");
        return Vec::new();
    };
    // Both report cancelling as a non-zero exit.
    if !output.status.success() {
        return Vec::new();
    }
    String::from_utf8_lossy(&output.stdout)
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(PathBuf::from)
        .collect()
}

// ── The file manager and notifications ────────────────────────────────────

/// Show a file selected in the file manager. Nautilus, Dolphin, Nemo and
/// Thunar answer `org.freedesktop.FileManager1`; without one, the folder it
/// is in opens instead.
pub fn reveal(path: &std::path::Path) {
    let path = path.to_owned();
    let _ = std::thread::Builder::new()
        .name("heion-reveal".into())
        .spawn(move || {
            let shown = (|| -> zbus::Result<()> {
                let uri = url::Url::from_file_path(&path)
                    .map_err(|()| zbus::Error::Failure("not an absolute path".into()))?;
                let connection = Connection::session()?;
                let manager = Proxy::new(
                    &connection,
                    "org.freedesktop.FileManager1",
                    "/org/freedesktop/FileManager1",
                    "org.freedesktop.FileManager1",
                )?;
                manager.call::<_, _, ()>("ShowItems", &(vec![uri.as_str()], ""))
            })();
            if shown.is_err() {
                let _ = std::process::Command::new("xdg-open")
                    .arg(path.parent().unwrap_or(&path))
                    .spawn();
            }
        });
}

/// Open a link with the desktop's app for it. Through the portal, which
/// works inside Flatpak and Snap and may let the person pick the app;
/// `xdg-open` where no portal answers.
pub fn open_uri(uri: String) {
    let _ = std::thread::Builder::new()
        .name("heion-open-uri".into())
        .spawn(move || {
            let opened = (|| -> zbus::Result<()> {
                let connection = Connection::session()?;
                let portal = Proxy::new(
                    &connection,
                    PORTAL,
                    PORTAL_PATH,
                    "org.freedesktop.portal.OpenURI",
                )?;
                let parent = PARENT
                    .lock()
                    .unwrap_or_else(|poison| poison.into_inner())
                    .clone();
                let options: HashMap<&str, Value<'_>> = HashMap::new();
                let _: zbus::zvariant::OwnedObjectPath =
                    portal.call("OpenURI", &(parent.as_str(), uri.as_str(), options))?;
                Ok(())
            })();
            if let Err(error) = opened {
                log::info!("the desktop portal did not open a link: {error}");
                let _ = std::process::Command::new("xdg-open").arg(&uri).spawn();
            }
        });
}

/// The connection page notifications are sent on and their clicks come
/// back on: notification servers send `ActionInvoked` to the connection that
/// raised the notification. `None` when there is no session bus.
static NOTIFY_CONNECTION: OnceLock<Option<Connection>> = OnceLock::new();

/// What the desktop's notification server knows about Heion's notifications.
#[derive(Default)]
struct Raised {
    /// The server's id for each tab and tag, so a page reusing a tag replaces
    /// its notification rather than adding another.
    by_key: HashMap<String, u32>,
    /// The tab behind each of the server's ids.
    tabs: HashMap<u32, crate::state::TabId>,
}

static RAISED: Mutex<Option<Raised>> = Mutex::new(None);

fn with_raised<T>(f: impl FnOnce(&mut Raised) -> T) -> T {
    let mut raised = RAISED.lock().unwrap_or_else(|poison| poison.into_inner());
    f(raised.get_or_insert_with(Raised::default))
}

fn notifications_proxy(connection: &Connection) -> zbus::Result<Proxy<'_>> {
    Proxy::new(
        connection,
        "org.freedesktop.Notifications",
        "/org/freedesktop/Notifications",
        "org.freedesktop.Notifications",
    )
}

/// The session bus connection for notifications, opened the first time with
/// a thread that listens for clicks on it.
fn notify_connection() -> Option<&'static Connection> {
    NOTIFY_CONNECTION
        .get_or_init(|| {
            let connection = Connection::session()
                .inspect_err(|error| log::info!("no session bus for notifications: {error}"))
                .ok()?;
            let listening = connection.clone();
            let spawned = std::thread::Builder::new()
                .name("heion-notify-clicks".into())
                .spawn(move || listen_for_clicks(&listening));
            if let Err(error) = spawned {
                log::info!("not listening for notification clicks: {error}");
            }
            Some(connection)
        })
        .as_ref()
}

/// Send the event loop the tab behind each notification clicked, and forget
/// notifications the server has closed.
fn listen_for_clicks(connection: &Connection) {
    let Ok(proxy) = notifications_proxy(connection) else {
        return;
    };
    let Ok(signals) = proxy.receive_all_signals() else {
        return;
    };
    for message in signals {
        let header = message.header();
        let Some(member) = header.member() else {
            continue;
        };
        match member.as_str() {
            "ActionInvoked" => {
                let Ok((id, action)) = message.body().deserialize::<(u32, String)>() else {
                    continue;
                };
                if action != "default" {
                    continue;
                }
                let Some(tab) = with_raised(|raised| raised.tabs.get(&id).copied()) else {
                    continue;
                };
                if let Some(proxy) = PROXY.get() {
                    let proxy = proxy.lock().unwrap_or_else(|poison| poison.into_inner());
                    let _ = proxy.send_event(WakerEvent::NotificationActivated(tab));
                }
            },
            "NotificationClosed" => {
                let Ok((id, _reason)) = message.body().deserialize::<(u32, u32)>() else {
                    continue;
                };
                with_raised(|raised| {
                    raised.tabs.remove(&id);
                    raised.by_key.retain(|_, raised_id| *raised_id != id);
                });
            },
            _ => {},
        }
    }
}

/// Raise a desktop notification, for a page that notified while Heion was
/// not the window in front. Clicking it brings back the tab that raised it.
pub fn notify(outgoing: crate::system_notifications::Outgoing) {
    let _ = std::thread::Builder::new()
        .name("heion-notify".into())
        .spawn(move || {
            let Some(connection) = notify_connection() else {
                return;
            };
            static FRESH: AtomicU64 = AtomicU64::new(1);
            let key = crate::system_notifications::identifier(
                outgoing.tab,
                &outgoing.tag,
                FRESH.fetch_add(1, Ordering::Relaxed),
            );
            let replaces = with_raised(|raised| raised.by_key.get(&key).copied().unwrap_or(0));
            let sent = (|| -> zbus::Result<u32> {
                let notifications = notifications_proxy(connection)?;
                let mut hints: HashMap<&str, Value<'_>> = HashMap::new();
                hints.insert("desktop-entry", Value::from(APP_ID));
                if outgoing.silent {
                    hints.insert("suppress-sound", Value::from(true));
                }
                // The server shows one picture: the page's image if it sent
                // one, else its icon.
                if let Some(picture) = outgoing.image.as_ref().or(outgoing.icon.as_ref()) {
                    hints.insert("image-data", image_data(picture));
                }
                let show_tab = crate::l10n::text("notification-show-tab");
                let actions = vec!["default", show_tab];
                notifications.call(
                    "Notify",
                    &(
                        heion_core::APP_NAME,
                        replaces,
                        "heion",
                        outgoing.title.as_str(),
                        outgoing.body.as_str(),
                        actions,
                        hints,
                        -1_i32,
                    ),
                )
            })();
            match sent {
                Ok(id) => with_raised(|raised| {
                    raised.by_key.insert(key, id);
                    raised.tabs.insert(id, outgoing.tab);
                }),
                Err(error) => log::info!("could not raise a desktop notification: {error}"),
            }
        });
}

/// Raise one of Heion's own desktop notifications, such as an update being
/// ready. It belongs to no tab, so it has no action.
pub fn notify_heion(title: &str, body: &str) {
    let (title, body) = (title.to_owned(), body.to_owned());
    let _ = std::thread::Builder::new()
        .name("heion-notify".into())
        .spawn(move || {
            let Some(connection) = notify_connection() else {
                return;
            };
            let sent = (|| -> zbus::Result<u32> {
                let notifications = notifications_proxy(connection)?;
                let mut hints: HashMap<&str, Value<'_>> = HashMap::new();
                hints.insert("desktop-entry", Value::from(APP_ID));
                let actions: Vec<&str> = Vec::new();
                notifications.call(
                    "Notify",
                    &(
                        heion_core::APP_NAME,
                        0_u32,
                        "heion",
                        title.as_str(),
                        body.as_str(),
                        actions,
                        hints,
                        -1_i32,
                    ),
                )
            })();
            if let Err(error) = sent {
                log::info!("could not raise a desktop notification: {error}");
            }
        });
}

/// A picture as the notification spec's `image-data` hint: width, height,
/// row stride, alpha, bits per sample, channels, then the pixels.
fn image_data(picture: &crate::system_notifications::Picture) -> Value<'static> {
    let width = i32::try_from(picture.width).unwrap_or(0);
    let height = i32::try_from(picture.height).unwrap_or(0);
    Value::from(zbus::zvariant::Structure::from((
        width,
        height,
        width.saturating_mul(4),
        true,
        8_i32,
        4_i32,
        picture.rgba.clone(),
    )))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn button_layouts() {
        assert_eq!(
            parse_button_layout("appmenu:close"),
            (vec![], vec![Button::Close])
        );
        assert_eq!(
            parse_button_layout("close,minimize,maximize:"),
            (
                vec![Button::Close, Button::Minimize, Button::Maximize],
                vec![]
            )
        );
        assert_eq!(
            parse_button_layout("icon:minimize,spacer,maximize,close"),
            (
                vec![],
                vec![Button::Minimize, Button::Maximize, Button::Close]
            )
        );
    }

    #[test]
    fn fonts() {
        assert_eq!(
            parse_gnome_font("Adwaita Sans 11"),
            Some(("Adwaita Sans".to_owned(), 11.0))
        );
        assert_eq!(
            parse_kde_font("Noto Sans,10,-1,5,400,0,0,0,0,0,0,0,0,0,0,1"),
            Some(("Noto Sans".to_owned(), 10.0))
        );
        assert_eq!(parse_gnome_font("Cantarell"), None);
    }

    #[test]
    fn accents() {
        let colour = Value::from((0.2_f64, 0.4_f64, 1.0_f64));
        assert_eq!(accent(&colour), Some([51, 102, 255]));
        let unset = Value::from((-1.0_f64, -1.0_f64, -1.0_f64));
        assert_eq!(accent(&unset), None);
    }
}
