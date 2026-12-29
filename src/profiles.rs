//! Profiles: separate people, or separate lives, in one browser.
//!
//! Each profile is a folder of its own, holding its settings, Spaces, tabs,
//! history, bookmarks, cookies, site storage and the index of its saved
//! logins, whose passwords sit in the Keychain under the profile's own name.
//! The engine is pointed at one folder when it starts and cannot be pointed
//! at another while it runs, so changing profile reopens Heion on it.
//!
//! The first profile is the folder Heion has always used, so nothing moves
//! when profiles arrive. Others live beside it, under `Heion Profiles`, with
//! the list of them and which one opens next.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use serde::{Deserialize, Serialize};

/// The profile that was there before profiles were.
pub const DEFAULT: &str = "default";

/// Older builds kept shared avatars here and also assigned this id to a
/// profile named Photos. Existing ids still name the same data and Keychain.
const LEGACY_PHOTOS: &str = "photos";

/// The longest name a profile can carry, in characters.
pub const MAX_NAME: usize = 40;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Profile {
    pub id: String,
    /// What the person called it. Empty for the first profile until it is
    /// renamed, so it reads in whatever language Heion is in.
    #[serde(default)]
    pub name: String,
}

impl Profile {
    /// The name to show.
    pub fn label(&self) -> String {
        if self.name.trim().is_empty() {
            crate::l10n::text("profiles-default-name").to_owned()
        } else {
            self.name.clone()
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Registry {
    pub profiles: Vec<Profile>,
    /// The profile Heion opens on.
    pub active: String,
}

impl Default for Registry {
    fn default() -> Self {
        Registry {
            profiles: vec![Profile {
                id: DEFAULT.to_owned(),
                name: String::new(),
            }],
            active: DEFAULT.to_owned(),
        }
    }
}

impl Registry {
    pub fn get(&self, id: &str) -> Option<&Profile> {
        self.profiles.iter().find(|profile| profile.id == id)
    }

    /// Never empty, and the active profile is always one of the list.
    fn normalise(&mut self) {
        self.profiles.retain(|profile| valid_id(&profile.id));
        let mut seen = std::collections::HashSet::new();
        self.profiles
            .retain(|profile| seen.insert(profile.id.clone()));
        if self.profiles.is_empty() {
            *self = Registry::default();
        }
        if self.get(&self.active).is_none() {
            self.active = self.profiles[0].id.clone();
        }
    }

    /// Add a profile called `name` and return its id.
    pub fn add(&mut self, name: &str) -> String {
        let name = clean_name(name);
        let base = slug(&name);
        let id = (1..)
            .map(|n| {
                if n == 1 {
                    base.clone()
                } else {
                    format!("{base}-{n}")
                }
            })
            // Keep new profile folders portable across devices. Existing ids
            // still refer to the same data and credentials.
            .find(|id| {
                id != DEFAULT
                    && id != LEGACY_PHOTOS
                    && !crate::downloads::windows_device_name(id)
                    && self.get(id).is_none()
            })
            .expect("an unused id");
        self.profiles.push(Profile {
            id: id.clone(),
            name,
        });
        id
    }

    pub fn rename(&mut self, id: &str, name: &str) -> bool {
        let name = clean_name(name);
        if name.is_empty() {
            return false;
        }
        match self.profiles.iter_mut().find(|profile| profile.id == id) {
            Some(profile) if profile.name != name => {
                profile.name = name;
                true
            },
            _ => false,
        }
    }

    /// Take a profile off the list. The one in use, and the last one, stay.
    pub fn remove(&mut self, id: &str, in_use: &str) -> bool {
        if id == in_use || self.profiles.len() < 2 || self.get(id).is_none() {
            return false;
        }
        if id == LEGACY_PHOTOS && photo_directory().is_none() {
            // Leave it in the registry so deletion can be retried.
            return false;
        }
        self.profiles.retain(|profile| profile.id != id);
        if self.active == id {
            self.active = in_use.to_owned();
        }
        true
    }
}

fn clean_name(name: &str) -> String {
    name.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .take(MAX_NAME)
        .collect()
}

/// A folder name from a profile's name: lowercase letters and digits joined
/// by hyphens, or `profile` when nothing of the name survives.
fn slug(name: &str) -> String {
    let mut slug = String::new();
    for c in name.chars().flat_map(char::to_lowercase) {
        if c.is_ascii_alphanumeric() {
            slug.push(c);
        } else if !slug.is_empty() && !slug.ends_with('-') {
            slug.push('-');
        }
    }
    let slug = slug
        .trim_end_matches('-')
        .chars()
        .take(24)
        .collect::<String>();
    let slug = slug.trim_end_matches('-').to_owned();
    if slug.is_empty() {
        "profile".to_owned()
    } else {
        slug
    }
}

/// Whether `id` is safe to use as a folder name: never a path.
fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 40
        && id
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

/// The folder Heion's first profile lives in, named for this build.
fn base_name() -> &'static str {
    if cfg!(feature = "local-fjord") {
        "Heion Fjord"
    } else if cfg!(feature = "local-widget-test") {
        "Heion Widget Test"
    } else {
        "Heion"
    }
}

/// Where profiles other than the first live, beside the first.
fn others_name() -> String {
    format!("{} Profiles", base_name())
}

fn registry_path() -> Option<PathBuf> {
    Some(
        dirs::config_dir()?
            .join(others_name())
            .join("profiles.json"),
    )
}

/// The list of profiles, as saved.
pub fn load() -> Registry {
    let mut registry: Registry = crate::store::load_or_default(registry_path());
    registry.normalise();
    registry
}

pub fn save(registry: &Registry) -> bool {
    crate::store::save(registry_path(), registry)
}

/// The profile this run of Heion is using. Decided once, at the first ask,
/// and kept for the life of the process: the engine cannot change folders
/// under itself, so neither can anything else.
pub fn active() -> &'static str {
    static ACTIVE: OnceLock<String> = OnceLock::new();
    ACTIVE.get_or_init(|| {
        // For the debug harness: a profile to open on without touching the
        // list.
        if cfg!(debug_assertions)
            && let Ok(id) = std::env::var("HEION_PROFILE")
            && valid_id(&id)
        {
            return id;
        }
        load().active
    })
}

/// The folder a profile keeps its files in.
pub fn dir(id: &str) -> Option<PathBuf> {
    if id == LEGACY_PHOTOS {
        // Reset and profile removal can both erase this whole directory.
        // Expose it only after the other profiles' avatars are safe.
        photo_directory()?;
    }
    let config = dirs::config_dir()?;
    Some(folder(&config, id))
}

/// The folder a profile's engine cache lives in.
pub fn cache_dir(id: &str) -> Option<PathBuf> {
    if id == LEGACY_PHOTOS {
        // The configured cache and data roots can be the same.
        photo_directory()?;
    }
    let caches = dirs::cache_dir()?;
    Some(folder(&caches, id))
}

fn folder(root: &Path, id: &str) -> PathBuf {
    if id == DEFAULT {
        root.join(base_name())
    } else {
        root.join(others_name()).join(id)
    }
}

/// The name a profile's passwords are filed under in the Keychain. The first
/// profile keeps the name it always had, so its saved logins stay where they
/// are.
pub fn keychain_namespace(id: &str) -> String {
    if id == DEFAULT {
        base_name().to_owned()
    } else {
        format!("{} ({id})", base_name())
    }
}

/// Delete everything a profile kept: its folder, its cache and the passwords
/// it filed in the Keychain. Only for a profile that is not running.
pub fn erase(id: &str) {
    if id == active() {
        return;
    }
    if let Some(dir) = dir(id) {
        crate::passwords::forget_profile(&dir, &keychain_namespace(id));
        if let Err(error) = std::fs::remove_dir_all(&dir)
            && error.kind() != std::io::ErrorKind::NotFound
        {
            log::warn!("could not remove {}: {error}", dir.display());
        }
    }
    if let Some(cache) = cache_dir(id) {
        let _ = std::fs::remove_dir_all(cache);
    }
    remove_photo(id);
}

/// A dot cannot occur in a profile id. Only move the old avatar files,
/// leaving any profile in the same directory exactly where it was.
fn separate_photos(root: &Path) -> std::io::Result<PathBuf> {
    let destination = root.join(".photos");
    let entries = match std::fs::read_dir(root.join(LEGACY_PHOTOS)) {
        Ok(entries) => entries,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(destination),
        Err(error) => return Err(error),
    };
    for entry in entries {
        let entry = entry?;
        let name = entry.file_name();
        if !name
            .to_str()
            .and_then(|name| name.strip_suffix(".png"))
            .is_some_and(valid_id)
            || !entry.file_type()?.is_file()
        {
            continue;
        }
        std::fs::create_dir_all(&destination)?;
        let target = destination.join(name);
        if !target.try_exists()? {
            std::fs::rename(entry.path(), target)?;
        }
    }
    Ok(destination)
}

fn photo_directory() -> Option<PathBuf> {
    static DIRECTORY: OnceLock<Option<PathBuf>> = OnceLock::new();
    DIRECTORY
        .get_or_init(|| {
            let root = dirs::config_dir()?.join(others_name());
            separate_photos(&root)
                .inspect_err(|error| {
                    log::warn!(
                        "Could not separate profile photos in {}: {error}",
                        root.display()
                    );
                })
                .ok()
        })
        .clone()
}

/// Every profile can show every other's photo.
pub fn photo_path(id: &str) -> Option<PathBuf> {
    Some(photo_directory()?.join(format!("{id}.png")))
}

/// Moved on each time a photo is set or removed, so anything showing photos
/// knows to read them again.
pub static PHOTO_GENERATION: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

fn photos_changed() {
    PHOTO_GENERATION.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
}

/// The side of the square a profile photo is stored at.
const PHOTO_SIZE: u32 = 256;

/// Make `bytes`, an image in any format Heion reads, `id`'s photo: the
/// middle square of it, at [`PHOTO_SIZE`].
pub fn set_photo(id: &str, bytes: &[u8]) -> Result<(), String> {
    let path = photo_path(id).ok_or("no folder for profile photos")?;
    let picture = image::ImageReader::new(std::io::Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|error| error.to_string())?
        .decode()
        .map_err(|error| error.to_string())?;
    let side = picture.width().min(picture.height());
    let square = picture.crop_imm(
        (picture.width() - side) / 2,
        (picture.height() - side) / 2,
        side,
        side,
    );
    let small = square.resize_exact(
        PHOTO_SIZE,
        PHOTO_SIZE,
        image::imageops::FilterType::Lanczos3,
    );
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|error| error.to_string())?;
    }
    small
        .to_rgba8()
        .save_with_format(&path, image::ImageFormat::Png)
        .map_err(|error| error.to_string())?;
    photos_changed();
    Ok(())
}

