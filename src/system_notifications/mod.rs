//! Page notifications handed to the operating system.
//!
//! While Heion is the window in front, a page's notification is a toast over
//! the page (see `notifications`). Once you have gone to another window, a
//! toast there reaches nobody, so the notification goes to macOS's
//! Notification Centre, the Linux desktop's notification server, or Windows'
//! own toasts as well. Clicking it there brings Heion forward on the tab that
//! raised it, by way of `WakerEvent::NotificationActivated`.
//!
//! Each platform keys a notification on the tab and the page's tag, so a page
//! that reuses a tag replaces its earlier notification rather than piling up,
//! as the spec asks.

use crate::state::TabId;

#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "windows")]
mod windows;

#[cfg(target_os = "macos")]
pub(crate) use macos::{install, show};
#[cfg(target_os = "windows")]
pub(crate) use windows::{install, show};

/// The page's notification, as the platforms are given it.
pub struct Outgoing {
    pub tab: TabId,
    pub title: String,
    pub body: String,
    /// The page's tag, or empty when it gave none.
    pub tag: String,
    /// The page asked for no sound.
    pub silent: bool,
    /// The page's icon, shown beside the text.
    pub icon: Option<Picture>,
    /// The page's larger image, where the platform shows one.
    pub image: Option<Picture>,
}

/// An image a page sent with its notification, as straight RGBA.
pub struct Picture {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

/// Images larger than this on either side are not passed on: every platform
/// scales them down to a thumbnail anyway, and a page could otherwise hand
/// over hundreds of megabytes.
const LARGEST_SIDE: u32 = 4096;

/// The largest side a picture is passed on at.
const SHOWN_SIDE: u32 = 512;

impl Picture {
    /// One frame of a page's decoded image, if it is one that can be passed
    /// on. `picture!` reads the frame out of the engine's image.
    pub fn from_frame(
        format: servo::PixelFormat,
        width: u32,
        height: u32,
        bytes: &[u8],
    ) -> Option<Self> {
        if width == 0 || height == 0 || width > LARGEST_SIDE || height > LARGEST_SIDE {
            return None;
        }
        let length = (width as usize) * (height as usize) * 4;
        let bytes = bytes.get(..length)?;
        let rgba = match format {
            servo::PixelFormat::RGBA8 => bytes.to_vec(),
            servo::PixelFormat::BGRA8 => bytes
                .as_chunks::<4>()
                .0
                .iter()
                .flat_map(|px| [px[2], px[1], px[0], px[3]])
                .collect(),
            _ => return None,
        };
        Some(
            Self {
                width,
                height,
                rgba,
            }
            .shrunk(),
        )
    }

    /// No larger than any notification shows a picture, so a big image is
    /// not carried over D-Bus or written out in full.
    fn shrunk(self) -> Self {
        if self.width <= SHOWN_SIDE && self.height <= SHOWN_SIDE {
            return self;
        }
        let Some(image) = image::RgbaImage::from_raw(self.width, self.height, self.rgba) else {
            return Self {
                width: 0,
                height: 0,
                rgba: Vec::new(),
            };
        };
        let scale = SHOWN_SIDE as f32 / self.width.max(self.height) as f32;
        let width = ((self.width as f32 * scale).round() as u32).max(1);
        let height = ((self.height as f32 * scale).round() as u32).max(1);
        let small = image::imageops::thumbnail(&image, width, height);
        Self {
            width,
            height,
            rgba: small.into_raw(),
        }
    }

