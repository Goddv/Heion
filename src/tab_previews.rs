//! Small pictures of pages, for the cards tabs show on hover.
//!
//! Each is the top of a page as it last looked in front, copied on the GPU
//! from the frame Servo painted into a texture of its own: no readback, and
//! a few hundred kilobytes a tab. A picture is retaken a moment after the
//! page last changed, so the card shows the page as it settled rather than
//! half loaded.

use std::collections::HashMap;
use std::time::{Duration, Instant};

use glow::HasContext;

use crate::state::{BrowserState, TabId, TabKind};

/// Allocate only the pixels the hover card can show. Keep the existing
/// high-density ceiling and round up to a whole 16:10 block.
fn picture_size(scale: f32) -> [i32; 2] {
    let blocks = (crate::ui::TAB_PREVIEW_WIDTH * scale / 16.)
        .ceil()
        .clamp(1., 30.) as i32;
    [blocks * 16, blocks * 10]
}

/// How long a page is left to settle before its picture is retaken.
const SETTLE: Duration = Duration::from_millis(1200);
/// Pictures kept at once; the longest untouched go first.
const KEEP: usize = 64;

/// Only pages with a picture on their hover card may be captured or kept.
/// A private tab uses the card's ordinary icon fallback.
pub fn allowed(browser: &BrowserState, enabled: bool, id: TabId) -> bool {
    enabled
        && browser.workspaces.iter().any(|space| {
            !space.private
                && space
                    .tabs
                    .iter()
                    .any(|tab| tab.id == id && !tab.pinned && tab.kind == TabKind::Web)
        })
}

struct Slot {
    size: [i32; 2],
    texture: glow::Texture,
    framebuffer: glow::Framebuffer,
    /// Set once egui knows the texture.
    id: Option<egui::TextureId>,
    taken: Instant,
}

#[derive(Default)]
pub struct TabPreviews {
    slots: HashMap<TabId, Slot>,
    /// Pages that changed since their picture, and when they last did.
    changed: HashMap<TabId, Instant>,
    /// What the chrome draws from: each tab's picture as egui knows it.
    ids: HashMap<TabId, egui::TextureId>,
    /// Pictures dropped for room inside a frame, freed at the next `sync`.
    retired: Vec<(egui::TextureId, glow::Framebuffer)>,
}

impl TabPreviews {
    pub fn ids(&self) -> &HashMap<TabId, egui::TextureId> {
        &self.ids
    }

    /// Wait for a new frame to settle. On a still page, re-enabling previews
    /// also needs a first picture, even if Servo never draws another frame.
    pub fn observe(&mut self, tab: TabId, frame_ready: bool) {
        if frame_ready {
            self.changed.insert(tab, Instant::now());
        } else if !self.slots.contains_key(&tab) {
            self.changed.entry(tab).or_insert_with(Instant::now);
        }
    }

    /// Whether `tab`'s page has a change waiting to be pictured, and how
    /// long until it may be.
    pub fn due_in(&self, tab: TabId) -> Option<Duration> {
        let at = self.changed.get(&tab)?;
        Some(SETTLE.saturating_sub(at.elapsed()))
    }

