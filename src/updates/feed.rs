//! Updates on Linux and Windows, where there is no Sparkle.
//!
//! Each release publishes `heion-linux-feed.json` and
//! `heion-windows-feed.json` beside its packages: the
//! version, its notes, and the name, size and SHA-256 of every package. The
//! release signs the feed with the same Ed25519 key that signs the macOS
//! feeds, and this build carries the public half. A feed whose signature does
//! not verify is ignored, and the package digests come from the signed feed,
//! so a package is trusted only if the feed vouches for it.
//!
//! What happens next depends on how this copy was installed:
//!
//! - An AppImage downloads its successor beside itself and swaps it in place,
//!   so the next start is the new version. This needs no password and can
//!   happen on its own.
//! - A `.deb` or `.rpm` downloads its successor and asks the system to install
//!   it through polkit, which asks for the administrator password. It only
//!   ever does that when asked.
//! - A Flatpak bundle, a snap or the tarball cannot replace itself, so those
//!   copies say a new version exists and point at the download.
//! - A copy from Flathub or the Snap Store leaves updates to its store, and
//!   never checks the feed.
//!
//! On Windows:
//!
//! - An MSIX hands its successor to Windows, which registers it as soon as
//!   Heion quits. No password, so it can happen on its own.
//! - The NSIS install downloads its successor's setup, and Restart to Update
//!   runs it silently once Heion has quit, and it starts Heion again.
//! - The zip says a new version exists and points at the download.

use std::ffi::OsString;
use std::io::Write as _;
use std::path::{Path, PathBuf};
#[cfg(target_os = "linux")]
use std::process::Command;
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use base64::Engine as _;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use winit::event_loop::EventLoopProxy;

use super::{Preference, Snapshot, Status};
use crate::WakerEvent;

type Proxy = EventLoopProxy<WakerEvent>;

/// The feed of the newest release. GitHub redirects `latest` to its tag.
#[cfg(target_os = "linux")]
const FEED: &str = "https://github.com/Goddv/Heion/releases/latest/download/heion-linux-feed.json";
#[cfg(target_os = "windows")]
const FEED: &str =
    "https://github.com/Goddv/Heion/releases/latest/download/heion-windows-feed.json";
/// Packages may only come from Heion's own releases.
const DOWNLOADS: &str = "https://github.com/Goddv/Heion/releases/download/";
/// The release key, base64, set by the release build. Without it this copy
/// cannot tell a real update from a forged one, so it does not update.
const PUBLIC_KEY: Option<&str> = option_env!("HEION_UPDATE_PUBLIC_KEY");
/// The first automatic check waits for the window to settle.
const FIRST_CHECK: Duration = Duration::from_secs(20);
const FEED_LIMIT: usize = 1024 * 1024;
const DOWNLOAD_TIMEOUT: Duration = Duration::from_secs(30 * 60);

/// How this copy of Heion was installed.
#[cfg(target_os = "linux")]
#[derive(Clone, Debug, PartialEq)]
enum Install {
    AppImage(PathBuf),
    Deb(PathBuf),
    Rpm(PathBuf),
    Flatpak,
    Snap,
    Tarball,
}

#[cfg(target_os = "linux")]
impl Install {
    fn detect() -> Self {
        if let Some(path) = std::env::var_os("APPIMAGE").map(PathBuf::from) {
            return Self::AppImage(path);
        }
        if std::env::var_os("FLATPAK_ID").is_some() || Path::new("/.flatpak-info").exists() {
            return Self::Flatpak;
        }
        if std::env::var_os("SNAP").is_some() {
            return Self::Snap;
        }
        let Ok(executable) = std::env::current_exe() else {
            return Self::Tarball;
        };
        let owned = |program: &str, flag: &str| {
            Command::new(program)
                .arg(flag)
                .arg(&executable)
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .status()
                .is_ok_and(|status| status.success())
        };
        if owned("dpkg-query", "-S") {
            Self::Deb(executable)
        } else if owned("rpm", "-qf") {
            Self::Rpm(executable)
        } else {
            Self::Tarball
        }
    }

