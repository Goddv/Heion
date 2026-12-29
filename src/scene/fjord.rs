//! A fjord, painted twice: at dusk, and in the morning for the light theme.
//!
//! The land is the pictures' own. What moves is drawn over them by the
//! shader: the water, mist along the far shore, the stars, and the light that
//! comes up over it all when the scene opens. When the theme changes, one
//! picture spreads over the other from the light on the water.
//!
//! A picture is read the first time a page wants it, on a thread of its own,
//! and let go once the other has taken over.

use std::sync::{Arc, OnceLock};

use egui::epaint::RectShape;
use egui::{
    Color32, ColorImage, Context, CornerRadius, Id, Painter, Pos2, Rect, TextureFilter,
    TextureHandle, TextureOptions, Vec2, vec2,
};
use glow::HasContext as _;
use image::{RgbImage, imageops};

use super::{Look, Moment, OPENING, Place, Program, SETTLED};

const DUSK: &[u8] = include_bytes!("../../assets/afterglow/night.webp");
const MORNING: &[u8] = include_bytes!("../../assets/afterglow/day.webp");
const LAND: &str = concat!(include_str!("aurora.glsl"), include_str!("fjord.frag"));

/// How wide a picture is made for the background picker.
const SMALL: u32 = 480;

/// The top of the sky, for as long as there is no picture. The shader opens
/// out of the same colours.
pub(super) fn ground(light: bool) -> Color32 {
    if light {
        Color32::from_rgb(122, 167, 216)
    } else {
        Color32::from_rgb(11, 25, 43)
    }
}

type Slot = Arc<OnceLock<TextureHandle>>;

fn slot_id(light: bool, small: bool) -> Id {
    Id::unique(("heion_fjord", light, small))
}

/// One of the pictures, once it has been read. Asking for it is what has it
/// read.
fn read(ctx: &Context, light: bool, small: bool) -> Option<TextureHandle> {
    let mut asked = true;
    let slot = ctx.data_mut(|data| {
        data.get_temp_mut_or_insert_with(slot_id(light, small), || {
            asked = false;
            Slot::default()
        })
        .clone()
    });
    if !asked {
        let (ctx, slot) = (ctx.clone(), slot.clone());
        let started = std::thread::Builder::new()
            .name("fjord".to_owned())
            .spawn(move || {
                let Some(image) = decode(light, small) else {
                    return;
                };
                let options = TextureOptions::LINEAR.with_mipmap_mode(Some(TextureFilter::Linear));
                let _ = slot.set(ctx.load_texture("Heion fjord", image, options));
                ctx.request_repaint();
            });
        if let Err(error) = started {
            log::warn!("scene fjord: {error}");
        }
    }
    slot.get().cloned()
}

fn decode(light: bool, small: bool) -> Option<ColorImage> {
    let bytes = if light { MORNING } else { DUSK };
    let picture = image::load_from_memory_with_format(bytes, image::ImageFormat::WebP)
        .inspect_err(|error| log::warn!("scene fjord: {error}"))
        .ok()?;
    let mut picture = if small {
        picture.thumbnail(SMALL, SMALL)
    } else {
        picture
    }
    .into_rgb8();
    calm_the_top(&mut picture);
    let size = [picture.width() as usize, picture.height() as usize];
    Some(ColorImage::from_rgb(size, picture.as_raw()))
}

/// Let the sky run out into even colour at the top of the picture. On a narrow
/// page its top row goes on upwards, and there each speck would be a stripe.
fn calm_the_top(picture: &mut RgbImage) {
    let (across, deep) = (picture.width(), picture.height() / 8);
    let sky = imageops::crop_imm(picture, 0, 0, across, deep).to_image();
    let few = imageops::resize(&sky, 6, 1, imageops::FilterType::Triangle);
    let even = imageops::resize(&few, across, 1, imageops::FilterType::Triangle);
    for (x, y, pixel) in picture
        .enumerate_pixels_mut()
        .take((across * deep) as usize)
    {
        let there = y as f32 / deep as f32;
        let there = there * there * (3.0 - 2.0 * there);
        for (value, even) in pixel.0.iter_mut().zip(even.get_pixel(x, 0).0) {
            *value = egui::lerp(f32::from(even)..=f32::from(*value), there).round() as u8;
        }
    }
}

