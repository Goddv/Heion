//! A picture of the window, taken by the window.
//!
//! Nothing outside the process can screenshot this application without the
//! operating system's screen-recording permission, which a build machine does
//! not have and a developer should not have to grant to check that a chrome
//! matches the design it was drawn from. So the chrome takes its own: the
//! renderer already reads the framebuffer back every frame to frost against,
//! and this is the same read at full size, written out as a PNG.
//!
//! Debug builds only, and only when asked:
//!
//! ```text
//! HEION_SHOT=/tmp/chrome.png HEION_SHOT_FRAME=90 heion heion://newtab
//! ```
//!
//! `HEION_SHOT_NAV` navigates somewhere `HEION_SHOT_NAV_BEFORE` frames before
//! the picture, which is the only way to photograph a page transition: one
//! exists solely in the middle of itself.
//!
//! It waits `HEION_SHOT_FRAME` frames — the default is enough for a wallpaper
//! to arrive and an aurora to settle — then writes the file and asks the event
//! loop to quit. Combined with a throwaway `HOME`, which is where the settings
//! file lives, that makes any arrangement reachable and comparable without
//! touching anybody's profile.

use std::path::PathBuf;

pub struct Shot {
    path: PathBuf,
    at: u32,
    frame: u32,
    /// Somewhere to go a few frames before the picture is taken.
    ///
    /// A page transition only exists in the middle of itself, and a harness
    /// that can only photograph a resting window can never see one. This
    /// navigates on cue so the shot lands mid-crossing.
    nav: Option<String>,
    /// How many frames before the shot to go there.
    nav_before: u32,
}

/// Hold the sidebar's reveal open, so a picture can be taken of it.
///
/// The reveal is opened by the pointer reaching the window's edge, and the
/// harness has no pointer — so the one piece of chrome that only exists while
/// something is being hovered was the one piece it could never photograph.
/// Debug builds only, like everything else here.
/// `HEION_SHOT_PEEK=<pass>` holds it open until that pass and then lets go, so
/// the *closing* half — which is where two address pills briefly exist at once
/// — can be photographed too. Bare `HEION_SHOT_PEEK=1` holds it open for good.
pub fn peek_forced(pass: u64) -> bool {
    /// Read once. This is asked on every frame, from the middle of the
    /// chrome's layout, and an environment lookup per frame is a cost the
    /// shipped browser should not carry for a harness it cannot use.
    static UNTIL: std::sync::LazyLock<Option<u64>> = std::sync::LazyLock::new(|| {
        if !cfg!(debug_assertions) {
            return None;
        }
        match std::env::var("HEION_SHOT_PEEK") {
            // Anything that is not a pass number means "hold it open".
            Ok(value) => Some(
                value
                    .parse::<u64>()
                    .ok()
                    .filter(|at| *at > 1)
                    .unwrap_or(u64::MAX),
            ),
            Err(_) => None,
        }
    });
    UNTIL.is_some_and(|until| pass < until)
}

/// The window's size, in points, to open at.
///
/// `HEION_SHOT_SIZE=<width>x<height>`, so a page can be photographed narrow,
/// short and wide and compared. Debug builds only.
pub fn window_size() -> Option<(f64, f64)> {
    if !cfg!(debug_assertions) {
        return None;
    }
    let value = std::env::var("HEION_SHOT_SIZE").ok()?;
    let (width, height) = value.split_once('x')?;
    Some((width.parse().ok()?, height.parse().ok()?))
}

/// Which section of Settings to show, by its place in the list.
///
/// `HEION_SHOT_SETTINGS=<n>`, with `heion://settings` as the page. Debug
/// builds only.
pub fn settings_section() -> Option<usize> {
    if !cfg!(debug_assertions) {
        return None;
    }
    std::env::var("HEION_SHOT_SETTINGS").ok()?.parse().ok()
}

/// Whether surfaces are drawn by the window rather than by the system.
///
/// The system puts its own glass, and what is on it, over the window once the
/// window is done, so a picture the window takes of itself would have holes
/// where they go. While one is being taken, they are drawn. Debug builds only.
///
/// `HEION_SHOT_NATIVE=1` leaves it to the system, for a window that is looked
/// at from outside while `HEION_SHOT_HAND` works it.
pub fn draws_glass() -> bool {
    static ASKED: std::sync::LazyLock<bool> = std::sync::LazyLock::new(|| {
        cfg!(debug_assertions)
            && std::env::var_os("HEION_SHOT").is_some()
            && std::env::var_os("HEION_SHOT_NATIVE").is_none()
    });
    *ASKED
}

