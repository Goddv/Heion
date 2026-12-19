//! Page notifications as Windows toasts.
//!
//! The MSIX package has an identity, and Windows shows its toasts under it.
//! The installer and zip builds have none, so Heion registers an
//! application user model ID of its own under the current user's
//! `Software\Classes\AppUserModelId`, with its name and icon, and raises
//! toasts under that. The process's own ID is left alone, so the taskbar
//! still groups Heion with the shortcut that started it.
//!
//! A click comes back through the toast's `Activated` event while Heion
//! runs, which is the only time a page can have raised one.

use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};

use windows::Data::Xml::Dom::XmlDocument;
use windows::Foundation::TypedEventHandler;
use windows::UI::Notifications::{ToastNotification, ToastNotificationManager, ToastNotifier};
use windows::Win32::Foundation::{APPMODEL_ERROR_NO_PACKAGE, ERROR_INSUFFICIENT_BUFFER};
use windows::Win32::Storage::Packaging::Appx::GetCurrentPackageFullName;
use windows::Win32::System::Registry::{HKEY_CURRENT_USER, REG_SZ, RegSetKeyValueW};
use windows::core::{HSTRING, IInspectable, PCWSTR};
use winit::event_loop::EventLoopProxy;

use super::Outgoing;
use crate::WakerEvent;

/// The ID the installer and zip builds raise toasts under.
const APP_USER_MODEL_ID: &str = "io.github.Goddv.Heion";

static PROXY: OnceLock<Mutex<EventLoopProxy<WakerEvent>>> = OnceLock::new();
static NOTIFIER: OnceLock<Option<ToastNotifier>> = OnceLock::new();
static FRESH: AtomicU64 = AtomicU64::new(1);
/// The toasts on screen, by tag, so their `Activated` handlers stay alive
/// and a tag reused replaces the old one.
static SHOWN: Mutex<Option<HashMap<String, ToastNotification>>> = Mutex::new(None);

/// Remember where clicks go. The notifier itself is made the first time a
/// page notifies, so a session with no notifications never writes to the
/// registry.
pub(crate) fn install(proxy: EventLoopProxy<WakerEvent>) {
    let _ = PROXY.set(Mutex::new(proxy));
}

/// Whether Heion runs from its MSIX package.
fn packaged() -> bool {
    let mut length = 0_u32;
    // SAFETY: asking only for the length, with no buffer.
    let status = unsafe { GetCurrentPackageFullName(&mut length, None) };
    status != APPMODEL_ERROR_NO_PACKAGE && (status.is_ok() || status == ERROR_INSUFFICIENT_BUFFER)
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Write one string value under the current user's key for Heion's ID.
fn set_registry(name: &str, value: &str) -> bool {
    let key = wide(&format!(
        "Software\\Classes\\AppUserModelId\\{APP_USER_MODEL_ID}"
    ));
    let name = wide(name);
    let data = wide(value);
    // SAFETY: NUL-terminated wide strings that outlive the call; the data
    // length is in bytes and includes the terminator, as REG_SZ wants.
    let status = unsafe {
        RegSetKeyValueW(
            HKEY_CURRENT_USER,
            PCWSTR(key.as_ptr()),
            PCWSTR(name.as_ptr()),
            REG_SZ.0,
            Some(data.as_ptr().cast()),
            (data.len() * 2) as u32,
        )
    };
    status.is_ok()
}

/// Register Heion's ID with its name and icon, for the builds with no
/// package identity.
fn register() -> bool {
    let icon = std::env::var_os("LOCALAPPDATA").and_then(|folder| {
        let folder = std::path::Path::new(&folder).join("Heion");
        std::fs::create_dir_all(&folder).ok()?;
        let path = folder.join("notification-icon.png");
        std::fs::write(&path, include_bytes!("../../assets/icon/heion-128.png")).ok()?;
        Some(path)
    });
    let named = set_registry("DisplayName", heion_core::APP_NAME);
    if let Some(icon) = icon {
        set_registry("IconUri", &icon.to_string_lossy());
    }
    named
}

fn notifier() -> Option<&'static ToastNotifier> {
    NOTIFIER
        .get_or_init(|| {
            let made = if packaged() {
                ToastNotificationManager::CreateToastNotifier()
            } else if register() {
                ToastNotificationManager::CreateToastNotifierWithId(&HSTRING::from(
                    APP_USER_MODEL_ID,
                ))
            } else {
                log::info!("could not register Heion for Windows notifications");
                return None;
            };
            made.inspect_err(|error| log::info!("no Windows toast notifier: {error}"))
                .ok()
        })
        .as_ref()
}