    /// Copy `tab`'s pane of the page framebuffer `source`, once its page has
    /// settled. `pane` is the pane in the framebuffer's own pixels, from its
    /// bottom left: left, bottom, right, top. The copy is of the pane's top,
    /// in the picture's shape.
    ///
    /// # Safety
    ///
    /// `source` must be a live framebuffer of `gl`'s context, holding the
    /// page as Servo last painted it.
    pub unsafe fn capture(
        &mut self,
        gl: &glow::Context,
        tab: TabId,
        source: glow::Framebuffer,
        pane: [i32; 4],
        scale: f32,
    ) {
        if self.due_in(tab) != Some(Duration::ZERO) {
            return;
        }
        let [left, bottom, right, top] = pane;
        let width = right - left;
        if width < 16 || top - bottom < 16 {
            return;
        }
        let height = ((width as f32 * crate::ui::TAB_PICTURE_ASPECT) as i32).min(top - bottom);
        let size = picture_size(scale);
        if self.slots.get(&tab).is_none_or(|slot| slot.size != size) {
            // Moving between displays may change the required resolution.
            // Keep the old image if allocation fails.
            // SAFETY: the caller's context is current.
            let Some(slot) = (unsafe { new_slot(gl, size) }) else {
                return;
            };
            if self.slots.contains_key(&tab) {
                self.retire(gl, tab);
            } else if self.slots.len() >= KEEP
                && let Some((&oldest, _)) = self.slots.iter().min_by_key(|(_, slot)| slot.taken)
            {
                self.retire(gl, oldest);
            }
            self.slots.insert(tab, slot);
        }
        let Some(slot) = self.slots.get_mut(&tab) else {
            return;
        };
        // SAFETY: both framebuffers are live in this context. The blit
        // reads and writes GPU storage only; the bindings and scissor it
        // changes are put back.
        unsafe {
            let read = gl.get_parameter_framebuffer(glow::READ_FRAMEBUFFER_BINDING);
            let draw = gl.get_parameter_framebuffer(glow::DRAW_FRAMEBUFFER_BINDING);
            let scissor = gl.is_enabled(glow::SCISSOR_TEST);
            gl.disable(glow::SCISSOR_TEST);
            gl.bind_framebuffer(glow::READ_FRAMEBUFFER, Some(source));
            gl.bind_framebuffer(glow::DRAW_FRAMEBUFFER, Some(slot.framebuffer));
            // Upside down on the way: the framebuffer's rows run from the
            // bottom, an egui texture's from the top.
            gl.blit_framebuffer(
                left,
                top - height,
                right,
                top,
                0,
                size[1],
                size[0],
                0,
                glow::COLOR_BUFFER_BIT,
                glow::LINEAR,
            );
            gl.bind_framebuffer(glow::READ_FRAMEBUFFER, read);
            gl.bind_framebuffer(glow::DRAW_FRAMEBUFFER, draw);
            if scissor {
                gl.enable(glow::SCISSOR_TEST);
            }
        }
        slot.taken = Instant::now();
        self.changed.remove(&tab);
    }

    /// Hand new pictures to egui and release any the browser no longer wants.
    /// Outside the frame, where the painter is free.
    pub fn sync(&mut self, painter: &mut egui_glow::Painter, live: impl Fn(TabId) -> bool) {
        for (id, framebuffer) in self.retired.drain(..) {
            // SAFETY: the framebuffer is ours alone; egui deletes the texture.
            unsafe { painter.gl().delete_framebuffer(framebuffer) };
            painter.free_texture(id);
        }
        for (tab, slot) in self.slots.extract_if(|tab, _| !live(*tab)) {
            release(painter, slot);
            self.ids.remove(&tab);
        }
        self.changed.retain(|tab, _| live(*tab));
        for (tab, slot) in &mut self.slots {
            if slot.id.is_none() {
                let id = painter.register_native_texture(slot.texture);
                slot.id = Some(id);
                self.ids.insert(*tab, id);
            }
        }
    }

    /// The current frame can still reference an evicted or resized image.
    /// Wait until the next sync to release it through egui.
    fn retire(&mut self, gl: &glow::Context, tab: TabId) {
        if let Some(slot) = self.slots.remove(&tab) {
            self.ids.remove(&tab);
            match slot.id {
                Some(id) => self.retired.push((id, slot.framebuffer)),
                // SAFETY: never handed to egui, so it is still only ours.
                None => unsafe {
                    gl.delete_framebuffer(slot.framebuffer);
                    gl.delete_texture(slot.texture);
                },
            }
        }
    }
}

