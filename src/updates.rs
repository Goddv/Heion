//! Snapshot of the updater for the Settings and Updates pages: Sparkle on
//! macOS, Heion's own signed feed on Linux.

use serde::Deserialize;

#[derive(Clone, Copy, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Status {
    #[default]
    Unavailable,
    InstallRequired,
    Idle,
    Checking,
    Current,
    Available,
    Downloading,
    Staging,
    Ready,
    Installing,
    Manual,
    NoCompatible,
    Failed,
    /// Installed in place; a restart starts the new version. Linux only:
    /// Sparkle installs as Heion quits.
    Installed,
    /// Installed from Flathub or the Snap Store, which keep it up to date.
    Store,
}

#[derive(Clone, Copy, Debug)]
#[cfg_attr(
    not(any(target_os = "macos", target_os = "linux", target_os = "windows")),
    expect(dead_code, reason = "the values are read only by an updater")
)]
pub(crate) enum Preference {
    AutomaticChecks(bool),
    AutomaticInstall(bool),
    CheckInterval(u32),
    SystemNotifications(bool),
    RemindTomorrow,
}

pub(crate) const CHECK_INTERVALS: [(u32, &str); 4] = [
    (3_600, "updates-hourly"),
    (21_600, "updates-six-hours"),
    (86_400, "updates-daily"),
    (604_800, "updates-weekly"),
];

pub(crate) fn check_interval_label(seconds: u32) -> &'static str {
    CHECK_INTERVALS
        .iter()
        .find(|(interval, _)| *interval == seconds)
        .map_or("updates-custom-interval", |(_, label)| label)
}

#[derive(Default, Deserialize)]
pub(crate) struct Snapshot {
    pub status: Status,
    pub can_check: bool,
    pub automatic_checks: bool,
    pub automatic_install: bool,
    pub check_interval: u32,
    pub system_notifications: bool,
    pub notifications_blocked: bool,
    pub reminder_scheduled: bool,
    // What the updater asks the window to show.
    #[cfg_attr(
        not(any(target_os = "macos", target_os = "linux", target_os = "windows")),
        expect(dead_code, reason = "read only when an updater changes")
    )]
    pub notice_version: String,
    #[cfg_attr(
        not(any(target_os = "macos", target_os = "linux", target_os = "windows")),
        expect(dead_code, reason = "read only when an updater changes")
    )]
    pub open_updates: bool,
    pub version: String,
    pub notes: String,
    pub bytes: u64,
    // Sparkle shows its own install prompts. The Linux updater has the window
    // offer these instead, and macOS leaves them false.
    /// The update can be installed now, from the window.
    #[serde(default)]
    pub can_install: bool,
    /// The update is installed and a restart starts it.
    #[serde(default)]
    pub can_restart: bool,
    /// `bytes` is the whole package rather than an incremental patch.
    #[serde(default)]
    pub full_download: bool,
    /// Whether "install automatically" applies to this copy at all.
    #[serde(default = "available")]
    pub automatic_install_available: bool,
}

fn available() -> bool {
    true
}

impl Snapshot {
    pub fn enabled(&self) -> bool {
        !matches!(
            self.status,
            Status::Unavailable | Status::InstallRequired | Status::Store
        )
    }

    pub fn label(&self) -> &'static str {
        crate::l10n::text(match self.status {
            Status::Unavailable => "updates-unavailable",
            Status::InstallRequired => "updates-install-required",
            Status::Idle => "updates-idle",
            Status::Checking => "updates-checking",
            Status::Current => "updates-current",
            Status::Available => "updates-available",
            Status::Downloading => "updates-downloading",
            Status::Staging => "updates-staging",
            Status::Ready => "updates-ready",
            Status::Installing => "updates-installing",
            Status::Manual => "updates-manual",
            Status::NoCompatible => "updates-no-compatible",
            Status::Failed => "updates-failed",
            Status::Installed => "updates-installed-restart",
            Status::Store => "updates-store",
        })
    }
}

pub(crate) fn installed_version() -> String {
    env!("CARGO_PKG_VERSION").replace('+', ".")
}

#[cfg(target_os = "macos")]
mod macos;

#[cfg(target_os = "macos")]
pub(crate) use macos::Updater;

#[cfg(any(target_os = "linux", target_os = "windows"))]
mod feed;

#[cfg(any(target_os = "linux", target_os = "windows"))]
pub(crate) use feed::Updater;