/// Where a picture of `picture` size goes on a page of `page` size.
///
/// It covers a wide page with a little to spare, for the land to lean into.
/// Covering a narrower one would cut off the slopes, so there it
/// is smaller and stands at the foot, under more of the sky at its top. The
/// far peaks keep below `rim`, where the words end: a page with little room
/// has the picture further down.
fn fit(picture: Vec2, page: Vec2, rim: f32, zoom: f32) -> Rect {
    /// How far down the picture the far peaks are.
    const PEAKS: f32 = 0.73;
    /// Over how many points it goes from standing still to being pushed.
    const SOFT: f32 = 24.0;
    /// How much of its width is always in view, down to where it would be
    /// lower than this much of the page.
    const WIDE: f32 = 0.86;
    const HIGH: f32 = 0.70;
    let Vec2 { x: across, y: down } = page / picture;
    let scale = across.max(down.min((across / WIDE).max(down * HIGH)));
    let size = picture * scale * 1.014 * (1.0 + 0.10 * (zoom - 1.0));
    // Anchor the shoreline near the bottom, even on a wide window.
    let spare = page - size;
    let from = vec2(spare.x * 0.5, spare.y.max(spare.y * 0.94));
    let over = rim - (from.y + PEAKS * size.y);
    let down = 0.5 * (over + (over * over + SOFT * SOFT).sqrt());
    Rect::from_min_size((from + vec2(0.0, down)).to_pos2(), size)
}

/// `texture` over `rect`, where [`fit`] puts it. Above the picture its top row
/// goes on.
fn lay(
    painter: &Painter,
    rect: Rect,
    corners: CornerRadius,
    texture: &TextureHandle,
    rim: f32,
    look: &Look,
) {
    let at = fit(texture.resolution_vec2(), rect.size(), rim, look.zoom);
    let uv = Rect::from_min_size(
        ((Pos2::ZERO - at.min) / at.size()).to_pos2(),
        rect.size() / at.size(),
    );
    painter.add(
        RectShape::filled(rect, corners, Color32::WHITE.gamma_multiply(look.there))
            .with_texture(texture.id(), uv),
    );
    painter.rect_filled(
        rect,
        corners,
        look.tint[2].gamma_multiply((if look.light { 0.015 } else { 0.08 }) * look.there),
    );
}

/// In the interactive preview the first click may need to decode the
/// other landscape. Keep the existing picture until the new one can fade
/// in. A static theme picker must always show its own appearance.
pub(crate) fn fjord_preview_dark(ctx: &Context, dark: bool) -> bool {
    if read(ctx, !dark, true).is_none()
        && ctx
            .data(|data| data.get_temp::<Slot>(slot_id(dark, true)))
            .is_some_and(|slot| slot.get().is_some())
    {
        return !dark;
    }
    dark
}

/// The scene as a still picture, for the background picker and wherever a
/// page is shown in small. One larger than the small picture waits for the
/// whole one, and has the small one until then.
pub(super) fn swatch(painter: &Painter, rect: Rect, corners: CornerRadius, look: &Look) {
    let ctx = painter.ctx();
    let large = rect.width() > SMALL as f32;
    let whole = large.then(|| read(ctx, look.light, false)).flatten();
    match whole.or_else(|| read(ctx, look.light, true)) {
        Some(texture) => lay(painter, rect, corners, &texture, 0.0, look),
        None => {
            let ground = ground(look.light).gamma_multiply(look.there);
            painter.rect_filled(rect, corners, ground);
        },
    }
}

/// The pictures a page is drawn from this frame.
pub(super) struct Plates {
    /// At dusk and in the morning. With only one of them there, it is both.
    pair: [TextureHandle; 2],
    /// How far the morning has come.
    day: f32,
}

impl Plates {
    /// Those `look` wants, or nothing while the first is still being read.
    pub fn wanted(ctx: &Context, look: &Look) -> Option<Self> {
        let end = f32::from(u8::from(look.light));
        let leaving = slot_id(!look.light, false);
        let old = ctx
            .data(|data| data.get_temp::<Slot>(leaving))
            .and_then(|slot| slot.get().cloned());
        let (new, old, day) = match (read(ctx, look.light, false), old) {
            (Some(new), Some(old)) if look.day != end => (new, old, look.day),
            (Some(new), _) => {
                ctx.data_mut(|data| data.remove::<Slot>(leaving));
                (new.clone(), new, end)
            },
            // The old one stays until there is something to put over it.
            (None, Some(old)) => (old.clone(), old, 1.0 - end),
            (None, None) => return None,
        };
        let pair = if look.light { [old, new] } else { [new, old] };
        Some(Self { pair, day })
    }

