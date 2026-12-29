//! The pictures somebody keeps as backdrops of their own.
//!
//! Each is a JPEG in the profile's `backdrops` folder, with a small copy
//! beside it for its thumbnail and for blurring. `backdrops.json` names them
//! and says how each is shown. Reading and writing pictures happens on a
//! thread; what it read comes back as [`WakerEvent::WallpaperLoaded`].

use std::collections::HashMap;
use std::io::{Cursor, Read as _};
use std::path::{Path, PathBuf};

use egui::{Context, TextureHandle};
use image::{DynamicImage, ImageDecoder as _, ImageReader, RgbaImage, imageops};
use serde::{Deserialize, Serialize};

use crate::{WakerEvent, l10n::text as tr, settings::NewTabBackground};

const MAX_BYTES: usize = 32 * 1024 * 1024;
const MAX_TEXTURE_SIZE: u32 = 3072;
/// The longer side of the small copy, and of a thumbnail made from it.
const SMALL: u32 = 960;
const THUMBNAIL: u32 = 480;
/// The longest a name taken from a file is, in characters.
const LONGEST_NAME: usize = 40;

type Proxy = winit::event_loop::EventLoopProxy<WakerEvent>;

#[derive(Clone, Copy, Debug)]
pub(crate) enum Error {
    Read,
    Format,
    Save,
    #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
    Unavailable,
}

impl Error {
    pub fn label(self) -> &'static str {
        tr(match self {
            Self::Read => "newtab-wallpaper-read-error",
            Self::Format => "newtab-wallpaper-format-error",
            Self::Save => "newtab-wallpaper-save-error",
            #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
            Self::Unavailable => "newtab-playground-unavailable",
        })
    }
}

/// Where a new picture comes from.
pub(crate) enum Input {
    File(PathBuf),
    #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
    Generated(Vec<u8>),
}

/// One picture, and how it is shown.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Picture {
    pub id: u64,
    pub name: String,
    /// How far it is darkened, from 0 to [`Picture::DARKEST`].
    pub dim: f32,
    /// How far out of focus it is, from 0 to 1.
    pub blur: f32,
    /// Which part of it stays in view where the window is another shape,
    /// from 0 to 1 each way.
    pub focus: [f32; 2],
}

impl Default for Picture {
    fn default() -> Self {
        Self {
            id: 0,
            name: String::new(),
            dim: 0.0,
            blur: 0.0,
            focus: [0.5, 0.5],
        }
    }
}

impl Picture {
    pub const DARKEST: f32 = 0.8;

    /// Its name, or what a picture without one is called.
    pub fn title(&self) -> &str {
        let name = self.name.trim();
        if name.is_empty() {
            tr("newtab-wallpaper-photo")
        } else {
            name
        }
    }
}

/// A picture as it is drawn.
#[derive(Clone)]
pub(crate) struct Photo {
    pub texture: TextureHandle,
    pub dim: f32,
    pub focus: [f32; 2],
}

/// Something done to the pictures.
#[derive(Clone, Debug)]
pub(crate) enum Change {
    /// Show this one behind new tabs.
    Show(u64),
    /// Show this one and begin changing it.
    Edit(u64),
    /// How the one being changed looks now. Nothing is kept until [`Change::Save`].
    Try(Picture),
    Save,
    Cancel,
    /// Put another picture in this one's place.
    Replace(u64),
    /// Remove it and its files.
    Delete(u64),
}

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Library {
    /// The one behind new tabs, when a picture is.
    shown: u64,
    pictures: Vec<Picture>,
}

/// What the thread read.
#[derive(Debug)]
pub(crate) struct Loaded {
    id: u64,
    /// The name to give it, for one that is new.
    added: Option<String>,
    full: Option<RgbaImage>,
    small: RgbaImage,
}

#[derive(Default)]
pub(crate) struct State {
    library: Library,
    /// The picture being changed, as it is so far.
    draft: Option<Picture>,
    full: Option<(u64, TextureHandle)>,
    small: Option<(u64, RgbaImage)>,
    /// The small copy out of focus, and by how much.
    soft: Option<(u64, f32, TextureHandle)>,
    thumbnails: HashMap<u64, TextureHandle>,
    pub busy: bool,
    pub error: Option<Error>,
    #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
    pub can_generate: bool,
}