/// Which step of the first run to open on.
///
/// `HEION_SHOT_SETUP=<n>`. The setup is eight steps deep and every one of them is
/// reached by pressing a button, so without this the harness can photograph the
/// first and nothing after it. Debug builds only.
pub fn setup_step() -> Option<u8> {
    if !cfg!(debug_assertions) {
        return None;
    }
    std::env::var("HEION_SHOT_SETUP")
        .ok()
        .and_then(|value| value.parse().ok())
}

/// A press and a release addressed only to the debug window. These go
/// through the same egui path as a pointer step, never a global event tap.
fn hand_key(step: &str, frame: u32) -> Option<egui::Event> {
    let (at, key) = step.split_once(":key:")?;
    let elapsed = frame.checked_sub(at.parse().ok()?)?;
    if elapsed > 1 {
        return None;
    }
    let (name, modifiers) = key
        .strip_prefix("Cmd+")
        .map_or((key, egui::Modifiers::NONE), |name| {
            (name, egui::Modifiers::COMMAND)
        });
    Some(egui::Event::Key {
        key: egui::Key::from_name(name)?,
        physical_key: None,
        pressed: elapsed == 0,
        repeat: false,
        modifiers,
    })
}

impl Shot {
    /// Asked for, or not. Absent in a release build whatever the environment
    /// says: a browser that can be told to write a picture of itself somewhere
    /// is not a browser anybody should ship.
    pub fn from_env() -> Option<Shot> {
        if !cfg!(debug_assertions) {
            return None;
        }
        let path = PathBuf::from(std::env::var_os("HEION_SHOT")?);
        let at = std::env::var("HEION_SHOT_FRAME")
            .ok()
            .and_then(|value| value.parse().ok())
            .unwrap_or(90);
        Some(Shot {
            path,
            at,
            frame: 0,
            nav: std::env::var("HEION_SHOT_NAV")
                .ok()
                .filter(|url| !url.is_empty()),
            nav_before: std::env::var("HEION_SHOT_NAV_BEFORE")
                .ok()
                .and_then(|value| value.parse().ok())
                .unwrap_or(6),
        })
    }

    /// Whether this frame should change the layout.
    ///
    /// `HEION_SHOT_CYCLE=<n>` presses ⌘S every `n` frames. The sidebar's morph
    /// — the animation that opens and closes it — only exists between two
    /// layouts, so without this the harness can photograph both ends of it and
    /// never the middle, which is where anything that goes wrong goes wrong.
    pub fn cycle(&self) -> bool {
        let Ok(every) = std::env::var("HEION_SHOT_CYCLE") else {
            return false;
        };
        every
            .parse::<u32>()
            .ok()
            .filter(|every| *every > 0)
            .is_some_and(|every| self.frame > 0 && self.frame.is_multiple_of(every))
    }

    /// Whether this frame should make a new Space.
    ///
    /// `HEION_SHOT_NEW_SPACE=<n>` does what **New Space** does on frame `n`,
    /// so the name and colour asked of a new Space can be photographed
    /// without a pointer to open the menu it is in.
    pub fn new_space(&self) -> bool {
        std::env::var("HEION_SHOT_NEW_SPACE")
            .ok()
            .and_then(|frame| frame.parse::<u32>().ok())
            .is_some_and(|frame| self.frame == frame)
    }

    /// What the pointer does this frame.
    ///
    /// `HEION_SHOT_HAND=<frame>:<x>,<y>` moves it there, in points, on that
    /// frame, and a `!` after that presses it as well. Several, one after
    /// another, are parted by semicolons. So what lights up under the pointer
    /// can be photographed, and so can a menu that a press opens.
    /// `<frame>:"<words>` types them instead, into whatever has the keyboard.
    /// `<frame>:key:Enter` presses Enter, `<frame>:key:Cmd+L` starts
    /// address entry. A key is released on the following frame.
    pub fn hand(&self) -> Vec<egui::Event> {
        let Ok(moves) = std::env::var("HEION_SHOT_HAND") else {
            return Vec::new();
        };
        let mut events = Vec::new();
        for each in moves.split(';') {
            if let Some(key) = hand_key(each, self.frame) {
                events.push(key);
                continue;
            }
            if let Some((frame, words)) = each.split_once(":\"") {
                if frame.parse() == Ok(self.frame) {
                    events.push(egui::Event::Text(words.to_owned()));
                }
                continue;
            }
            let press = each.ends_with('!');
            let Some((frame, at)) = each.trim_end_matches('!').split_once(':') else {
                continue;
            };
            let (Ok(frame), Some((x, y))) = (frame.parse::<u32>(), at.split_once(',')) else {
                continue;
            };
            let (Ok(x), Ok(y)) = (x.parse(), y.parse()) else {
                continue;
            };
            let pos = egui::pos2(x, y);
            if self.frame == frame {
                events.push(egui::Event::PointerMoved(pos));
            }
            // Pressed once what is there knows the pointer is over it.
            for (after, pressed) in [(3, true), (5, false)] {
                if press && self.frame == frame + after {
                    events.push(egui::Event::PointerButton {
                        pos,
                        button: egui::PointerButton::Primary,
                        pressed,
                        modifiers: egui::Modifiers::NONE,
                    });
                }
            }
        }
        events
    }