    /// This image as a PNG file in Heion's own temporary folder, for the
    /// platforms that take a notification's images by path. Named after its
    /// contents, so the same icon sent again reuses one file.
    #[cfg(any(target_os = "macos", target_os = "windows"))]
    pub fn write_png(&self) -> Option<std::path::PathBuf> {
        use std::hash::{Hash, Hasher};
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        (self.width, self.height, &self.rgba).hash(&mut hasher);
        let folder = std::env::temp_dir().join("heion-notification-images");
        std::fs::create_dir_all(&folder).ok()?;
        let path = folder.join(format!("{:016x}.png", hasher.finish()));
        if !path.is_file() {
            let image = image::RgbaImage::from_raw(self.width, self.height, self.rgba.clone())?;
            if let Err(error) = image.save_with_format(&path, image::ImageFormat::Png) {
                log::info!("could not write a notification image: {error}");
                return None;
            }
        }
        Some(path)
    }
}

/// The first frame of one of a notification's images (`icon_resource`,
/// `image_resource`) as a `Picture`. A macro because the engine does not
/// export the image type by name.
macro_rules! picture {
    ($image:expr) => {
        $image.as_deref().and_then(|image| {
            let frame = image.frames.first()?;
            let bytes: &[u8] = &image.bytes;
            $crate::system_notifications::Picture::from_frame(
                image.format,
                frame.width,
                frame.height,
                bytes.get(frame.byte_range.clone())?,
            )
        })
    };
}
pub(crate) use picture;

/// The identifier a platform keys a notification on: the tab and the page's
/// tag, or the tab and a fresh number when the page gave no tag.
pub fn identifier(tab: TabId, tag: &str, fresh: u64) -> String {
    if tag.is_empty() {
        format!("heion-page-{}-{fresh}", tab.get())
    } else {
        format!("heion-page-{}-tag-{tag}", tab.get())
    }
}

/// The tab a notification identifier belongs to, if it is one of Heion's.
#[cfg(any(target_os = "macos", test))]
pub fn tab_of(identifier: &str) -> Option<TabId> {
    let rest = identifier.strip_prefix("heion-page-")?;
    let number = rest.split('-').next()?;
    number.parse().ok().map(TabId::from_raw)
}

/// Where a page's notification goes.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Delivery {
    /// A toast over the page only: Heion is in front, so it is seen there.
    Window,
    /// A toast, and the system's notification as well.
    WindowAndSystem,
}

/// Where a notification goes, given whether Heion is the window in front.
pub fn delivery(window_in_front: bool) -> Delivery {
    if window_in_front {
        Delivery::Window
    } else {
        Delivery::WindowAndSystem
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_tab_comes_back_out_of_the_identifier() {
        let tab = TabId::from_raw(42);
        assert_eq!(tab_of(&identifier(tab, "", 7)), Some(tab));
        assert_eq!(tab_of(&identifier(tab, "chat-room-1", 7)), Some(tab));
        assert_eq!(tab_of("app.heion.browser-update"), None);
        assert_eq!(tab_of("heion-page-x-1"), None);
    }

    #[test]
    fn a_tag_keys_the_notification_and_none_makes_each_new() {
        let tab = TabId::from_raw(3);
        assert_eq!(identifier(tab, "chat", 1), identifier(tab, "chat", 2));
        assert_ne!(identifier(tab, "", 1), identifier(tab, "", 2));
        assert_ne!(
            identifier(tab, "chat", 1),
            identifier(TabId::from_raw(4), "chat", 1)
        );
    }

    #[test]
    fn bgra_is_turned_round_and_short_or_huge_images_refused() {
        let picture = Picture::from_frame(servo::PixelFormat::BGRA8, 1, 1, &[1, 2, 3, 4]).unwrap();
        assert_eq!(picture.rgba, vec![3, 2, 1, 4]);
        assert!(Picture::from_frame(servo::PixelFormat::RGBA8, 2, 2, &[0; 4]).is_none());
        assert!(Picture::from_frame(servo::PixelFormat::RGBA8, 0, 1, &[]).is_none());
        assert!(Picture::from_frame(servo::PixelFormat::RGB8, 1, 1, &[0; 4]).is_none());
        assert!(Picture::from_frame(servo::PixelFormat::RGBA8, LARGEST_SIDE + 1, 1, &[]).is_none());
        let wide = Picture::from_frame(servo::PixelFormat::RGBA8, 1024, 256, &[9; 1024 * 256 * 4])
            .unwrap();
        assert_eq!((wide.width, wide.height), (SHOWN_SIDE, 128));
        assert_eq!(wide.rgba.len(), (SHOWN_SIDE * 128 * 4) as usize);
    }

    #[test]
    fn only_a_window_in_the_background_reaches_the_system() {
        assert_eq!(delivery(true), Delivery::Window);
        assert_eq!(delivery(false), Delivery::WindowAndSystem);
    }
}