    /// Whether a store installed this copy and keeps it up to date. A snap
    /// installed from a file has a revision starting with `x`; the store's
    /// are plain numbers. The Flatpak bundle on GitHub says it came from
    /// there in `HEION_UPDATES`, which a Flathub build does not set.
    fn from_store(&self) -> bool {
        match self {
            Self::Flatpak => std::env::var_os("HEION_UPDATES").is_none_or(|from| from != "github"),
            Self::Snap => std::env::var("SNAP_REVISION")
                .is_ok_and(|revision| !revision.is_empty() && !revision.starts_with('x')),
            _ => false,
        }
    }

    /// The `format` this install takes from the feed.
    fn format(&self) -> &'static str {
        match self {
            Self::AppImage(_) => "appimage",
            Self::Deb(_) => "deb",
            Self::Rpm(_) => "rpm",
            Self::Flatpak => "flatpak",
            Self::Snap => "snap",
            Self::Tarball => "tarball",
        }
    }

    fn installs_itself(&self) -> bool {
        self.relaunch_path().is_some()
    }

    /// Keep the path detected at startup. After apt or dnf replaces the
    /// running binary, /proc/self/exe can point at a backup or end in
    /// " (deleted)". For AppImage, start the image outside its temporary mount.
    fn relaunch_path(&self) -> Option<&Path> {
        match self {
            Self::AppImage(path) | Self::Deb(path) | Self::Rpm(path) => Some(path),
            Self::Flatpak | Self::Snap | Self::Tarball => None,
        }
    }

    /// Whether an update can go in without asking anyone anything, and so
    /// may when "install automatically" is on.
    fn installs_quietly(&self) -> bool {
        matches!(self, Self::AppImage(_))
    }
}

/// How this copy of Heion was installed.
#[cfg(target_os = "windows")]
#[derive(Clone, Debug, PartialEq)]
enum Install {
    /// From the MSIX, under `WindowsApps`. The folder's name, as in
    /// `app.heion.browser_0.2.6.1_x64__abcd1234`, gives the package family.
    Msix { family: String },
    /// By the NSIS installer, which leaves its uninstaller beside the exe.
    Nsis,
    /// Unpacked from the zip, wherever.
    Zip,
}

#[cfg(target_os = "windows")]
impl Install {
    fn detect() -> Self {
        let Ok(executable) = std::env::current_exe() else {
            return Self::Zip;
        };
        let folder = executable.parent();
        let packaged = folder
            .and_then(Path::parent)
            .and_then(Path::file_name)
            .is_some_and(|name| name.eq_ignore_ascii_case("WindowsApps"));
        if packaged
            && let Some(family) = folder
                .and_then(Path::file_name)
                .and_then(|name| name.to_str())
                .and_then(package_family)
        {
            return Self::Msix { family };
        }
        if folder.is_some_and(|folder| folder.join("uninstall.exe").is_file()) {
            Self::Nsis
        } else {
            Self::Zip
        }
    }

    fn format(&self) -> &'static str {
        match self {
            Self::Msix { .. } => "msix",
            Self::Nsis => "nsis",
            Self::Zip => "zip",
        }
    }

    fn installs_itself(&self) -> bool {
        matches!(self, Self::Msix { .. } | Self::Nsis)
    }

    /// Windows copies all come from GitHub.
    fn from_store(&self) -> bool {
        false
    }

    /// The MSIX is registered by Windows as Heion quits, with nothing to ask.
    /// The NSIS update runs only through Restart to Update.
    fn installs_quietly(&self) -> bool {
        matches!(self, Self::Msix { .. })
    }
}