impl State {
    /// The pictures of the profile in use, which begin to load.
    pub fn open(proxy: &Proxy) -> Self {
        let mut state = Self::default();
        let Some(folder) = folder() else {
            return state;
        };
        state.library = crate::store::load_or_default(manifest());
        if state.library.pictures.is_empty() {
            state.adopt(&folder);
        }
        let shown = state.library.shown;
        let mut ids: Vec<u64> = state.library.pictures.iter().map(|each| each.id).collect();
        // The one that is wanted first is read first.
        ids.sort_by_key(|&id| id != shown);
        if !ids.is_empty() {
            let proxy = proxy.clone();
            let _ = thread(move || {
                for id in ids {
                    let _ = proxy.send_event(WakerEvent::WallpaperLoaded(read_kept(
                        &folder,
                        id,
                        id == shown,
                    )));
                }
            });
        }
        state
    }

    /// Before there was a library there was one picture, in a file of its own.
    fn adopt(&mut self, folder: &Path) {
        let Some(old) = folder.parent().map(|dir| dir.join("new-tab-wallpaper.jpg")) else {
            return;
        };
        if old.is_file()
            && std::fs::create_dir_all(folder).is_ok()
            && std::fs::rename(&old, full_path(folder, 1)).is_ok()
        {
            self.library = Library {
                shown: 1,
                pictures: vec![Picture {
                    id: 1,
                    ..Picture::default()
                }],
            };
            self.keep();
        }
    }

    /// Whether Image Playground can make pictures here. Only Apple silicon
    /// Macs have it, so every other build answers no.
    pub fn can_generate(&self) -> bool {
        #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
        return self.can_generate;
        #[cfg(not(all(target_os = "macos", target_arch = "aarch64")))]
        false
    }

    pub fn pictures(&self) -> &[Picture] {
        &self.library.pictures
    }

    /// The picture behind new tabs, as it is being shown.
    pub fn shown(&self) -> Option<&Picture> {
        self.draft
            .as_ref()
            .filter(|draft| draft.id == self.library.shown)
            .or_else(|| self.kept(self.library.shown))
    }

    pub fn draft(&self) -> Option<&Picture> {
        self.draft.as_ref()
    }

    fn kept(&self, id: u64) -> Option<&Picture> {
        self.library.pictures.iter().find(|each| each.id == id)
    }

    /// Keep the saved choice intact while its file or thumbnail is missing.
    pub fn background(&self, choice: NewTabBackground) -> NewTabBackground {
        match choice {
            NewTabBackground::CustomImage if self.shown_texture().is_none() => {
                NewTabBackground::Grid
            },
            _ => choice,
        }
    }

    fn shown_texture(&self) -> Option<(&Picture, &TextureHandle)> {
        let picture = self.shown()?;
        let soft = self
            .soft
            .as_ref()
            .filter(|(id, ..)| *id == picture.id && picture.blur > 0.0)
            .map(|(.., texture)| texture);
        let full = self
            .full
            .as_ref()
            .filter(|(id, _)| *id == picture.id)
            .map(|(_, texture)| texture);
        // Until the picture has been read, its thumbnail stands in for it.
        let texture = soft.or(full).or_else(|| self.thumbnails.get(&picture.id))?;
        Some((picture, texture))
    }

    pub fn photo(&self) -> Option<Photo> {
        let (picture, texture) = self.shown_texture()?;
        Some(Photo {
            texture: texture.clone(),
            dim: picture.dim,
            focus: picture.focus,
        })
    }

    /// `picture` at the size of a thumbnail.
    pub fn thumbnail(&self, picture: &Picture) -> Option<Photo> {
        Some(Photo {
            texture: self.thumbnails.get(&picture.id)?.clone(),
            dim: picture.dim,
            focus: picture.focus,
        })
    }

    /// Do what was asked. [`Change::Replace`] needs a file first, so it goes
    /// through [`State::load`] instead.
    pub fn apply(&mut self, change: Change, ctx: &Context, proxy: &Proxy) {
        match change {
            Change::Show(id) => self.show(id, proxy),
            Change::Edit(id) => {
                self.show(id, proxy);
                self.draft = self.kept(id).cloned();
            },
            Change::Try(picture) => {
                if self.draft.as_ref().is_some_and(|was| was.id == picture.id) {
                    self.draft = Some(picture);
                }
            },
            Change::Save => {
                if let Some(draft) = self.draft.take()
                    && let Some(kept) = self
                        .library
                        .pictures
                        .iter_mut()
                        .find(|each| each.id == draft.id)
                {
                    *kept = draft;
                    self.keep();
                }
            },
            Change::Cancel => self.draft = None,
            Change::Replace(_) => {},
            Change::Delete(id) => self.delete(id),
        }
        self.soften(ctx);
    }