    /// The picture by itself, where the GPU cannot draw what moves in it.
    pub fn still(&self, painter: &Painter, rect: Rect, corners: CornerRadius, look: &Look) {
        let texture = &self.pair[usize::from(self.day >= 0.5)];
        lay(painter, rect, corners, texture, look.rim, look);
    }
}

/// What the scene is drawn with.
pub(super) struct Land {
    program: Program,
    /// See [`super::Programs::array`].
    array: glow::VertexArray,
    /// How long the scene had been open when there was a picture to open on.
    since: f32,
}

impl Land {
    /// # Safety
    ///
    /// A GL context must be current.
    pub unsafe fn new(gl: &glow::Context, moment: &Moment) -> Option<Self> {
        // SAFETY: a current context, which the caller promises.
        unsafe {
            if super::drawn_by_the_cpu(gl) {
                return None;
            }
            let program = Program::new(
                gl,
                "fjord",
                super::CORNERS,
                LAND,
                &[
                    "view", "scale", "corner", "time", "intro", "there", "low", "mid", "high",
                    "pointer", "ripple", "sun", "stars", "day", "plate", "dusk", "morning",
                ],
            )?;
            Some(Self {
                program,
                array: gl.create_vertex_array().ok()?,
                since: moment.opening,
            })
        }
    }