/// `Name_PublisherId` from a package folder named
/// `Name_Version_Architecture_ResourceId_PublisherId`.
#[cfg(target_os = "windows")]
fn package_family(folder: &str) -> Option<String> {
    let (name, _) = folder.split_once('_')?;
    let (_, publisher) = folder.rsplit_once('_')?;
    (!name.is_empty() && !publisher.is_empty()).then(|| format!("{name}_{publisher}"))
}

#[derive(Clone, Deserialize)]
struct Feed {
    version: String,
    #[serde(default)]
    notes: String,
    /// Where the packages are, `https://github.com/Goddv/Heion/releases/download/<tag>/`.
    base: String,
    assets: Vec<Asset>,
}

#[derive(Clone, Deserialize)]
struct Asset {
    name: String,
    format: String,
    arch: String,
    size: u64,
    sha256: String,
}

/// The choices in Settings, kept for the whole app rather than per profile.
#[derive(Serialize, Deserialize)]
#[serde(default)]
struct Preferences {
    automatic_checks: bool,
    automatic_install: bool,
    check_interval: u32,
    system_notifications: bool,
    /// One reminder for `announced`, in seconds since the epoch. Zero means none.
    remind_after: u64,
    last_check: u64,
    /// The last version the user was told about, so each is announced once.
    announced: String,
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            automatic_checks: true,
            automatic_install: false,
            check_interval: 86_400,
            system_notifications: true,
            remind_after: 0,
            last_check: 0,
            announced: String::new(),
        }
    }
}

impl Preferences {
    /// A specific request to be reminded also works with weekly checks or
    /// with automatic checks off. A failed fetch leaves the reminder armed
    /// but must never put the worker in a zero-delay retry loop.
    fn next_check(&self) -> Option<u64> {
        let regular = self.automatic_checks.then(|| {
            self.last_check
                .saturating_add(u64::from(self.check_interval))
        });
        if self.remind_after == 0 {
            return regular;
        }
        let reminder = if self.last_check >= self.remind_after {
            self.last_check.saturating_add(3_600)
        } else {
            self.remind_after
        };
        Some(regular.map_or(reminder, |due| due.min(reminder)))
    }

    fn should_announce(&mut self, version: &str, asked: bool, at: u64) -> bool {
        if self.announced == version {
            if self.remind_after == 0 {
                return asked;
            }
            if self.remind_after > at {
                return false;
            }
        }
        // A due reminder is delivered once. A different version supersedes
        // the reminder and deserves its own notice immediately.
        self.remind_after = 0;
        version.clone_into(&mut self.announced);
        true
    }

    fn path() -> Option<PathBuf> {
        Some(dirs::config_dir()?.join("heion").join("updates.json"))
    }

    fn load() -> Self {
        Self::path()
            .and_then(|path| std::fs::read(path).ok())
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default()
    }

    fn save(&self) {
        let Some(path) = Self::path() else {
            return;
        };
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        if let Ok(json) = serde_json::to_vec_pretty(self) {
            let _ = std::fs::write(path, json);
        }
    }
}

struct State {
    status: Status,
    preferences: Preferences,
    /// The newer release and the package for this install, once found.
    found: Option<(Feed, Asset)>,
    /// A version to announce in the window, taken by the next snapshot.
    notice: String,
    /// The downloaded installer Restart to Update runs (NSIS only).
    #[cfg_attr(not(target_os = "windows"), expect(dead_code, reason = "NSIS only"))]
    staged: Option<PathBuf>,
}

enum Request {
    Check,
    Install,
    Configure(Preference),
}

pub(crate) struct Updater {
    state: Arc<Mutex<State>>,
    requests: Sender<Request>,
    install: Install,
}