    fn show(&mut self, id: u64, proxy: &Proxy) {
        self.draft = None;
        if self.kept(id).is_none() {
            return;
        }
        if self.library.shown != id {
            self.library.shown = id;
            self.keep();
        }
        if self.full.as_ref().is_none_or(|(had, _)| *had != id)
            && let Some(folder) = folder()
        {
            let proxy = proxy.clone();
            let _ = thread(move || {
                let _ = proxy.send_event(WakerEvent::WallpaperLoaded(read_kept(&folder, id, true)));
            });
        }
    }

    fn delete(&mut self, id: u64) {
        self.library.pictures.retain(|each| each.id != id);
        if self.library.shown == id {
            self.library.shown = 0;
        }
        self.draft = None;
        self.thumbnails.remove(&id);
        self.full.take_if(|(had, _)| *had == id);
        self.small.take_if(|(had, _)| *had == id);
        self.keep();
        if let Some(folder) = folder() {
            for path in [full_path(&folder, id), small_path(&folder, id)] {
                if let Err(error) = std::fs::remove_file(&path)
                    && error.kind() != std::io::ErrorKind::NotFound
                {
                    log::warn!("could not remove {}: {error}", path.display());
                }
            }
        }
    }

    /// Read a new picture and keep it: in the place of `id`, or as one more.
    pub fn load(&mut self, input: Input, replacing: Option<u64>, proxy: Proxy) {
        self.error = None;
        let id = replacing.unwrap_or_else(|| {
            1 + self
                .library
                .pictures
                .iter()
                .map(|each| each.id)
                .max()
                .unwrap_or(0)
        });
        self.busy = thread(move || {
            let _ = proxy.send_event(WakerEvent::WallpaperLoaded(add(input, id)));
        });
        if !self.busy {
            self.error = Some(Error::Read);
        }
    }

    /// Take what the thread read. Whether it is a new picture, which is then
    /// the one shown.
    pub fn loaded(&mut self, ctx: &Context, result: Result<Box<Loaded>, Error>) -> bool {
        let loaded = match result {
            Ok(loaded) => *loaded,
            Err(error) => {
                self.busy = false;
                self.error = Some(error);
                return false;
            },
        };
        let Loaded {
            id,
            added,
            full,
            small,
        } = loaded;
        let new = added.is_some();
        if let Some(name) = added {
            self.busy = false;
            if self.kept(id).is_none() {
                self.library.pictures.push(Picture {
                    id,
                    name,
                    ..Picture::default()
                });
            }
            self.library.shown = id;
            self.keep();
        } else if self.kept(id).is_none() {
            // It was deleted while it was being read.
            return false;
        }
        let thumbnail = shrunk(&small, THUMBNAIL);
        self.thumbnails
            .insert(id, upload(ctx, "Backdrop thumbnail", &thumbnail));
        if id == self.library.shown {
            if let Some(full) = full {
                self.full = Some((id, upload(ctx, "Backdrop", &full)));
            }
            self.small = Some((id, small));
            self.soft = None;
            self.soften(ctx);
        }
        new
    }

    /// Bring the blurred copy up to date with how blurred it is to be.
    fn soften(&mut self, ctx: &Context) {
        let wanted = self
            .shown()
            .filter(|picture| picture.blur > 0.0)
            .map(|picture| (picture.id, picture.blur));
        let Some((id, blur)) = wanted else {
            self.soft = None;
            return;
        };
        if self
            .soft
            .as_ref()
            .is_some_and(|(had, by, _)| *had == id && (by - blur).abs() < 0.002)
        {
            return;
        }
        let Some((_, small)) = self.small.as_ref().filter(|(had, _)| *had == id) else {
            return;
        };
        let soft = imageops::fast_blur(small, 0.5 + 24.0 * blur * blur);
        self.soft = Some((id, blur, upload(ctx, "Blurred backdrop", &soft)));
    }

    fn keep(&self) {
        // A save that fails is in the log, and there is nothing to undo.
        let _ = crate::store::save(manifest(), &self.library);
    }
}

