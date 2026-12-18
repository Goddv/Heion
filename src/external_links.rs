//! Links Heion cannot load itself, such as `mailto:`, `tel:` or an app's own
//! scheme, handed to the app the system opens them with.
//!
//! A site the person allowed in [`crate::protocol_handlers`] comes first.
//! Otherwise the engine has nothing to load, so a page following such a link
//! used to end on "Can't reach this site". Heion now stops the navigation and
//! asks before passing the link on, because an app outside the browser is
//! reached by it: a page alone never launches one.

use url::Url;

/// Whether the engine loads `url` itself. Anything else goes to the system.
pub fn engine_loads(url: &Url) -> bool {
    matches!(
        url.scheme(),
        "http" | "https" | "data" | "blob" | "file" | "about" | "ws" | "wss" | "javascript"
    ) || crate::state::is_internal_scheme(url.scheme())
}

/// The name of the app the system opens `url` with, where the platform
/// says. `Some(None)` means it knows of none; `None`, that it cannot tell.
#[cfg(target_os = "macos")]
pub fn default_app(url: &Url) -> Option<Option<String>> {
    use objc2_app_kit::NSWorkspace;
    use objc2_foundation::{NSString, NSURL};
    let url = NSURL::URLWithString(&NSString::from_str(url.as_str()))?;
    let app = NSWorkspace::sharedWorkspace().URLForApplicationToOpenURL(&url);
    Some(app.and_then(|app| {
        let name = app.URLByDeletingPathExtension()?.lastPathComponent()?;
        Some(name.to_string())
    }))
}

#[cfg(not(target_os = "macos"))]
pub fn default_app(_url: &Url) -> Option<Option<String>> {
    None
}

/// Open `url` with the system's app for it.
pub fn open(url: &Url) {
    #[cfg(target_os = "macos")]
    {
        use objc2_app_kit::NSWorkspace;
        use objc2_foundation::{NSString, NSURL};
        if let Some(url) = NSURL::URLWithString(&NSString::from_str(url.as_str())) {
            NSWorkspace::sharedWorkspace().openURL(&url);
        }
    }
    #[cfg(target_os = "windows")]
    {
        // `explorer.exe` hands the link to ShellExecute as one argument, with
        // no shell to re-read it; see `trouble::other_browser`.
        let _ = std::process::Command::new("explorer")
            .arg(url.as_str())
            .spawn();
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    crate::freedesktop::open_uri(url.as_str().to_owned());
}

/// The link as the prompt shows it: whole, unless it is long.
pub fn shown(url: &Url) -> String {
    const LONGEST: usize = 72;
    let text = url.as_str();
    if text.chars().count() <= LONGEST {
        return text.to_owned();
    }
    let mut cut: String = text.chars().take(LONGEST - 1).collect();
    cut.push('…');
    cut
}

#[cfg(test)]
mod tests {
    use super::*;

    fn url(text: &str) -> Url {
        Url::parse(text).unwrap()
    }

    #[test]
    fn only_schemes_the_engine_cannot_load_go_elsewhere() {
        for loaded in [
            "https://example.com/",
            "http://localhost:8000/",
            "data:text/plain,hi",
            "file:///tmp/a.html",
            "about:blank",
            "heion://newtab",
            "javascript:void(0)",
        ] {
            assert!(engine_loads(&url(loaded)), "{loaded}");
        }
        for elsewhere in [
            "mailto:ann@example.com",
            "tel:+15550100",
            "web+music:track",
            "zoommtg://zoom.us/join",
            "x-apple.systempreferences:com.apple.Appearance-Settings.extension",
        ] {
            assert!(!engine_loads(&url(elsewhere)), "{elsewhere}");
        }
    }

    #[test]
    fn a_long_link_is_shortened_for_the_prompt() {
        assert_eq!(
            shown(&url("mailto:ann@example.com")),
            "mailto:ann@example.com"
        );
        let long = url(&format!("mailto:ann@example.com?body={}", "a".repeat(200)));
        let text = shown(&long);
        assert_eq!(text.chars().count(), 72);
        assert!(text.ends_with('…'));
    }
}