impl Updater {
    pub fn install(proxy: Proxy) -> Option<Self> {
        let key = decode_key()?;
        let install = Install::detect();
        log::info!("updates: installed as {}", install.format());
        let from_store = install.from_store();
        let state = Arc::new(Mutex::new(State {
            status: if from_store {
                Status::Store
            } else {
                Status::Idle
            },
            preferences: Preferences::load(),
            found: None,
            notice: String::new(),
            staged: None,
        }));
        let (requests, receiver) = mpsc::channel();
        if from_store {
            // The store updates this copy; nothing here checks or installs,
            // so requests go nowhere.
            log::info!("updates: left to the store");
            return Some(Self {
                state,
                requests,
                install,
            });
        }
        let worker = Worker {
            state: state.clone(),
            proxy,
            key,
            install: install.clone(),
        };
        std::thread::Builder::new()
            .name("heion-updates".into())
            .spawn(move || worker.run(&receiver))
            .ok()?;
        Some(Self {
            state,
            requests,
            install,
        })
    }

    pub fn snapshot(&self) -> Snapshot {
        let mut state = lock(&self.state);
        let notice = std::mem::take(&mut state.notice);
        let preferences = &state.preferences;
        let (version, notes, bytes) = state
            .found
            .as_ref()
            .map(|(feed, asset)| (feed.version.clone(), feed.notes.clone(), asset.size))
            .unwrap_or_default();
        Snapshot {
            status: state.status,
            can_check: !matches!(
                state.status,
                Status::Checking | Status::Downloading | Status::Installing
            ),
            automatic_checks: preferences.automatic_checks,
            // Only an install that asks for nothing can update on its own.
            automatic_install: preferences.automatic_install && self.install.installs_quietly(),
            check_interval: preferences.check_interval,
            system_notifications: preferences.system_notifications,
            notifications_blocked: false,
            reminder_scheduled: preferences.remind_after > now(),
            notice_version: notice,
            open_updates: false,
            version,
            notes,
            bytes,
            can_install: state.status == Status::Available && self.install.installs_itself(),
            can_restart: state.status == Status::Installed,
            full_download: true,
            automatic_install_available: self.install.installs_quietly(),
        }
    }

    pub fn check(&self) {
        let _ = self.requests.send(Request::Check);
    }

    pub fn install_now(&self) {
        let _ = self.requests.send(Request::Install);
    }

    pub fn configure(&self, preference: Preference) {
        let _ = self.requests.send(Request::Configure(preference));
    }

    #[cfg(target_os = "linux")]
    pub fn relaunch_target(&self) -> Option<(PathBuf, Vec<OsString>)> {
        self.install
            .relaunch_path()
            .map(|path| (path.to_owned(), Vec::new()))
    }

    /// On Windows: the NSIS setup that was downloaded, silently, told to
    /// start Heion when it is done; the MSIX through the Start menu's entry,
    /// once Windows has registered the new version.
    #[cfg(target_os = "windows")]
    pub fn relaunch_target(&self) -> Option<(PathBuf, Vec<OsString>)> {
        match &self.install {
            Install::Nsis => {
                let setup = lock(&self.state).staged.clone()?;
                let folder = std::env::current_exe().ok()?.parent()?.to_path_buf();
                let mut target = OsString::from("/D=");
                target.push(folder.as_os_str());
                // /D= must come last and unquoted: it is how NSIS takes a
                // path with spaces.
                Some((setup, vec!["/S".into(), "/RELAUNCH".into(), target]))
            },
            Install::Msix { family } => Some((
                PathBuf::from("explorer.exe"),
                vec![format!("shell:AppsFolder\\{family}!Heion").into()],
            )),
            Install::Zip => std::env::current_exe().ok().map(|path| (path, Vec::new())),
        }
    }
}

struct Worker {
    state: Arc<Mutex<State>>,
    proxy: Proxy,
    key: Vec<u8>,
    install: Install,
}

