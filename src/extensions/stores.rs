//! Only a store listing can start a download. The user-supplied link itself
//! is never fetched, and no extension has access to this API.
mod crx;

use std::io::{Cursor, Read};
use std::time::Duration;

use serde::Deserialize;
use url::Url;
use zip::ZipArchive;

use super::{Entry, manifest};

const MAX_PACKAGE: usize = 12 * 1024 * 1024;
const INVALID_LINK: &str =
    "Paste the HTTPS listing link from the Chrome Web Store or Firefox Add-ons.";

enum Listing {
    Chrome(String),
    Firefox(String),
}

fn https(url: &Url) -> bool {
    url.scheme() == "https"
        && url.username().is_empty()
        && url.password().is_none()
        && url.port().is_none()
}

fn parse(link: &str) -> Option<Listing> {
    let link = link.trim();
    if link.len() > 4096 || link.contains(['\\', '\n', '\r', '\t']) {
        return None;
    }
    let url = Url::parse(link).ok()?;
    if !https(&url) {
        return None;
    }
    let parts: Vec<_> = url
        .path()
        .trim_end_matches('/')
        .split('/')
        .skip(1)
        .collect();
    let slug = |s: &str| {
        !s.is_empty()
            && s.len() <= 150
            && s.bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
    };
    match (url.host_str()?, parts.as_slice()) {
        ("chromewebstore.google.com", ["detail", id] | ["detail", _, id])
        | ("chrome.google.com", ["webstore", "detail", id] | ["webstore", "detail", _, id])
            if id.len() == 32 && id.bytes().all(|b| (b'a'..=b'p').contains(&b)) =>
        {
            Some(Listing::Chrome((*id).into()))
        },
        ("addons.mozilla.org", ["firefox", "addon", name]) if slug(name) => {
            Some(Listing::Firefox((*name).into()))
        },
        ("addons.mozilla.org", [locale, "firefox", "addon", name])
            if slug(locale) && slug(name) =>
        {
            Some(Listing::Firefox((*name).into()))
        },
        _ => None,
    }
}

pub(crate) fn canonical(link: &str) -> Result<String, String> {
    match parse(link).ok_or(INVALID_LINK)? {
        Listing::Chrome(id) => Ok(format!("https://chromewebstore.google.com/detail/{id}")),
        Listing::Firefox(slug) => Ok(format!("https://addons.mozilla.org/firefox/addon/{slug}/")),
    }
}

fn fetch(url: &str, hosts: &[&str], limit: usize) -> Result<Vec<u8>, String> {
    crate::net::get_restricted(url, "*/*", limit, Duration::from_secs(30), |dest| {
        https(dest) && dest.host_str().is_some_and(|host| hosts.contains(&host))
    })
    .map(|r| r.body)
    .map_err(|_| {
        "The store download failed. Check the listing and your connection, then try again.".into()
    })
}

#[derive(Deserialize)]
struct AddOn {
    slug: String,
    #[serde(rename = "type")]
    kind: String,
    current_version: Version,
}
#[derive(Deserialize)]
struct Version {
    file: Package,
}
#[derive(Deserialize)]
struct Package {
    status: String,
    url: String,
    hash: String,
    size: usize,
}

fn verify_firefox(file: &Package, bytes: &[u8]) -> Result<(), String> {
    let hash = format!("sha256:{}", crate::favicons::sha256_hex(bytes));
    if bytes.len() != file.size || hash != file.hash {
        return Err("The extension does not match the Firefox Add-ons listing.".into());
    }
    Ok(())
}

fn chrome_package(id: &str) -> Result<Vec<u8>, String> {
    // The product version is a compatibility ceiling for this request.
    // Ask only for a signed CRX3, never a developer-hosted update URL.
    let url = format!(
        "https://clients2.google.com/service/update2/crx?response=redirect&prodversion=145.0.0.0&acceptformat=crx3&x=id%3D{id}%26uc"
    );
    fetch(
        &url,
        &["clients2.google.com", "clients2.googleusercontent.com"],
        MAX_PACKAGE,
    )
}