/// Go back to the initial for `id`.
pub fn remove_photo(id: &str) {
    if let Some(path) = photo_path(id) {
        let _ = std::fs::remove_file(path);
        // A downgrade may have left another copy. Never resurrect it at
        // the next launch after the person removed their picture.
        if let Some(config) = dirs::config_dir() {
            let _ = std::fs::remove_file(
                config
                    .join(others_name())
                    .join(LEGACY_PHOTOS)
                    .join(format!("{id}.png")),
            );
        }
    }
    photos_changed();
}

/// The profiles as the chrome shows them: the list, the one in use and each
/// one's photo, decoded. Kept by the app, which reads the disk, and handed
/// to `src/ui/`, which only paints what it is given.
pub struct Shown {
    pub registry: Registry,
    pub active: String,
    photos: std::collections::HashMap<String, std::sync::Arc<egui::ColorImage>>,
    generation: u64,
}

impl Shown {
    pub fn load() -> Self {
        let mut shown = Self {
            registry: load(),
            active: active().to_owned(),
            photos: Default::default(),
            generation: u64::MAX,
        };
        shown.refresh();
        shown
    }

    /// Read the photos again if one was set or removed since the last look.
    /// Cheap when nothing changed: one atomic load.
    pub fn refresh(&mut self) {
        let generation = PHOTO_GENERATION.load(std::sync::atomic::Ordering::Relaxed);
        if generation == self.generation {
            return;
        }
        self.generation = generation;
        self.photos = self
            .registry
            .profiles
            .iter()
            .filter_map(|profile| Some((profile.id.clone(), read_photo(&profile.id)?)))
            .collect();
    }