impl Worker {
    fn run(self, requests: &mpsc::Receiver<Request>) {
        let mut first = true;
        loop {
            let wait = self.until_next_check(first);
            let request = match wait {
                Some(wait) => match requests.recv_timeout(wait) {
                    Ok(request) => Some(request),
                    Err(RecvTimeoutError::Timeout) => None,
                    Err(RecvTimeoutError::Disconnected) => return,
                },
                None => match requests.recv() {
                    Ok(request) => Some(request),
                    Err(_) => return,
                },
            };
            match request {
                None => {
                    first = false;
                    self.check(false);
                },
                Some(Request::Check) => {
                    first = false;
                    self.check(true);
                },
                Some(Request::Install) => self.install(),
                Some(Request::Configure(preference)) => self.configure(preference),
            }
        }
    }

    /// How long until the next periodic check or requested reminder.
    fn until_next_check(&self, first: bool) -> Option<Duration> {
        let state = lock(&self.state);
        if matches!(state.status, Status::Installed | Status::Installing) {
            return None;
        }
        let due = state.preferences.next_check()?;
        let wait = Duration::from_secs(due.saturating_sub(now()));
        Some(if first { wait.max(FIRST_CHECK) } else { wait })
    }

    fn set(&self, status: Status) {
        lock(&self.state).status = status;
        self.wake();
    }

    fn wake(&self) {
        let _ = self.proxy.send_event(WakerEvent::UpdaterChanged);
    }

    fn check(&self, asked: bool) {
        if matches!(
            lock(&self.state).status,
            Status::Downloading | Status::Installing | Status::Installed
        ) {
            return;
        }
        self.set(Status::Checking);
        let result = self.fetch_feed();
        let automatic = {
            let mut state = lock(&self.state);
            let checked_at = now();
            state.preferences.last_check = checked_at;
            match result {
                Err(error) => {
                    log::warn!("updates: {error}");
                    state.status = Status::Failed;
                    state.found = None;
                    false
                },
                Ok(feed) if !newer(&feed.version, &super::installed_version()) => {
                    state.preferences.remind_after = 0;
                    state.status = Status::Current;
                    state.found = None;
                    false
                },
                Ok(feed) => {
                    let asset = feed
                        .assets
                        .iter()
                        .find(|asset| {
                            asset.format == self.install.format()
                                && asset.arch == std::env::consts::ARCH
                        })
                        .cloned();
                    match asset {
                        None => {
                            state.preferences.remind_after = 0;
                            state.status = Status::NoCompatible;
                            state.found = None;
                            false
                        },
                        Some(asset) => {
                            state.status = if self.install.installs_itself() {
                                Status::Available
                            } else {
                                Status::Manual
                            };
                            let version = feed.version.clone();
                            state.found = Some((feed, asset));
                            let preferences = &mut state.preferences;
                            if preferences.should_announce(&version, asked, checked_at) {
                                if !asked && preferences.system_notifications {
                                    notify(&version);
                                }
                                state.notice = version;
                            }
                            !asked
                                && state.preferences.automatic_checks
                                && state.preferences.automatic_install
                                && self.install.installs_quietly()
                        },
                    }
                },
            }
        };
        lock(&self.state).preferences.save();
        self.wake();
        if automatic {
            self.install();
        }
    }

    fn fetch_feed(&self) -> Result<Feed, String> {
        let body = heion_core::net::get(FEED, "application/json", FEED_LIMIT)?.body;
        let signature = heion_core::net::get(&format!("{FEED}.sig"), "text/plain", 4096)?.body;
        let signature = base64::engine::general_purpose::STANDARD
            .decode(String::from_utf8_lossy(&signature).trim())
            .map_err(|error| format!("the feed signature is not base64: {error}"))?;
        aws_lc_rs::signature::UnparsedPublicKey::new(&aws_lc_rs::signature::ED25519, &self.key)
            .verify(&body, &signature)
            .map_err(|_| "the feed signature does not verify".to_owned())?;
        let feed: Feed =
            serde_json::from_slice(&body).map_err(|error| format!("unreadable feed: {error}"))?;
        if !feed.base.starts_with(DOWNLOADS) || !feed.base.ends_with('/') {
            return Err(format!(
                "the feed points somewhere unexpected: {}",
                feed.base
            ));
        }
        Ok(feed)
    }