    /// Returns whether it has opened, and need not be drawn again for that.
    ///
    /// # Safety
    ///
    /// The context this was made on must be current, with the framebuffer to
    /// draw into bound and its scissor set.
    pub unsafe fn draw(
        &self,
        painter: &egui_glow::Painter,
        at: Place,
        look: &Look,
        moment: &Moment,
        plates: &Plates,
    ) -> bool {
        let gl = painter.gl();
        let [Some(dusk), Some(morning)] = plates
            .pair
            .each_ref()
            .map(|each| painter.texture(each.id()))
        else {
            return false;
        };
        // The scene opens once the picture is there, however long it took.
        let intro = if moment.opening < SETTLED {
            moment.opening - self.since
        } else {
            SETTLED
        };
        let page = at.page();
        let plate = fit(plates.pair[0].resolution_vec2(), page, look.rim, look.zoom);
        let set = |name: &str, value: &[f32]| {
            // SAFETY: a current context, as the caller promises, with the
            // program put in use below before the first of these.
            unsafe { self.program.set(gl, name, value) };
        };
        // SAFETY: as the caller promises. The state changed here is what egui
        // sets again for itself after a callback.
        unsafe {
            gl.bind_vertex_array(Some(self.array));
            gl.viewport(at.view[0], at.view[1], at.view[2], at.view[3]);
            gl.blend_equation(glow::FUNC_ADD);
            gl.blend_func(glow::ONE, glow::ONE_MINUS_SRC_ALPHA);
            gl.use_program(Some(self.program.program));
            gl.active_texture(glow::TEXTURE1);
            gl.bind_texture(glow::TEXTURE_2D, Some(morning));
            gl.active_texture(glow::TEXTURE0);
            gl.bind_texture(glow::TEXTURE_2D, Some(dusk));
            gl.uniform_1_i32(self.program.at("dusk"), 0);
            gl.uniform_1_i32(self.program.at("morning"), 1);
            set("view", &at.edges());
            set("scale", &[at.scale]);
            set("corner", &at.corner());
            set("time", &[moment.time]);
            set("intro", &[intro]);
            set("there", &[look.there]);
            self.program.tint(gl, look.tint);
            set(
                "pointer",
                &[moment.pointer.x, moment.pointer.y, moment.presence],
            );
            let (from, age) = moment.ripple.unwrap_or((Vec2::ZERO, -1.0));
            set("ripple", &[from.x, from.y, age]);
            set("sun", &[look.sun]);
            set("stars", &[look.stars]);
            set("day", &[plates.day]);
            set(
                "plate",
                &[plate.min.x, plate.min.y, plate.width(), plate.height()],
            );
            gl.draw_arrays(glow::TRIANGLES, 0, 3);
        }
        intro >= OPENING
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PICTURE: Vec2 = Vec2::new(1586.0, 992.0);

    #[test]
    fn both_pictures_can_be_read_and_are_the_same_place() {
        let [dusk, morning] = [false, true].map(|light| decode(light, false).expect("a picture"));
        assert_eq!(dusk.height(), morning.height());
        assert!(dusk.width().abs_diff(morning.width()) <= 1);
        // Every driver Heion draws with takes a texture this large.
        assert!(dusk.width().max(dusk.height()) <= 2048);
        let small = decode(true, true).expect("a small one");
        assert_eq!(small.width(), SMALL as usize);
        // A jump in the top row would be a stripe in the sky above it.
        for each in [dusk, morning, small] {
            let smooth = |two: &[Color32]| (0..3).all(|c| two[0][c].abs_diff(two[1][c]) <= 1);
            assert!(each.pixels()[..each.width()].windows(2).all(smooth));
        }
    }

    #[test]
    fn the_picture_covers_the_page_below_the_sky() {
        for page in [
            vec2(1180.0, 880.0),
            vec2(1900.0, 820.0),
            vec2(520.0, 860.0),
            vec2(300.0, 200.0),
        ] {
            for (rim, zoom) in [(0.3, 1.0), (0.62, 0.98), (0.755, 1.9)] {
                let at = fit(PICTURE, page, page.y * rim, zoom);
                assert!(
                    at.min.x <= 0.0 && at.max.x >= page.x && at.max.y >= page.y,
                    "{page:?} at {rim} and {zoom} has {at:?}"
                );
            }
        }
    }

    #[test]
    fn the_shoreline_and_its_reflection_stay_in_view() {
        for page in [vec2(520.0, 860.0), vec2(1200.0, 800.0), vec2(1920.0, 880.0)] {
            let at = fit(PICTURE, page, page.y * 0.64, 1.05);
            let shore = at.min.y + 0.879 * at.height();
            assert!(
                shore < page.y * 0.94 && shore > page.y * 0.70,
                "{page:?} {shore}"
            );
        }
    }

    #[test]
    fn the_far_peaks_keep_below_the_words() {
        for page in [vec2(1180.0, 880.0), vec2(1100.0, 560.0), vec2(520.0, 860.0)] {
            for share in [0.2, 0.5, 0.8] {
                let rim = page.y * share;
                let at = fit(PICTURE, page, rim, 1.0);
                assert!(at.min.y + 0.73 * at.height() >= rim, "{page:?} {share}");
            }
        }
        // With room to spare the picture is where it would be without words.
        let page = vec2(1180.0, 880.0);
        let near = fit(PICTURE, page, 200.0, 1.0).min.y;
        let far = fit(PICTURE, page, 0.0, 1.0).min.y;
        assert!((near - far).abs() < 1.0, "{near} and {far}");
    }

    #[test]
    fn preview_switch_waits_for_the_requested_picture() {
        let ctx = Context::default();
        let day = Slot::default();
        let night = Slot::default();
        ctx.data_mut(|data| {
            data.insert_temp(slot_id(true, true), day.clone());
            data.insert_temp(slot_id(false, true), night.clone());
        });
        let image = || {
            ctx.load_texture(
                "preview",
                ColorImage::filled([1, 1], Color32::WHITE),
                TextureOptions::LINEAR,
            )
        };
        night.get_or_init(image);
        assert!(fjord_preview_dark(&ctx, false));
        day.get_or_init(image);
        assert!(!fjord_preview_dark(&ctx, false));
        assert!(fjord_preview_dark(&ctx, true));
    }

    #[test]
    fn a_theme_change_keeps_the_old_picture_until_the_new_one_is_there() {
        let ctx = Context::default();
        let mut look = Look::new(super::super::Scene::Fjord, true, Color32::WHITE, 0.0, 300.0);
        let wait = |look: &Look| {
            for _ in 0..12_000 {
                if let Some(plates) = Plates::wanted(&ctx, look)
                    && read(&ctx, look.light, false).is_some()
                {
                    return plates;
                }
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
            panic!("no picture was read");
        };
        assert_eq!(wait(&look).day, 0.0);

        // The theme has changed and the change is on its way.
        look.light = true;
        look.day = 0.4;
        let plates = Plates::wanted(&ctx, &look).expect("the old picture at least");
        assert!(plates.day == 0.0 || plates.day == 0.4);
        wait(&look);
        let plates = Plates::wanted(&ctx, &look).expect("both");
        assert_eq!(plates.day, 0.4);
        assert_ne!(plates.pair[0].id(), plates.pair[1].id());

        // It has arrived, and the old picture is let go.
        look.day = 1.0;
        let plates = Plates::wanted(&ctx, &look).expect("the new one");
        assert_eq!(plates.pair[0].id(), plates.pair[1].id());
        assert!(
            ctx.data(|data| data.get_temp::<Slot>(slot_id(false, false)))
                .is_none()
        );
    }
}
