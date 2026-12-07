//! The GStreamer a Linux package carries, found before the engine starts it.
//!
//! Media Source Extensions need GStreamer 1.26 or newer and Heion's patched
//! MSE library, so the packages bring GStreamer 1.28 with them in
//! `lib/heion`, beside `bin/heion` (scripts/build-gstreamer-linux.sh). The
//! binary's rpath finds the libraries there. The plugins are found through
//! the environment, which GStreamer reads once, when the engine first
//! initialises it, so this runs first thing in `main`.
//!
//! The bundled plugins come first. The system's own plugin directories come
//! after them, for the codecs the packages leave to the distribution
//! (gst-libav), and anything a launcher put in the environment, such as the
//! snap's GNOME extension, follows those. GStreamer keeps the first plugin of
//! a name it finds, so an older system copy never replaces a bundled one. The
//! scanner and the registry are Heion's own, so the system's registry is
//! never rewritten with plugins from another GStreamer.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

/// The system's plugin directories: Debian's multiarch path, Fedora's lib64
/// and Arch's lib. GStreamer skips any that is not there.
fn system_plugins() -> Vec<PathBuf> {
    vec![
        PathBuf::from(format!(
            "/usr/lib/{}-linux-gnu/gstreamer-1.0",
            std::env::consts::ARCH
        )),
        PathBuf::from("/usr/lib64/gstreamer-1.0"),
        PathBuf::from("/usr/lib/gstreamer-1.0"),
    ]
}

pub fn use_bundled_gstreamer() {
    // `lib/heion` beside `bin/` in an installed package, or beside the binary
    // itself in a build tree.
    let Some(bundle) = std::env::current_exe().ok().and_then(|exe| {
        let dir = exe.parent()?;
        [
            dir.parent().map(|prefix| prefix.join("lib/heion")),
            Some(dir.join("lib/heion")),
        ]
        .into_iter()
        .flatten()
        .find(|bundle| bundle.join("gst-plugin-scanner").is_file())
    }) else {
        return;
    };

    let inherited: Vec<PathBuf> = ["GST_PLUGIN_PATH_1_0", "GST_PLUGIN_PATH"]
        .into_iter()
        .filter_map(std::env::var_os)
        .flat_map(|paths| std::env::split_paths(&paths).collect::<Vec<_>>())
        .collect();
    let system: Vec<PathBuf> = match std::env::var_os("GST_PLUGIN_SYSTEM_PATH_1_0")
        .or_else(|| std::env::var_os("GST_PLUGIN_SYSTEM_PATH"))
    {
        Some(paths) => std::env::split_paths(&paths).collect(),
        None => system_plugins(),
    };

    let plugins = join(std::iter::once(bundle.join("gstreamer-1.0")).chain(inherited));
    let system = join(system);
    let registry = dirs::cache_dir()
        .unwrap_or_else(std::env::temp_dir)
        .join("heion")
        .join(format!(
            "gstreamer-1.0-registry.{}.bin",
            std::env::consts::ARCH
        ));

    // SAFETY: called first in `main`, before any thread exists that could
    // read the environment at the same time.
    unsafe {
        std::env::set_var("GST_PLUGIN_PATH_1_0", plugins);
        std::env::set_var("GST_PLUGIN_SYSTEM_PATH_1_0", system);
        std::env::set_var("GST_PLUGIN_SCANNER_1_0", bundle.join("gst-plugin-scanner"));
        std::env::set_var("GST_REGISTRY_1_0", &registry);
        // The unversioned names win over nothing once the versioned ones are
        // set, but a stale one is confusing in a bug report.
        for name in [
            "GST_PLUGIN_PATH",
            "GST_PLUGIN_SYSTEM_PATH",
            "GST_PLUGIN_SCANNER",
            "GST_REGISTRY",
        ] {
            std::env::remove_var(name);
        }
    }
    log::debug!("GStreamer from {}", bundle.display());
}

fn join(paths: impl IntoIterator<Item = PathBuf>) -> OsString {
    std::env::join_paths(paths.into_iter().filter(|path| path != Path::new(""))).unwrap_or_default()
}
