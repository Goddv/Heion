//! Read macOS's Aerials catalog without requesting any assets from the OS.
//! Only a user selection can download a movie, into this profile's cache.
use std::collections::HashSet;
use std::fs::{self, File, OpenOptions};
use std::io::{self, BufReader, Read};
use std::os::macos::fs::MetadataExt;
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::Duration;

use objc2_foundation::{NSBundle, NSString};
use serde_json::Value;
use url::Url;

const SYSTEM_CATALOG: &str =
    "/System/Library/ExtensionKit/Extensions/WallpaperAerialsExtension.appex/Contents/Resources";
const MAX_MOVIE: u64 = 1024 * 1024 * 1024;
const MAX_MANIFEST: u64 = 4 * 1024 * 1024;

#[derive(Clone, Debug)]
pub(super) struct Asset {
    pub id: String,
    pub name: String,
    pub thumbnail: Option<PathBuf>,
    system: PathBuf,
    cached: Option<PathBuf>,
    source: Option<Url>,
}

// Opening a dataless placeholder could trigger a download. Stat it first and
// ignore links so a manifest entry can't redirect us to an unrelated file.
pub(super) fn resident(path: &Path) -> bool {
    const SF_DATALESS: u32 = 0x4000_0000; // <sys/stat.h>
    path.symlink_metadata()
        .is_ok_and(|m| m.is_file() && m.len() > 0 && m.st_flags() & SF_DATALESS == 0)
}

fn valid_id(id: &str) -> bool {
    id.len() == 36
        && id.bytes().enumerate().all(|(i, b)| {
            if matches!(i, 8 | 13 | 18 | 23) {
                b == b'-'
            } else {
                b.is_ascii_hexdigit()
            }
        })
}

fn movie_url(raw: &str) -> Option<Url> {
    let url = Url::parse(raw).ok()?;
    (url.scheme() == "https"
        && url.host_str() == Some("sylvan.apple.com")
        && url.username().is_empty()
        && url.password().is_none()
        && url.port().is_none()
        && url.path().starts_with("/itunes-assets/")
        && url.path().ends_with(".mov")
        && url.query().is_none()
        && url.fragment().is_none())
    .then_some(url)
}

fn label(entry: &Value, strings: Option<&NSBundle>) -> Option<String> {
    let fallback = entry["accessibilityLabel"].as_str()?.trim();
    let name = if let (Some(bundle), Some(key)) = (strings, entry["localizedNameKey"].as_str()) {
        bundle
            .localizedStringForKey_value_table(
                &NSString::from_str(key),
                Some(&NSString::from_str(fallback)),
                Some(&NSString::from_str("Localizable.nocache")),
            )
            .to_string()
    } else {
        fallback.to_owned()
    };
    let name = name.trim();
    if name.is_empty() || name.len() > 256 || name.chars().any(char::is_control) {
        return None;
    }
    Some(match (name, entry["variant"]["appearance"].as_str()) {
        ("macOS", Some("light")) => "macOS Light".to_owned(),
        ("macOS", Some("dark")) => "macOS Dark".to_owned(),
        (_, Some(_)) => format!("macOS {name}"),
        _ => name.to_owned(),
    })
}

fn read_catalog(root: &Path, manifest: &Path, videos: &Path, cache: Option<&Path>) -> Vec<Asset> {
    let path = manifest.join("entries.json");
    if !resident(&path) {
        return Vec::new();
    }
    let Ok(file) = File::open(path) else {
        return Vec::new();
    };
    let Ok(entries) = serde_json::from_reader::<_, Value>(BufReader::new(file.take(MAX_MANIFEST)))
    else {
        return Vec::new();
    };
    let Some(entries) = entries["assets"].as_array() else {
        return Vec::new();
    };
    let strings = manifest
        .join("TVIdleScreenStrings.bundle")
        .to_str()
        .and_then(|path| NSBundle::bundleWithPath(&NSString::from_str(path)));
    let mut seen = HashSet::new();
    let mut assets = Vec::new();
    for entry in entries.iter().take(1024) {
        // The narrow variants are made for rotated displays.
        if entry["variant"]["orientation"] == "portrait" {
            continue;
        }
        let Some(id) = entry["id"].as_str().filter(|id| valid_id(id)) else {
            continue;
        };
        let Some(name) = label(entry, strings.as_deref()) else {
            continue;
        };
        let filename = format!("{id}.mov");
        let asset = Asset {
            id: id.to_owned(),
            name,
            thumbnail: [root.join("thumbnails"), PathBuf::from(SYSTEM_CATALOG)]
                .into_iter()
                .map(|dir| dir.join(format!("{id}.png")))
                .find(|path| resident(path)),
            system: videos.join(&filename),
            cached: cache.map(|dir| dir.join(&filename)),
            source: entry["url-4K-SDR-240FPS"].as_str().and_then(movie_url),
        };
        let local = asset.local().is_some();
        if (local || (asset.source.is_some() && asset.cached.is_some()))
            && seen.insert(id.to_ascii_lowercase())
        {
            assets.push((!local, asset));
        }
    }
    // Preserve Apple's ordering within the offline and on-demand sections.
    assets.sort_by_key(|(remote, _)| *remote);
    assets.into_iter().map(|(_, asset)| asset).collect()
}