fn folder() -> Option<PathBuf> {
    Some(crate::settings::data_dir()?.join("backdrops"))
}

fn manifest() -> Option<PathBuf> {
    Some(folder()?.join("backdrops.json"))
}

fn full_path(folder: &Path, id: u64) -> PathBuf {
    folder.join(format!("{id}.jpg"))
}

fn small_path(folder: &Path, id: u64) -> PathBuf {
    folder.join(format!("{id}-small.jpg"))
}

/// Whether the work could be started.
fn thread(work: impl FnOnce() + Send + 'static) -> bool {
    std::thread::Builder::new()
        .name("backdrops".into())
        .spawn(work)
        .is_ok()
}

fn upload(ctx: &Context, name: &str, image: &RgbaImage) -> TextureHandle {
    ctx.load_texture(
        name,
        egui::ColorImage::from_rgba_unmultiplied(
            [image.width() as usize, image.height() as usize],
            image.as_raw(),
        ),
        egui::TextureOptions::LINEAR,
    )
}

/// `image` with its longer side no more than `side`.
fn shrunk(image: &RgbaImage, side: u32) -> RgbaImage {
    let longer = image.width().max(image.height());
    if longer <= side {
        return image.clone();
    }
    let part = |length: u32| (length * side).div_ceil(longer).max(1);
    imageops::thumbnail(image, part(image.width()), part(image.height()))
}

fn read(path: &Path) -> Result<Vec<u8>, Error> {
    let file = std::fs::File::open(path).map_err(|_| Error::Read)?;
    if !file.metadata().map_err(|_| Error::Read)?.is_file() {
        return Err(Error::Read);
    }
    let mut bytes = Vec::new();
    file.take((MAX_BYTES + 1) as u64)
        .read_to_end(&mut bytes)
        .map_err(|_| Error::Read)?;
    Ok(bytes)
}

fn decode(bytes: Vec<u8>) -> Result<RgbaImage, Error> {
    if bytes.len() > MAX_BYTES {
        return Err(Error::Format);
    }
    let mut reader = ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|_| Error::Format)?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(16_384);
    limits.max_image_height = Some(16_384);
    limits.max_alloc = Some(128 * 1024 * 1024);
    reader.limits(limits);
    let mut decoder = reader.into_decoder().map_err(|_| Error::Format)?;
    let orientation = decoder.orientation().map_err(|_| Error::Format)?;
    let mut image = DynamicImage::from_decoder(decoder).map_err(|_| Error::Format)?;
    image.apply_orientation(orientation);
    if image.width().max(image.height()) > MAX_TEXTURE_SIZE {
        image = image.thumbnail(MAX_TEXTURE_SIZE, MAX_TEXTURE_SIZE);
    }
    Ok(image.into_rgba8())
}

fn write(path: &Path, image: &RgbaImage) -> Result<(), Error> {
    let mut encoded = Vec::new();
    let rgb = DynamicImage::ImageRgba8(image.clone()).to_rgb8();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut encoded, 88)
        .encode(
            rgb.as_raw(),
            rgb.width(),
            rgb.height(),
            image::ExtendedColorType::Rgb8,
        )
        .map_err(|_| Error::Save)?;
    crate::store::write_private(path, &encoded).map_err(|_| Error::Save)
}

/// Read a picture that is kept: the whole of it, or only the small copy.
fn read_kept(folder: &Path, id: u64, whole: bool) -> Result<Box<Loaded>, Error> {
    let small = read(&small_path(folder, id)).and_then(decode);
    let full = if whole || small.is_err() {
        Some(read(&full_path(folder, id)).and_then(decode)?)
    } else {
        None
    };
    let small = match (small, &full) {
        (Ok(small), _) => small,
        (Err(_), Some(full)) => {
            let small = shrunk(full, SMALL);
            write(&small_path(folder, id), &small)?;
            small
        },
        (Err(error), None) => return Err(error),
    };
    Ok(Box::new(Loaded {
        id,
        added: None,
        full: full.filter(|_| whole),
        small,
    }))
}