    fn install(&self) {
        let Some((feed, asset)) = lock(&self.state).found.clone() else {
            return;
        };
        if !self.install.installs_itself() {
            return;
        }
        self.set(Status::Downloading);
        let outcome = self.download(&feed, &asset).and_then(|package| {
            self.set(Status::Installing);
            self.apply(&package)
        });
        match outcome {
            Ok(()) => self.set(Status::Installed),
            Err(Failure::Manual(reason)) => {
                log::warn!("updates: {reason}");
                self.set(Status::Manual);
            },
            Err(Failure::Error(reason)) => {
                log::warn!("updates: {reason}");
                self.set(Status::Failed);
            },
            Err(Failure::Declined) => self.set(Status::Available),
        }
    }

    /// Fetch the package and check it against the signed feed.
    fn download(&self, feed: &Feed, asset: &Asset) -> Result<PathBuf, Failure> {
        if asset.name.contains('/') || asset.name.starts_with('.') {
            return Err(Failure::Error(format!("bad package name {}", asset.name)));
        }
        let folder = match &self.install {
            // Beside the AppImage, so the swap is a rename within one folder.
            #[cfg(target_os = "linux")]
            Install::AppImage(path) => path
                .parent()
                .map(Path::to_path_buf)
                .ok_or_else(|| Failure::Manual("the AppImage has no folder".into()))?,
            _ => dirs::cache_dir()
                .map(|cache| cache.join("heion").join("updates"))
                .ok_or_else(|| Failure::Error("no cache folder".into()))?,
        };
        std::fs::create_dir_all(&folder)
            .map_err(|error| Failure::Error(format!("{}: {error}", folder.display())))?;
        let limit = usize::try_from(asset.size)
            .map_err(|_| Failure::Error("package too large".into()))?
            + 1;
        let url = format!("{}{}", feed.base, asset.name);
        let body = heion_core::net::get_with_timeout(
            &url,
            "application/octet-stream",
            limit,
            DOWNLOAD_TIMEOUT,
        )
        .map_err(Failure::Error)?
        .body;
        if body.len() as u64 != asset.size {
            return Err(Failure::Error(format!(
                "{} is {} bytes, the feed says {}",
                asset.name,
                body.len(),
                asset.size
            )));
        }
        let digest = Sha256::digest(&body)
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect::<String>();
        if !digest.eq_ignore_ascii_case(&asset.sha256) {
            return Err(Failure::Error(format!(
                "{} does not match the signed feed",
                asset.name
            )));
        }
        let path = match &self.install {
            #[cfg(target_os = "linux")]
            Install::AppImage(_) => folder.join(format!(".{}.part", asset.name)),
            _ => folder.join(&asset.name),
        };
        let written = (|| -> std::io::Result<()> {
            let mut file = std::fs::File::create(&path)?;
            file.write_all(&body)?;
            file.sync_all()
        })();
        written.map_err(|error| match &self.install {
            // A folder this user cannot write to: the AppImage was put
            // somewhere shared, and only its owner can replace it.
            #[cfg(target_os = "linux")]
            Install::AppImage(_) if error.kind() == std::io::ErrorKind::PermissionDenied => {
                Failure::Manual(format!("cannot write beside the AppImage: {error}"))
            },
            _ => Failure::Error(format!("{}: {error}", path.display())),
        })?;
        Ok(path)
    }

    #[cfg(target_os = "linux")]
    fn apply(&self, package: &Path) -> Result<(), Failure> {
        match &self.install {
            Install::AppImage(current) => {
                use std::os::unix::fs::PermissionsExt as _;
                let swap = || -> std::io::Result<()> {
                    std::fs::set_permissions(package, std::fs::Permissions::from_mode(0o755))?;
                    std::fs::rename(package, current)
                };
                swap().map_err(|error| {
                    let _ = std::fs::remove_file(package);
                    Failure::Error(format!("could not replace {}: {error}", current.display()))
                })
            },
            Install::Deb(_) => system_install(&["apt-get", "install", "-y"], package),
            Install::Rpm(_) => system_install(&["dnf", "install", "-y"], package),
            _ => Err(Failure::Manual("this install cannot update itself".into())),
        }
    }