    /// Where to go this frame, if this is the frame to go.
    ///
    /// Called at the top of a redraw, before anything is drawn, so the
    /// navigation is applied to the frame that is about to be painted.
    pub fn navigate(&mut self) -> Option<String> {
        (self.frame + 1 == self.at.saturating_sub(self.nav_before)).then(|| self.nav.take())?
    }

    /// Count a frame, and take the picture on the one that was asked for.
    ///
    /// Returns whether the application should now quit. Must be called after
    /// the chrome has been painted and before the buffers are swapped —
    /// afterwards the back buffer's contents are undefined, which on this
    /// driver means a picture of whatever was on screen two frames ago.
    pub fn tick(&mut self, gl: &glow::Context, size: (u32, u32)) -> bool {
        self.frame += 1;
        if self.frame < self.at {
            return false;
        }
        let (width, height) = (size.0.max(1) as i32, size.1.max(1) as i32);
        let mut pixels = vec![0_u8; (width * height * 4) as usize];
        // SAFETY: a current context with the window's framebuffer bound, which
        // is what the caller has just painted into. `read_pixels` writes as
        // many bytes as the pack state says rather than as many as the slice
        // holds, so alignment and row length are set explicitly here and put
        // back after — the same care `backdrop::Capture` takes, and for the
        // same reason.
        unsafe {
            use glow::HasContext as _;
            let alignment = gl.get_parameter_i32(glow::PACK_ALIGNMENT);
            let row_length = gl.get_parameter_i32(glow::PACK_ROW_LENGTH);
            gl.pixel_store_i32(glow::PACK_ALIGNMENT, 4);
            gl.pixel_store_i32(glow::PACK_ROW_LENGTH, 0);
            gl.read_pixels(
                0,
                0,
                width,
                height,
                glow::RGBA,
                glow::UNSIGNED_BYTE,
                glow::PixelPackData::Slice(Some(&mut pixels)),
            );
            gl.pixel_store_i32(glow::PACK_ALIGNMENT, alignment);
            gl.pixel_store_i32(glow::PACK_ROW_LENGTH, row_length);
        }
        // GL's origin is the bottom left and every image format's is the top,
        // so the rows come back upside down.
        let stride = (width * 4) as usize;
        let flipped: Vec<u8> = pixels
            .chunks_exact(stride)
            .rev()
            .flat_map(<[u8]>::to_vec)
            .collect();
        match image::RgbaImage::from_raw(width as u32, height as u32, flipped) {
            Some(image) => match image.save(&self.path) {
                Ok(()) => log::warn!("wrote {}", self.path.display()),
                Err(error) => log::warn!("could not write {}: {error}", self.path.display()),
            },
            None => log::warn!("the framebuffer did not come back the size it said"),
        }
        true
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn simulated_keys_press_once_and_release_locally() {
        use egui::{Event, Key, Modifiers};
        for frame in [11, 12] {
            let Some(Event::Key {
                key: Key::L,
                pressed,
                repeat: false,
                modifiers,
                ..
            }) = super::hand_key("11:key:Cmd+L", frame)
            else {
                panic!("missing key")
            };
            assert_eq!(pressed, frame == 11);
            assert_eq!(modifiers, Modifiers::COMMAND);
        }
        for frame in [10, 13, 925] {
            assert!(super::hand_key("11:key:Enter", frame).is_none());
        }
        assert!(super::hand_key("11:120,60!", 11).is_none());
        assert!(super::hand_key("11:\"a:key:Enter", 11).is_none());
    }
}