fn add(input: Input, id: u64) -> Result<Box<Loaded>, Error> {
    let (bytes, name) = match input {
        Input::File(path) => {
            let name = path
                .file_stem()
                .map(|stem| stem.to_string_lossy().chars().take(LONGEST_NAME).collect());
            (read(&path)?, name.unwrap_or_default())
        },
        #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
        Input::Generated(bytes) => (bytes, String::new()),
    };
    let full = decode(bytes)?;
    let small = shrunk(&full, SMALL);
    let folder = folder().ok_or(Error::Save)?;
    write(&full_path(&folder, id), &full)?;
    write(&small_path(&folder, id), &small)?;
    Ok(Box::new(Loaded {
        id,
        added: Some(name),
        full: Some(full),
        small,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn picture(width: u32, height: u32) -> RgbaImage {
        RgbaImage::from_fn(width, height, |x, y| {
            image::Rgba([(x % 256) as u8, (y % 256) as u8, 90, 255])
        })
    }

    fn loaded(id: u64) -> Box<Loaded> {
        Box::new(Loaded {
            id,
            added: None,
            full: Some(picture(64, 36)),
            small: picture(32, 18),
        })
    }

    fn state(ids: &[u64]) -> State {
        State {
            library: Library {
                shown: ids.first().copied().unwrap_or(0),
                pictures: ids
                    .iter()
                    .map(|&id| Picture {
                        id,
                        name: format!("Picture {id}"),
                        ..Picture::default()
                    })
                    .collect(),
            },
            ..State::default()
        }
    }

    #[test]
    fn a_picture_is_kept_with_a_small_copy_and_read_back() {
        let folder = std::env::temp_dir().join(format!("heion-pictures-{}", std::process::id()));
        write(&full_path(&folder, 3), &picture(1400, 700)).unwrap();

        // The small copy is made the first time it is wanted.
        let first = read_kept(&folder, 3, true).unwrap();
        assert_eq!(first.small.dimensions(), (SMALL, SMALL / 2));
        assert_eq!(first.full.unwrap().dimensions(), (1400, 700));
        assert!(small_path(&folder, 3).is_file());
        assert!(read_kept(&folder, 3, false).unwrap().full.is_none());
        assert!(read_kept(&folder, 4, false).is_err());
        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn missing_photos_use_grid_until_the_selected_picture_is_ready() {
        use NewTabBackground::{CustomImage, Grid, Window};

        let ctx = Context::default();
        assert_eq!(State::default().background(CustomImage), Grid);
        let mut pictures = state(&[1, 2]);
        pictures.loaded(&ctx, Ok(loaded(2)));
        assert_eq!(pictures.background(CustomImage), Grid);
        pictures.loaded(&ctx, Ok(loaded(1)));
        assert_eq!(pictures.background(CustomImage), CustomImage);
        pictures.full = None;
        assert_eq!(pictures.background(CustomImage), CustomImage);
        assert_eq!(pictures.background(Window), Window);
    }

    #[test]
    fn changes_are_only_tried_until_they_are_saved() {
        let ctx = Context::default();
        let mut state = state(&[1, 2]);
        state.loaded(&ctx, Ok(loaded(1)));
        state.draft = state.kept(1).cloned();

        let mut draft = state.draft().unwrap().clone();
        draft.dim = 0.5;
        draft.blur = 0.4;
        state.draft = Some(draft);
        state.soften(&ctx);
        assert!(state.soft.is_some());
        assert!((state.photo().unwrap().dim - 0.5).abs() < f32::EPSILON);

        // Turning back leaves it as it was.
        state.draft = None;
        state.soften(&ctx);
        assert!(state.soft.is_none());
        assert!(state.photo().unwrap().dim.abs() < f32::EPSILON);
    }

    #[test]
    fn a_picture_deleted_while_it_was_read_stays_deleted() {
        let ctx = Context::default();
        let mut state = state(&[1]);
        assert!(!state.loaded(&ctx, Ok(loaded(7))));
        assert!(state.thumbnails.is_empty());
        assert_eq!(state.pictures().len(), 1);
    }

    #[test]
    fn a_library_is_read_back_as_it_was_written() {
        let mut library = state(&[4, 9]).library;
        library.pictures[1].focus = [0.2, 0.8];
        let json = serde_json::to_string(&library).unwrap();
        let read: Library = serde_json::from_str(&json).unwrap();
        assert_eq!(read.pictures, library.pictures);
        assert_eq!(read.shown, 4);
    }

    #[test]
    fn a_picture_without_a_name_still_has_a_title() {
        let mut picture = Picture::default();
        assert!(!picture.title().is_empty());
        picture.name = "  Dunes ".into();
        assert_eq!(picture.title(), "Dunes");
    }
}