/// A texture of the picture's size with a framebuffer to draw into it.
///
/// # Safety
///
/// `gl`'s context must be current.
unsafe fn new_slot(gl: &glow::Context, size: [i32; 2]) -> Option<Slot> {
    // SAFETY: plain object creation in the current context; the texture
    // binding is put back.
    unsafe {
        let texture = gl.create_texture().ok()?;
        let bound = gl.get_parameter_texture(glow::TEXTURE_BINDING_2D);
        gl.bind_texture(glow::TEXTURE_2D, Some(texture));
        gl.tex_image_2d(
            glow::TEXTURE_2D,
            0,
            glow::RGBA8 as i32,
            size[0],
            size[1],
            0,
            glow::RGBA,
            glow::UNSIGNED_BYTE,
            glow::PixelUnpackData::Slice(None),
        );
        for (parameter, value) in [
            (glow::TEXTURE_MIN_FILTER, glow::LINEAR),
            (glow::TEXTURE_MAG_FILTER, glow::LINEAR),
            (glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE),
            (glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE),
        ] {
            gl.tex_parameter_i32(glow::TEXTURE_2D, parameter, value as i32);
        }
        gl.bind_texture(glow::TEXTURE_2D, bound);
        let Ok(framebuffer) = gl.create_framebuffer() else {
            gl.delete_texture(texture);
            return None;
        };
        let draw = gl.get_parameter_framebuffer(glow::DRAW_FRAMEBUFFER_BINDING);
        gl.bind_framebuffer(glow::DRAW_FRAMEBUFFER, Some(framebuffer));
        gl.framebuffer_texture_2d(
            glow::DRAW_FRAMEBUFFER,
            glow::COLOR_ATTACHMENT0,
            glow::TEXTURE_2D,
            Some(texture),
            0,
        );
        let complete =
            gl.check_framebuffer_status(glow::DRAW_FRAMEBUFFER) == glow::FRAMEBUFFER_COMPLETE;
        gl.bind_framebuffer(glow::DRAW_FRAMEBUFFER, draw);
        if !complete {
            gl.delete_framebuffer(framebuffer);
            gl.delete_texture(texture);
            return None;
        }
        Some(Slot {
            size,
            texture,
            framebuffer,
            id: None,
            taken: Instant::now(),
        })
    }
}

fn release(painter: &mut egui_glow::Painter, slot: Slot) {
    // SAFETY: the framebuffer is ours alone; egui deletes the texture.
    unsafe { painter.gl().delete_framebuffer(slot.framebuffer) };
    match slot.id {
        Some(id) => painter.free_texture(id),
        // SAFETY: never handed to egui.
        None => unsafe { painter.gl().delete_texture(slot.texture) },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn previews_cover_the_card_up_to_the_existing_retina_limit() {
        assert_eq!(picture_size(1.0), [272, 170]);
        assert_eq!(picture_size(2.0), [480, 300]);
        assert_eq!(picture_size(3.0), [480, 300]);
        for scale in [0.75, 1.0, 1.25, 1.5, 1.75] {
            let [w, h] = picture_size(scale);
            assert!(w as f32 >= crate::ui::TAB_PREVIEW_WIDTH * scale);
            assert_eq!(h as f32 / w as f32, crate::ui::TAB_PICTURE_ASPECT);
        }
    }

    #[test]
    fn a_still_page_gets_a_picture_without_postponing_it_on_every_repaint() {
        let mut previews = TabPreviews::default();
        let tab = TabId::default();
        previews.observe(tab, false);
        assert!(previews.due_in(tab).is_some());
        previews.changed.insert(tab, Instant::now() - SETTLE);
        previews.observe(tab, false);
        assert_eq!(previews.due_in(tab), Some(Duration::ZERO));
        previews.observe(tab, true);
        assert!(previews.due_in(tab).unwrap() > Duration::ZERO);
    }

    #[test]
    fn only_public_web_tabs_keep_pictures_while_previews_are_enabled() {
        let mut browser = BrowserState::new("https://example.com");
        let tab = browser.active_tab.unwrap();
        let private = browser.add_private_workspace("Private");
        let secret = browser.add_tab(private, "https://private.example");
        let internal = browser.add_heion_page(0);
        assert!(allowed(&browser, true, tab));
        assert!(!allowed(&browser, false, tab));
        assert!(!allowed(&browser, true, secret));
        assert!(!allowed(&browser, true, internal));
        browser.tab_mut(tab).unwrap().pinned = true;
        assert!(!allowed(&browser, true, tab));
        assert!(browser.remove_private_workspace(private).is_some());
        assert!(!allowed(&browser, true, secret));
    }
}