    #[cfg(target_os = "windows")]
    fn apply(&self, package: &Path) -> Result<(), Failure> {
        match &self.install {
            // Staged now, registered by Windows the moment Heion quits: the
            // same package identity and publisher, so it is an update rather
            // than a second Heion.
            Install::Msix { .. } => {
                // The path goes in the environment: `-Command` joins what
                // follows it into the script, so `$args` would stay empty.
                let status = std::process::Command::new("powershell.exe")
                    .args([
                        "-NoProfile",
                        "-NonInteractive",
                        "-Command",
                        "Add-AppxPackage -Path $env:HEION_UPDATE_PACKAGE \
                         -DeferRegistrationWhenPackagesAreInUse -ErrorAction Stop",
                    ])
                    .env("HEION_UPDATE_PACKAGE", package)
                    .creation_flags(CREATE_NO_WINDOW)
                    .status()
                    .map_err(|error| Failure::Error(format!("powershell: {error}")))?;
                if status.success() {
                    Ok(())
                } else {
                    Err(Failure::Error(format!(
                        "Add-AppxPackage exited with {status}"
                    )))
                }
            },
            // Run by Restart to Update, once this exe is no longer in use.
            Install::Nsis => {
                lock(&self.state).staged = Some(package.to_path_buf());
                Ok(())
            },
            Install::Zip => Err(Failure::Manual("the zip cannot update itself".into())),
        }
    }

    fn configure(&self, preference: Preference) {
        {
            let mut state = lock(&self.state);
            let preferences = &mut state.preferences;
            match preference {
                Preference::AutomaticChecks(enabled) => preferences.automatic_checks = enabled,
                Preference::AutomaticInstall(enabled) => preferences.automatic_install = enabled,
                Preference::CheckInterval(seconds) => {
                    preferences.check_interval = seconds.max(3_600);
                },
                Preference::SystemNotifications(enabled) => {
                    preferences.system_notifications = enabled;
                },
                Preference::RemindTomorrow => preferences.remind_after = now() + 86_400,
            }
            preferences.save();
        }
        self.wake();
    }
}

enum Failure {
    /// This copy cannot install the update; the user downloads it.
    Manual(String),
    Error(String),
    /// The user closed the password prompt.
    #[cfg_attr(not(target_os = "linux"), expect(dead_code, reason = "polkit only"))]
    Declined,
}

/// Keep the PowerShell the MSIX update runs through out of sight.
#[cfg(target_os = "windows")]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;
#[cfg(target_os = "windows")]
use std::os::windows::process::CommandExt as _;

/// Install a package through polkit, which asks for the password.
#[cfg(target_os = "linux")]
fn system_install(command: &[&str], package: &Path) -> Result<(), Failure> {
    let status = Command::new("pkexec")
        .args(command)
        .arg(package)
        .status()
        .map_err(|error| Failure::Manual(format!("pkexec is unavailable: {error}")))?;
    match status.code() {
        Some(0) => {
            let _ = std::fs::remove_file(package);
            Ok(())
        },
        // pkexec's codes for a dismissed or refused authentication.
        Some(126 | 127) => Err(Failure::Declined),
        _ => Err(Failure::Error(format!(
            "{} exited with {status}",
            command.join(" ")
        ))),
    }
}

#[cfg(target_os = "linux")]
fn notify(version: &str) {
    crate::freedesktop::notify_heion(
        crate::l10n::text("updates-notification-title"),
        &crate::l10n::message("updates-notification-body", [("version", version.into())]),
    );
}

/// Windows has no notifications from Heion yet; the notice in the window
/// still shows.
#[cfg(target_os = "windows")]
fn notify(_version: &str) {}