/// Text made safe to put between XML tags or in an attribute.
fn escape(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len());
    for character in text.chars() {
        match character {
            '&' => escaped.push_str("&amp;"),
            '<' => escaped.push_str("&lt;"),
            '>' => escaped.push_str("&gt;"),
            '"' => escaped.push_str("&quot;"),
            '\'' => escaped.push_str("&apos;"),
            // XML 1.0 has no way to write most control characters at all.
            character if character.is_control() && !matches!(character, '\n' | '\t') => {},
            character => escaped.push(character),
        }
    }
    escaped
}

/// A file path as the `file:///` address a toast's image wants.
fn file_address(path: &std::path::Path) -> String {
    format!("file:///{}", path.to_string_lossy().replace('\\', "/"))
}

/// The toast's XML: title, body, the page's icon in place of Heion's, its
/// image below the text, and no sound when the page asked for none.
fn toast_xml(outgoing: &Outgoing, icon: Option<String>, image: Option<String>) -> String {
    let mut xml = String::from("<toast><visual><binding template=\"ToastGeneric\">");
    xml.push_str(&format!("<text>{}</text>", escape(&outgoing.title)));
    if !outgoing.body.is_empty() {
        xml.push_str(&format!("<text>{}</text>", escape(&outgoing.body)));
    }
    if let Some(icon) = icon {
        xml.push_str(&format!(
            "<image placement=\"appLogoOverride\" src=\"{}\"/>",
            escape(&icon)
        ));
    }
    if let Some(image) = image {
        xml.push_str(&format!("<image src=\"{}\"/>", escape(&image)));
    }
    xml.push_str("</binding></visual>");
    if outgoing.silent {
        xml.push_str("<audio silent=\"true\"/>");
    }
    xml.push_str("</toast>");
    xml
}

/// A toast's tag, at most 64 characters as Windows requires: the tab, and
/// a hash of the rest of the identifier.
fn toast_tag(outgoing: &Outgoing, identifier: &str) -> String {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    identifier.hash(&mut hasher);
    format!("{}-{:016x}", outgoing.tab.get(), hasher.finish())
}

/// Raise a page's notification as a toast.
pub(crate) fn show(outgoing: Outgoing) {
    let Some(notifier) = notifier() else {
        return;
    };
    let identifier = super::identifier(
        outgoing.tab,
        &outgoing.tag,
        FRESH.fetch_add(1, Ordering::Relaxed),
    );
    let icon = outgoing
        .icon
        .as_ref()
        .and_then(super::Picture::write_png)
        .map(|path| file_address(&path));
    let image = outgoing
        .image
        .as_ref()
        .and_then(super::Picture::write_png)
        .map(|path| file_address(&path));
    let xml = toast_xml(&outgoing, icon, image);
    let tag = toast_tag(&outgoing, &identifier);
    let tab = outgoing.tab;

    let raised = (|| -> windows::core::Result<ToastNotification> {
        let document = XmlDocument::new()?;
        document.LoadXml(&HSTRING::from(xml.as_str()))?;
        let toast = ToastNotification::CreateToastNotification(&document)?;
        toast.SetTag(&HSTRING::from(tag.as_str()))?;
        toast.SetGroup(&HSTRING::from("heion"))?;
        toast.Activated(&TypedEventHandler::<ToastNotification, IInspectable>::new(
            move |_, _| {
                if let Some(proxy) = PROXY.get() {
                    let proxy = proxy
                        .lock()
                        .unwrap_or_else(std::sync::PoisonError::into_inner);
                    let _ = proxy.send_event(WakerEvent::NotificationActivated(tab));
                }
                Ok(())
            },
        ))?;
        notifier.Show(&toast)?;
        Ok(toast)
    })();
    match raised {
        Ok(toast) => {
            let mut shown = SHOWN
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            let shown = shown.get_or_insert_with(HashMap::new);
            // Keep the newest few; older toasts have gone to Action Center,
            // where a click after this long can wait for Heion to be used.
            if shown.len() > 50 {
                shown.clear();
            }
            shown.insert(tag, toast);
        },
        Err(error) => log::info!("Windows did not show a notification: {error}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn page_text_cannot_break_out_of_the_toast_xml() {
        assert_eq!(
            escape("<b>\"Tom\" & 'Jerry'</b>\u{7}"),
            "&lt;b&gt;&quot;Tom&quot; &amp; &apos;Jerry&apos;&lt;/b&gt;"
        );
    }
}