pub(super) fn load() -> Vec<Asset> {
    let mut assets = Vec::new();
    let mut bundled = |id: &str, name: &str, movie: &str, thumbnail: &str| {
        let system = PathBuf::from(movie);
        if resident(&system) {
            assets.push(Asset {
                id: id.to_owned(),
                name: name.to_owned(),
                thumbnail: Some(PathBuf::from(thumbnail)).filter(|p| resident(p)),
                system,
                cached: None,
                source: None,
            });
        }
    };
    bundled(
        "golden-gate",
        "Golden Gate",
        "/System/Library/Wallpapers/.default/Golden Gate.mov",
        "/System/Library/Wallpapers/.default/DefaultAerial.jpg",
    );
    for (id, variant) in [("sonoma-light", "Light"), ("sonoma-dark", "Dark")] {
        bundled(
            id,
            &format!("Sonoma {variant}"),
            &format!(
                "/System/Library/Desktop Pictures/.wallpapers/Sonoma/Sonoma Graphic {variant} Landscape.mov"
            ),
            &format!("/System/Library/Desktop Pictures/.thumbnails/Sonoma {variant}.heic"),
        );
    }

    let cache = crate::settings::cache_dir().map(|dir| dir.join("Aerials"));
    let legacy = Path::new("/Library/Application Support/com.apple.idleassetsd/Customer");
    let root = dirs::home_dir()
        .map(|home| home.join("Library/Application Support/com.apple.wallpaper/aerials"))
        .unwrap_or_else(|| legacy.to_owned());
    let videos = root.join("videos");
    let mut catalog = read_catalog(&root, &root.join("manifest"), &videos, cache.as_deref());
    if catalog.is_empty() {
        catalog = read_catalog(
            legacy,
            legacy,
            &legacy.join("4KSDR240FPS"),
            cache.as_deref(),
        );
    }
    if catalog.is_empty() {
        catalog = read_catalog(&root, Path::new(SYSTEM_CATALOG), &videos, cache.as_deref());
    }
    assets.extend(catalog);
    assets
}

impl Asset {
    pub fn local(&self) -> Option<PathBuf> {
        std::iter::once(&self.system)
            .chain(self.cached.as_ref())
            .find(|p| resident(p))
            .cloned()
    }

    pub fn download(&self, progress: &AtomicU64, cancel: &AtomicBool) -> Result<PathBuf, String> {
        progress.store(0, Ordering::Relaxed);
        if cancel.load(Ordering::Relaxed) {
            return Err("Cancelled".to_owned());
        }
        if let Some(local) = self.local() {
            return Ok(local);
        }
        let source = self.source.as_ref().ok_or("Movie unavailable")?;
        let path = self.cached.as_ref().ok_or("No cache directory")?;
        let dir = path.parent().ok_or("No cache directory")?;
        fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        if !dir.symlink_metadata().is_ok_and(|m| m.is_dir()) {
            return Err("Invalid cache directory".to_owned());
        }
        // Keep incomplete data out of local(), including during cancellation.
        static SERIAL: AtomicU64 = AtomicU64::new(0);
        let serial = SERIAL.fetch_add(1, Ordering::Relaxed);
        let part = path.with_extension(format!("{}-{serial}.part", std::process::id()));
        let file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&part)
            .map_err(|e| e.to_string())?;
        let result = transfer(source, &file, progress, cancel)
            .and_then(|()| verify_movie(&part))
            .and_then(|()| {
                if cancel.load(Ordering::Relaxed) {
                    return Err(io::Error::other("Cancelled"));
                }
                fs::rename(&part, path)
            });
        if let Err(e) = result {
            let _ = fs::remove_file(&part);
            return Err(e.to_string());
        }
        Ok(path.clone())
    }
}

fn verify_movie(path: &Path) -> io::Result<()> {
    let mut header = [0; 12];
    File::open(path)?.read_exact(&mut header)?;
    if &header[4..8] != b"ftyp" {
        return Err(io::Error::other("Invalid movie"));
    }
    Ok(())
}