fn decode_key() -> Option<Vec<u8>> {
    let key = base64::engine::general_purpose::STANDARD
        .decode(PUBLIC_KEY?.trim())
        .ok()?;
    (key.len() == 32).then_some(key)
}

fn lock(state: &Mutex<State>) -> MutexGuard<'_, State> {
    state
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_secs())
}

/// Whether dotted version `candidate` is newer than `installed`.
fn newer(candidate: &str, installed: &str) -> bool {
    let parts = |version: &str| -> Vec<u64> {
        version
            .split(['.', '+', '-'])
            .map_while(|part| part.parse().ok())
            .collect()
    };
    parts(candidate) > parts(installed)
}

#[cfg(test)]
mod tests {
    use super::{Preferences, newer};

    #[cfg(target_os = "linux")]
    #[test]
    fn restart_uses_the_install_path_saved_before_replacement() {
        use super::{Install, Path};

        let binary = Path::new("/usr/lib/heion/heion");
        let image = Path::new("/home/test/Applications/Heion Browser.AppImage");
        for install in [Install::Deb(binary.into()), Install::Rpm(binary.into())] {
            assert_eq!(install.relaunch_path(), Some(binary));
            assert!(!install.installs_quietly());
        }
        assert_eq!(Install::AppImage(image.into()).relaunch_path(), Some(image));
        for install in [Install::Flatpak, Install::Snap, Install::Tarball] {
            assert!(install.relaunch_path().is_none());
        }
    }

    #[test]
    fn reminder_survives_restart_and_repeats_a_notice_once() {
        let mut prefs = Preferences {
            check_interval: 604_800,
            last_check: 100,
            ..Preferences::default()
        };
        assert!(prefs.should_announce("0.3.0", false, 100));
        prefs.remind_after = 86_500;
        let saved = serde_json::to_vec(&prefs).unwrap();
        let mut prefs: Preferences = serde_json::from_slice(&saved).unwrap();
        assert_eq!(prefs.next_check(), Some(86_500));
        assert!(!prefs.should_announce("0.3.0", false, 86_499));
        assert!(prefs.should_announce("0.3.0", false, 86_500));
        assert!(!prefs.should_announce("0.3.0", false, 86_501));
        assert_eq!(prefs.remind_after, 0);
    }

    #[test]
    fn reminder_retries_after_failure_without_enabling_periodic_checks() {
        let mut prefs = Preferences {
            automatic_checks: false,
            announced: "0.3.0".into(),
            remind_after: 86_500,
            ..Preferences::default()
        };
        assert_eq!(prefs.next_check(), Some(86_500));
        prefs.last_check = 86_501;
        assert_eq!(prefs.next_check(), Some(90_101));
        assert!(prefs.should_announce("0.3.0", false, 90_101));
        assert_eq!(prefs.next_check(), None);
    }

    #[test]
    fn a_new_release_supersedes_a_pending_reminder() {
        let mut prefs = Preferences {
            announced: "0.3.0".into(),
            remind_after: 86_500,
            ..Preferences::default()
        };
        assert!(prefs.should_announce("0.3.1", false, 200));
        assert_eq!(prefs.remind_after, 0);
        assert!(!prefs.should_announce("0.3.1", false, 201));
    }

    #[cfg(target_os = "windows")]
    #[test]
    fn reads_the_package_family_from_its_folder() {
        assert_eq!(
            super::package_family("app.heion.browser_0.2.6.1_x64__abcd1234efgh").as_deref(),
            Some("app.heion.browser_abcd1234efgh")
        );
    }

    #[test]
    fn compares_versions_part_by_part() {
        assert!(newer("0.2.6", "0.2.5"));
        assert!(newer("0.10.0", "0.9.9"));
        assert!(newer("0.2.5.1", "0.2.5"));
        assert!(!newer("0.2.5", "0.2.5"));
        assert!(!newer("0.2.4", "0.2.5"));
    }
}