    /// A new list, after the chrome changed it; written to disk too.
    pub fn replace(&mut self, registry: Registry) {
        save(&registry);
        self.registry = registry;
        self.generation = u64::MAX;
        self.refresh();
    }

    /// `id`'s photo, if it has one.
    pub fn photo(&self, id: &str) -> Option<std::sync::Arc<egui::ColorImage>> {
        self.photos.get(id).cloned()
    }

    /// Moves on whenever a photo might have changed, for the chrome's
    /// texture cache.
    pub fn generation(&self) -> u64 {
        self.generation
    }
}

fn read_photo(id: &str) -> Option<std::sync::Arc<egui::ColorImage>> {
    let bytes = std::fs::read(photo_path(id)?).ok()?;
    let pixels = image::load_from_memory(&bytes).ok()?.into_rgba8();
    Some(std::sync::Arc::new(
        egui::ColorImage::from_rgba_unmultiplied(
            [pixels.width() as usize, pixels.height() as usize],
            pixels.as_raw(),
        ),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_list_holds_only_the_first_profile() {
        let registry = Registry::default();
        assert_eq!(registry.profiles.len(), 1);
        assert_eq!(registry.active, DEFAULT);
    }

    #[test]
    fn added_profiles_get_distinct_folder_safe_ids() {
        let mut registry = Registry::default();
        let work = registry.add("  Work   stuff ");
        let again = registry.add("Work stuff");
        let odd = registry.add("../../Ü");
        assert_eq!(work, "work-stuff");
        assert_eq!(again, "work-stuff-2");
        assert_eq!(odd, "profile");
        assert!(
            registry
                .profiles
                .iter()
                .all(|profile| valid_id(&profile.id))
        );
        assert_eq!(registry.get(&work).unwrap().name, "Work stuff");
    }

    #[test]
    fn a_profile_can_be_named_after_a_windows_device() {
        let mut registry = Registry::default();
        for name in ["Con", "PRN", "Aux", "NUL", "COM1", "lpt9"] {
            let id = registry.add(name);
            assert_eq!(id, format!("{}-2", name.to_lowercase()));
            assert_eq!(registry.get(&id).unwrap().label(), name);
        }
        assert_eq!(registry.add("Nul"), "nul-3");
        assert_eq!(registry.add("Console"), "console");
    }

    #[test]
    fn a_photos_profile_cannot_erase_another_profiles_avatar() {
        let mut registry = Registry::default();
        assert_eq!(registry.add("Photos"), "photos-2");
        let root = tempfile::tempdir().unwrap();
        let legacy = root.path().join(LEGACY_PHOTOS);
        std::fs::create_dir(&legacy).unwrap();
        std::fs::write(legacy.join("default.png"), b"other person").unwrap();
        std::fs::write(legacy.join("photos.png"), b"own photo").unwrap();
        std::fs::write(legacy.join("spaces.json"), b"open tabs").unwrap();
        let photos = separate_photos(root.path()).unwrap();
        assert_eq!(separate_photos(root.path()).unwrap(), photos);
        assert!(!valid_id(photos.file_name().unwrap().to_str().unwrap()));
        assert_eq!(
            std::fs::read(legacy.join("spaces.json")).unwrap(),
            b"open tabs"
        );
        assert_eq!(
            std::fs::read(photos.join("photos.png")).unwrap(),
            b"own photo"
        );
        std::fs::remove_dir_all(legacy).unwrap();
        assert_eq!(
            std::fs::read(photos.join("default.png")).unwrap(),
            b"other person"
        );
    }

    #[test]
    fn a_failed_avatar_migration_keeps_the_original_for_a_retry() {
        let root = tempfile::tempdir().unwrap();
        let legacy = root.path().join(LEGACY_PHOTOS);
        std::fs::create_dir(&legacy).unwrap();
        std::fs::write(legacy.join("default.png"), b"avatar").unwrap();
        std::fs::write(root.path().join(".photos"), b"occupied").unwrap();
        assert!(separate_photos(root.path()).is_err());
        assert_eq!(
            std::fs::read(legacy.join("default.png")).unwrap(),
            b"avatar"
        );
    }

    #[test]
    fn the_profile_in_use_and_the_last_one_cannot_be_removed() {
        let mut registry = Registry::default();
        assert!(!registry.remove(DEFAULT, "other"));
        let work = registry.add("Work");
        assert!(!registry.remove(&work, &work));
        registry.active = work.clone();
        assert!(registry.remove(&work, DEFAULT));
        assert_eq!(registry.active, DEFAULT);
        assert_eq!(registry.profiles.len(), 1);
    }

    #[test]
    fn a_damaged_list_is_repaired() {
        let mut registry = Registry {
            profiles: vec![
                Profile {
                    id: "../etc".to_owned(),
                    name: "x".to_owned(),
                },
                Profile {
                    id: "home".to_owned(),
                    name: "Home".to_owned(),
                },
                Profile {
                    id: "home".to_owned(),
                    name: "Twin".to_owned(),
                },
            ],
            active: "gone".to_owned(),
        };
        registry.normalise();
        assert_eq!(registry.profiles.len(), 1);
        assert_eq!(registry.active, "home");

        let mut empty = Registry {
            profiles: Vec::new(),
            active: String::new(),
        };
        empty.normalise();
        assert_eq!(empty, Registry::default());
    }

    #[test]
    fn renaming_ignores_blank_names() {
        let mut registry = Registry::default();
        assert!(!registry.rename(DEFAULT, "   "));
        assert!(registry.rename(DEFAULT, "Me"));
        assert_eq!(registry.get(DEFAULT).unwrap().label(), "Me");
    }

    #[test]
    fn the_first_profile_keeps_heions_own_folder_and_keychain_name() {
        let root = Path::new("/r");
        assert_eq!(folder(root, DEFAULT), root.join(base_name()));
        assert_eq!(folder(root, "work"), root.join(others_name()).join("work"));
        assert_eq!(keychain_namespace(DEFAULT), base_name());
        assert_ne!(keychain_namespace("work"), base_name());
    }
}
