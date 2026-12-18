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
    open_address(url.as_str());
}

/// Open an address with the system's app for its scheme.
pub fn open_address(address: &str) {
    #[cfg(target_os = "macos")]
    {
        use objc2_app_kit::NSWorkspace;
        use objc2_foundation::{NSString, NSURL};
        if let Some(url) = NSURL::URLWithString(&NSString::from_str(address)) {
            NSWorkspace::sharedWorkspace().openURL(&url);
        }
    }
    #[cfg(target_os = "windows")]
    windows::shell_execute(address.to_owned());
    #[cfg(all(unix, not(target_os = "macos")))]
    crate::freedesktop::open_uri(address.to_owned());
}

/// ShellExecute, which is what opens a link with its app on Windows.
///
/// Not `explorer.exe <link>`: Explorer takes a link with a query, such as
/// `mailto:ann@example.com?subject=Hi`, for a folder it cannot find and
/// opens Documents instead. Nor `cmd /C start`, which re-reads the link as
/// shell syntax. ShellExecute gets the link as one string and no shell.
#[cfg(target_os = "windows")]
mod windows {
    use std::ffi::c_void;
    use std::ptr::null;

    const COINIT_APARTMENTTHREADED: u32 = 0x2;
    const COINIT_DISABLE_OLE1DDE: u32 = 0x4;
    const SW_SHOWNORMAL: i32 = 1;

    #[link(name = "ole32")]
    unsafe extern "system" {
        fn CoInitializeEx(reserved: *const c_void, flags: u32) -> i32;
        fn CoUninitialize();
    }

    #[link(name = "shell32")]
    unsafe extern "system" {
        fn ShellExecuteW(
            window: isize,
            verb: *const u16,
            file: *const u16,
            parameters: *const u16,
            directory: *const u16,
            show: i32,
        ) -> isize;
    }

    fn wide(text: &str) -> Vec<u16> {
        text.encode_utf16().chain(Some(0)).collect()
    }

    /// On a thread of its own: the app may take a moment to answer, and
    /// ShellExecute wants COM set up on the thread that calls it.
    pub(super) fn shell_execute(address: String) {
        let _ = std::thread::Builder::new()
            .name("heion-open-link".into())
            .spawn(move || {
                let (verb, file) = (wide("open"), wide(&address));
                // SAFETY: both strings are NUL-terminated UTF-16 that live
                // until the call returns, and COM is set up on this thread
                // for the call and taken down after it when it was ours.
                unsafe {
                    let com =
                        CoInitializeEx(null(), COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE);
                    let result = ShellExecuteW(
                        0,
                        verb.as_ptr(),
                        file.as_ptr(),
                        null(),
                        null(),
                        SW_SHOWNORMAL,
                    );
                    // Above 32 is success; the rest are error codes.
                    if result <= 32 {
                        log::warn!("Windows could not open a link with its app: {result}");
                    }
                    if com >= 0 {
                        CoUninitialize();
                    }
                }
            });
    }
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