fn transfer(url: &Url, file: &File, progress: &AtomicU64, cancel: &AtomicBool) -> io::Result<()> {
    // -q must come first to ignore ~/.curlrc. Do not follow redirects, and
    // require HTTP 200 (curl --fail alone treats redirects as successful).
    let mut child = Command::new("/usr/bin/curl")
        .env_clear()
        .args([
            "-q",
            "--silent",
            "--fail",
            "--globoff",
            "--proto",
            "=https",
            "--connect-timeout",
            "12",
            "--max-time",
            "300",
            "--speed-time",
            "20",
            "--speed-limit",
            "1024",
            "--max-filesize",
            &MAX_MOVIE.to_string(),
            "--write-out",
            "%{stderr}%{http_code}",
            "--url",
            url.as_str(),
        ])
        .stdin(Stdio::null())
        .stdout(file.try_clone()?)
        .stderr(Stdio::piped())
        .spawn()?;
    let result = (|| loop {
        let status = child.try_wait()?;
        let size = file.metadata()?.len();
        progress.store(size, Ordering::Relaxed);
        if cancel.load(Ordering::Relaxed) {
            return Err(io::Error::other("Cancelled"));
        }
        if size > MAX_MOVIE {
            return Err(io::Error::other("Movie exceeds 1 GiB"));
        }
        if let Some(status) = status {
            let mut code = [0; 3];
            if !status.success()
                || !child
                    .stderr
                    .take()
                    .is_some_and(|mut pipe| pipe.read_exact(&mut code).is_ok())
                || &code != b"200"
            {
                return Err(io::Error::other("Movie download failed"));
            }
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(100));
    })();
    if result.is_err() {
        let _ = child.kill();
        let _ = child.wait();
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const ID: &str = "11111111-2222-3333-4444-555555555555";
    const SOURCE: &str = "https://sylvan.apple.com/itunes-assets/Aerials123/v4/movie.mov";

    #[test]
    fn manifest_paths_and_sources_are_restricted() {
        assert!(valid_id(ID));
        assert!(!valid_id("../11111-2222-3333-4444-555555555555"));
        assert!(!valid_id("11111111222233334444555555555555"));
        assert!(label(&json!({"accessibilityLabel":"x\ny"}), None).is_none());
        let dark = json!({"accessibilityLabel":"macOS","variant":{"appearance":"dark"}});
        assert_eq!(label(&dark, None).as_deref(), Some("macOS Dark"));
        assert!(movie_url(SOURCE).is_some());
        for url in [
            "http://sylvan.apple.com/itunes-assets/movie.mov",
            "https://sylvan.apple.com.invalid/itunes-assets/movie.mov",
            "https://user@sylvan.apple.com/itunes-assets/movie.mov",
            "https://sylvan.apple.com:444/itunes-assets/movie.mov",
            "https://sylvan.apple.com/itunes-assets/../movie.mov",
            "https://sylvan.apple.com/itunes-assets/poster.png",
            "file:///tmp/movie.mov",
        ] {
            assert!(movie_url(url).is_none());
        }
    }

    #[test]
    fn catalog_prefers_local_movies_and_cancels_before_network_access() {
        let dir = std::env::temp_dir().join(format!("heion-aerial-test-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let other = "aaaaaaaa-bbbb-cccc-dddd-eeeeeeeeeeee";
        let local = dir.join(format!("{other}.mov"));
        let cache = dir.join("Aerials");
        let remote = json!({"id":ID,"accessibilityLabel":"Ocean","url-4K-SDR-240FPS":SOURCE});
        let data = json!({"assets":[
            remote, remote,
            {"id":"12345678-2222-3333-4444-555555555555", "accessibilityLabel":"Portrait",
             "url-4K-SDR-240FPS":SOURCE,"variant":{"orientation":"portrait"}},
            {"id":other,"accessibilityLabel":" Offline "},
            {"id":"../unsafe","accessibilityLabel":"Unsafe","url-4K-SDR-240FPS":SOURCE}
        ]});
        fs::write(dir.join("entries.json"), data.to_string()).unwrap();
        fs::write(&local, b"\0\0\0\x14ftypqt  ").unwrap();
        let catalog = read_catalog(&dir, &dir, &dir, Some(&cache));
        assert_eq!(catalog.len(), 2);
        assert_eq!(catalog[0].name, "Offline");
        assert_eq!(catalog[0].local(), Some(local));
        let asset = &catalog[1];
        assert_eq!(asset.id, ID);
        assert_eq!(asset.local(), None);
        let progress = AtomicU64::new(0);
        assert!(asset.download(&progress, &AtomicBool::new(true)).is_err());
        assert!(!cache.exists());
        fs::create_dir(&cache).unwrap();
        let cached = cache.join(format!("{ID}.mov"));
        fs::write(&cached, b"\0\0\0\x14ftypqt  ").unwrap();
        assert_eq!(
            asset.download(&progress, &AtomicBool::new(false)).unwrap(),
            cached
        );
        assert!(verify_movie(&cached).is_ok());
        assert!(verify_movie(&dir.join("entries.json")).is_err());
        fs::remove_dir_all(&dir).unwrap();
    }
}