pub(crate) fn download(link: &str) -> Result<Entry, String> {
    let listing = canonical(link)?;
    let mut entry = match parse(&listing).ok_or(INVALID_LINK)? {
        Listing::Chrome(id) => {
            let bytes = chrome_package(&id)?;
            unpack(crx::verified_zip(&id, &bytes)?)?
        },
        Listing::Firefox(slug) => {
            let url = format!("https://addons.mozilla.org/api/v5/addons/addon/{slug}/");
            let data = fetch(&url, &["addons.mozilla.org"], 1024 * 1024)?;
            let info: AddOn = serde_json::from_slice(&data)
                .map_err(|_| "Cannot read this Firefox Add-ons listing.")?;
            let file = info.current_version.file;
            if info.slug != slug
                || info.kind != "extension"
                || file.status != "public"
                || file.size > MAX_PACKAGE
            {
                return Err("Choose a public Firefox extension of at most 12 MiB.".into());
            }
            let bytes = fetch(
                &file.url,
                &["addons.mozilla.org", "addons.cdn.mozilla.net"],
                MAX_PACKAGE,
            )?;
            verify_firefox(&file, &bytes)?;
            unpack(&bytes)?
        },
    };
    entry.listing = Some(listing);
    Ok(entry)
}

/// Read only referenced files, in memory. Keep the same aggregate budget,
/// path rules and manifest checks as a local import, even for signed packages.
fn unpack(bytes: &[u8]) -> Result<Entry, String> {
    let mut zip = ZipArchive::new(Cursor::new(bytes)).map_err(|_| "Invalid extension archive.")?;
    if zip.len() > 1024
        || zip.validate_header_consistency().is_err()
        || zip.has_overlapping_files().unwrap_or(true)
    {
        return Err("The extension archive has too many files or inconsistent entries.".into());
    }
    manifest::read(0, false, |name| {
        let mut file = zip
            .by_name(name)
            .map_err(|_| format!("Cannot read {name}."))?;
        let size = file.size();
        if !file.is_file()
            || file
                .unix_mode()
                .is_some_and(|mode| !matches!(mode & 0o170000, 0 | 0o100000))
            || file.encrypted()
            || size > manifest::MAX_BYTES as u64
        {
            return Err(format!("Unsupported extension file or size for {name}."));
        }
        let mut bytes = Vec::new();
        (&mut file)
            .take(size + 1)
            .read_to_end(&mut bytes)
            .map_err(|_| format!("Cannot read {name}."))?;
        if bytes.len() as u64 != size {
            return Err(format!("Wrong file length for {name}."));
        }
        manifest::snapshot_file(name, bytes)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::extensions::Extensions;
    use std::io::Write;
    use zip::write::SimpleFileOptions;

    const CHROME: &str = "https://chromewebstore.google.com/detail/promoted-post-hider-for-r/mfgbjjpnjmihgfgccpflhgigcffopkin?hl=en";
    const FIREFOX: &str =
        "https://addons.mozilla.org/en-US/firefox/addon/hide-x-sidebar/?src=search";

    #[test]
    fn only_store_listings_can_start_a_download() {
        assert_eq!(
            canonical(CHROME).unwrap(),
            "https://chromewebstore.google.com/detail/mfgbjjpnjmihgfgccpflhgigcffopkin"
        );
        assert_eq!(
            canonical(FIREFOX).unwrap(),
            "https://addons.mozilla.org/firefox/addon/hide-x-sidebar/"
        );
        for link in [
            "http://addons.mozilla.org/firefox/addon/a/",
            "https://addons.mozilla.org.evil.test/firefox/addon/a/",
            "https://addons.mozilla.org@local.test/firefox/addon/a/",
            "https://test@addons.mozilla.org/firefox/addon/a/",
            "https://addons.mozilla.org:8443/firefox/addon/a/",
            "https://addons.mozilla.org/firefox/addon/a%2fb/",
            "https://addons.mozilla.org/firefox/addon/a/reviews/",
            "https://addons.mozilla.org/firefox/downloads/file/1/a.xpi",
            "https://chromewebstore.google.com/detail/aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaax",
            "https://chromewebstore.google.com/detail/short",
        ] {
            assert!(canonical(link).is_err(), "{link}");
        }
    }

    fn package(manifest: &str, css: &str) -> Vec<u8> {
        let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
        for (name, data) in [("manifest.json", manifest), ("style.css", css)] {
            zip.start_file(name, SimpleFileOptions::default()).unwrap();
            zip.write_all(data.as_bytes()).unwrap();
        }
        zip.finish().unwrap().into_inner()
    }

    #[test]
    fn verified_packages_use_the_folder_permission_boundary() {
        let manifest = r#"{"name":"Sample","manifest_version":3,"version":"1.0","update_url":"https://example.net/unused","browser_specific_settings":{"gecko":{"id":"a@example.net"}},"content_scripts":[{"matches":["https://example.org/*"],"run_at":"document_start","css":["style.css"]}]}"#;
        let css = ".banner { display: none !important; }";
        let bytes = package(manifest, css);
        let file = Package {
            hash: format!("sha256:{}", crate::favicons::sha256_hex(&bytes)),
            size: bytes.len(),
            status: "public".into(),
            url: String::new(),
        };
        verify_firefox(&file, &bytes).unwrap();
        let mut corrupt = bytes.clone();
        corrupt[0] ^= 1;
        assert!(verify_firefox(&file, &corrupt).is_err());
        assert!(crx::verified_zip("abcd", &bytes).is_err());
        assert!(crx::verified_zip("abcd", b"Cr24\x03\0\0\0\xff\xff\xff\xff").is_err());

        // The external attributes of the first central directory entry
        // describe a Unix FIFO, despite a regular-looking name.
        let mut special = bytes.clone();
        let offset = special.windows(4).position(|w| w == b"PK\x01\x02").unwrap();
        special[offset + 5] = 3;
        special[offset + 40..offset + 42].copy_from_slice(&0o010644u16.to_le_bytes());
        assert!(unpack(&special).is_err());

        let mut entry = unpack(&bytes).unwrap();
        entry.listing = Some(canonical(FIREFOX).unwrap());
        check_lifecycle(entry, "https://example.org/");
        for bad in [
            manifest.replace("style.css", "../style.css"),
            manifest.replace("\"css\"", "\"js\""),
            manifest.replace("\"version\"", "\"background\":{},\"version\""),
        ] {
            assert!(unpack(&package(&bad, css)).is_err());
        }
        assert!(unpack(&package(manifest, "@import url(https://example.net);")).is_err());
        assert!(unpack(&package(manifest, &" ".repeat(manifest::MAX_BYTES + 1))).is_err());
    }

    fn check_lifecycle(entry: Entry, site: &str) {
        let root = tempfile::tempdir().unwrap();
        let path = Some(root.path().join("extensions.json"));
        let mut manager = Extensions::from_path(path.clone());
        let target = Url::parse(site).unwrap();
        let listing = entry.listing.clone().unwrap();
        manager.add(entry).unwrap();
        assert!(manager.css_for(&target, false).is_empty());
        manager.set_enabled(1, true).unwrap();
        let mut manager = Extensions::from_path(path);
        assert_eq!(manager.all()[0].listing.as_ref(), Some(&listing));
        assert!(!manager.css_for(&target, false).is_empty());
        assert!(manager.css_for(&target, true).is_empty());
        assert!(
            manager
                .css_for(&Url::parse("https://example.net/").unwrap(), false)
                .is_empty()
        );
        manager.remove(1).unwrap();
        assert!(manager.css_for(&target, false).is_empty());
    }

    #[test]
    #[ignore = "Contacts both extension stores and depends on third-party listings"]
    fn public_store_packages_install_disabled_and_stay_scoped() {
        let Some(Listing::Chrome(id)) = parse(CHROME) else {
            panic!("Expected a store listing")
        };
        let mut bytes = chrome_package(&id).unwrap();
        crx::verified_zip(&id, &bytes).unwrap();
        assert!(crx::verified_zip("aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa", &bytes).is_err());
        *bytes.last_mut().unwrap() ^= 1;
        assert!(crx::verified_zip(&id, &bytes).is_err());

        for (link, site) in [
            (CHROME, "https://www.reddit.com/"),
            (FIREFOX, "https://x.com/"),
        ] {
            let entry = download(link).unwrap();
            check_lifecycle(entry, site);
        }
    }
}
