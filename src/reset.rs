//! Erasing everything Heion keeps and starting again from the first-run setup.
//!
//! The erase itself happens at the next launch rather than at quit. The engine
//! writes its cookie jar and storage while it shuts down, so files removed
//! during shutdown could be written again a moment later. Instead, choosing
//! **Erase Everything** leaves a marker in the profile, quits, and reopens
//! Heion once this process has exited. The new process finds the marker
//! before anything opens a file in the profile and removes it all.

use std::path::PathBuf;

const MARKER: &str = "erase-on-launch";

fn marker() -> Option<PathBuf> {
    Some(crate::settings::data_dir()?.join(MARKER))
}

/// Ask for everything to be erased when Heion next starts.
pub fn schedule() -> bool {
    let Some(path) = marker() else {
        return false;
    };
    match std::fs::write(&path, b"") {
        Ok(()) => true,
        Err(error) => {
            log::warn!(
                "could not schedule the reset at {}: {error}",
                path.display()
            );
            false
        },
    }
}

/// Erase the profile if the last session asked for it. Call this first in
/// `main`, before the profile is adopted or anything reads it.
pub fn erase_if_scheduled() {
    let (Some(marker), Some(profile)) = (marker(), crate::settings::data_dir()) else {
        return;
    };
    if !marker.exists() {
        return;
    }

    // Saved logins keep their passwords in the Keychain, outside the profile,
    // and the index of them is inside it. Read the index before it goes.
    let mut vault = crate::passwords::Vault::load();
    let logins: Vec<_> = vault
        .logins()
        .iter()
        .map(|login| (login.site.clone(), login.username.clone()))
        .collect();
    for (site, username) in logins {
        vault.remove(&site, &username);
    }

    if let Err(error) = std::fs::remove_dir_all(&profile) {
        log::warn!("could not erase {}: {error}", profile.display());
    }
    if let Some(cache) = crate::settings::cache_dir() {
        let _ = std::fs::remove_dir_all(cache);
    }
    // An empty profile, so a folder left from before the rename is not
    // adopted in its place.
    let _ = std::fs::create_dir_all(&profile);

    // The app's own caches and preferences are shared by every profile, and
    // only erasing the first one, the profile Heion had before profiles,
    // clears them.
    #[cfg(target_os = "macos")]
    if crate::profiles::active() == crate::profiles::DEFAULT
        && let Some(id) = bundle_identifier()
    {
        if let Some(caches) = dirs::cache_dir() {
            let _ = std::fs::remove_dir_all(caches.join(&id));
        }
        // Update preferences and anything else kept in the app's defaults.
        objc2_foundation::NSUserDefaults::standardUserDefaults()
            .removePersistentDomainForName(&objc2_foundation::NSString::from_str(&id));
    }
}

/// This copy's own bundle identifier, so a renamed test copy never erases the
/// installed app's caches or preferences. `None` outside an app bundle.
#[cfg(target_os = "macos")]
fn bundle_identifier() -> Option<String> {
    objc2_foundation::NSBundle::mainBundle()
        .bundleIdentifier()
        .map(|id| id.to_string())
}

/// Start Heion again once this process has exited.
pub fn relaunch() {
    let Ok(executable) = std::env::current_exe() else {
        return;
    };
    relaunch_path(&executable);
}

/// Start `program` with `arguments` once this process has gone: Heion after
/// an update, or on Windows the installer that updates it. Not on macOS,
/// where Sparkle restarts Heion itself.
#[cfg(not(target_os = "macos"))]
pub fn relaunch_with(program: &std::path::Path, arguments: &[std::ffi::OsString]) {
    #[cfg(not(windows))]
    {
        if arguments.is_empty() {
            relaunch_path(program);
            return;
        }
        let script =
            "pid=$1; shift; while kill -0 \"$pid\" 2>/dev/null; do sleep 0.2; done; exec \"$@\"";
        if let Err(error) = std::process::Command::new("/bin/sh")
            .arg("-c")
            .arg(script)
            .arg("heion-relaunch")
            .arg(std::process::id().to_string())
            .arg(program)
            .args(arguments)
            .spawn()
        {
            log::warn!("could not reopen Heion: {error}");
        }
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt as _;
        // PowerShell waits for this process to exit, then starts the program.
        // Everything is passed as single-quoted literals, where only a quote
        // needs doubling. Windows PowerShell joins -ArgumentList with spaces
        // and quotes nothing, which is what NSIS wants of its /D= path.
        let quote =
            |text: &std::ffi::OsStr| format!("'{}'", text.to_string_lossy().replace('\'', "''"));
        let mut command = format!(
            "Wait-Process -Id {} -ErrorAction SilentlyContinue; Start-Process -FilePath {}",
            std::process::id(),
            quote(program.as_os_str())
        );
        if !arguments.is_empty() {
            let list: Vec<String> = arguments.iter().map(|argument| quote(argument)).collect();
            command.push_str(" -ArgumentList ");
            command.push_str(&list.join(","));
        }
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        if let Err(error) = std::process::Command::new("powershell.exe")
            .args(["-NoProfile", "-NonInteractive", "-Command", &command])
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
        {
            log::warn!("could not reopen Heion: {error}");
        }
    }
}

/// Start `executable` again once this process has gone: Heion itself after a
/// reset, or the new AppImage after an update replaced the running one.
#[cfg(windows)]
pub fn relaunch_path(executable: &std::path::Path) {
    relaunch_with(executable, &[]);
}

/// Start `executable` again once this process has gone: Heion itself after a
/// reset, or the new AppImage after an update replaced the running one.
#[cfg(not(windows))]
pub fn relaunch_path(executable: &std::path::Path) {
    let executable = executable.to_path_buf();
    // Inside an app bundle, reopen the bundle so macOS treats it as the app.
    let bundle = executable
        .ancestors()
        .nth(3)
        .filter(|path| path.extension().is_some_and(|ext| ext == "app"))
        .map(PathBuf::from);
    let pid = std::process::id().to_string();
    let target = bundle.unwrap_or(executable);
    let open = if cfg!(target_os = "macos") && target.extension().is_some_and(|ext| ext == "app") {
        "exec /usr/bin/open -n \"$1\""
    } else {
        "exec \"$1\""
    };
    let script = format!("while kill -0 \"$0\" 2>/dev/null; do sleep 0.2; done; {open}");
    if let Err(error) = std::process::Command::new("/bin/sh")
        .arg("-c")
        .arg(script)
        .arg(pid)
        .arg(&target)
        .spawn()
    {
        log::warn!("could not reopen Heion: {error}");
    }
}
