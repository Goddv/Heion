//! The native Linux frontend, GTK 4 and libadwaita.
//!
//! The engine runs in servo-gtk's runner: a child process that is this
//! executable started with `--servo-gtk-runner`, built on Heion's Servo fork
//! like every other Heion build. One runner per tab, created the first time
//! the tab is shown, hosted through servo-gtk's own `WebView` widget.
//!
//! Everything that is not drawing — Spaces and tabs, history, favourites,
//! settings, the new tab page, deciding what an address means — is shared, in
//! [`model`], [`prefs`] and [`pages`].

pub mod frontend;
pub mod model;
pub mod pages;
pub mod prefs;

mod gtk;

/// Become the engine process if this is one. Returns only if it is not.
pub fn run_engine_if_requested() {
    servo_gtk::run_as_runner_if_requested();
}

pub fn run() -> Result<(), Box<dyn std::error::Error>> {
    // Each engine process inherits this and keeps its cookies, storage and
    // cache in the active profile, beside Heion's own files.
    if let Some(dir) = crate::profiles::active_data_dir() {
        let _ = std::fs::create_dir_all(&dir);
        // SAFETY: nothing else runs yet. This is before the toolkit starts,
        // before any engine process or worker thread exists, so no other
        // thread can be reading the environment.
        unsafe { std::env::set_var("SERVO_GTK_CONFIG_DIR", dir) };
    }
    if let Some(dir) = crate::profiles::active_cache_dir() {
        // SAFETY: as above.
        unsafe { std::env::set_var("SERVO_GTK_CACHE_DIR", dir) };
    }
    crate::l10n::select(&prefs::Prefs::load().language);
    gtk::run()
}
