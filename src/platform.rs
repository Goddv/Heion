//! The file dialogs on Windows.
//!
//! macOS has its own paths inline, where they can use the AppKit bindings the
//! chrome already depends on, and Linux asks its desktop portal in
//! `freedesktop`. Windows reaches its dialog through PowerShell rather than a
//! binding, so no platform pulls in a dependency the others do not need.

use std::path::PathBuf;

/// One file, for the settings page's import.
pub fn pick_file() -> Option<PathBuf> {
    pick_files(false).into_iter().next()
}

/// One folder, for where downloads are saved.
#[cfg(target_os = "windows")]
pub fn pick_folder() -> Option<PathBuf> {
    let script = "Add-Type -AssemblyName System.Windows.Forms; \
         $d = New-Object System.Windows.Forms.FolderBrowserDialog; \
         if ($d.ShowDialog() -eq 'OK') { $d.SelectedPath }";
    let output = std::process::Command::new("powershell")
        .args(["-NoProfile", "-NonInteractive", "-Command", script])
        .output()
        .ok()?;
    let path = String::from_utf8_lossy(&output.stdout).trim().to_owned();
    (!path.is_empty()).then(|| PathBuf::from(path))
}

/// Ask where to save a new file, suggesting `name`. The dialog asks before
/// replacing a file that is already there.
#[cfg(target_os = "windows")]
pub fn pick_save_path(name: &str) -> Option<PathBuf> {
    // The suggested name reaches the script through the environment, never
    // spliced into its source.
    let script = "Add-Type -AssemblyName System.Windows.Forms; \
         $d = New-Object System.Windows.Forms.SaveFileDialog; \
         $d.FileName = $env:HEION_SAVE_NAME; \
         $d.OverwritePrompt = $true; \
         if ($d.ShowDialog() -eq 'OK') { $d.FileName }";
    let output = std::process::Command::new("powershell")
        .args(["-NoProfile", "-NonInteractive", "-Command", script])
        .env("HEION_SAVE_NAME", name)
        .output()
        .ok()?;
    let path = String::from_utf8_lossy(&output.stdout).trim().to_owned();
    (!path.is_empty()).then(|| PathBuf::from(path))
}

/// Ask the desktop for files. Empty means cancelled, or that there is nothing
/// here to ask.
#[cfg(target_os = "windows")]
pub fn pick_files(multiple: bool) -> Vec<PathBuf> {
    // WinForms through PowerShell rather than a Win32 binding: the dialog is
    // the system one either way, and this keeps a crate out of the build for a
    // feature used a few times a session.
    let script = format!(
        "Add-Type -AssemblyName System.Windows.Forms; \
         $d = New-Object System.Windows.Forms.OpenFileDialog; \
         $d.Multiselect = ${multiple}; \
         if ($d.ShowDialog() -eq 'OK') {{ $d.FileNames -join \"`n\" }}"
    );
    let Ok(output) = std::process::Command::new("powershell")
        .args(["-NoProfile", "-NonInteractive", "-Command", &script])
        .output()
    else {
        log::warn!("could not open a file dialog");
        return Vec::new();
    };
    String::from_utf8_lossy(&output.stdout)
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(PathBuf::from)
        .collect()
}
