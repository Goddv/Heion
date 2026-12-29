//! Moving scenes drawn on the GPU, behind the new tab page and first run.
//!
//! Three of them. The horizon is a planet's edge seen from orbit, with an
//! aurora standing on it and stars above. The wave is a sheet of points of
//! light that rises like a range of hills. The fjord is a painted landscape
//! with moving water, night or morning as the theme is. All follow the
//! pointer, answer a click with a ring of light, and come together when the
//! page they are on opens.
//!
//! The aurora and the planet's clouds are soft, so they are drawn into a small
//! texture and stretched; the stars, the rim and the towns are drawn at full
//! size. That keeps a frame to a few passes over the page.
//!
//! Motion belongs to the caller. With it off, a scene is one still picture,
//! and nothing asks for another frame.
//!
//! Where the driver cannot build the shaders, or would run them on the CPU, a
//! small picture made here stands in for the scene, and the fjord is only its
//! painting.

mod fjord;

use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use egui::epaint::RectShape;
use egui::{Color32, CornerRadius, Id, Painter, Pos2, Rect, Ui, Vec2, pos2, vec2};
use glow::HasContext as _;

use crate::theme;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Scene {
    Fjord,
    Horizon,
    Wave,
}

/// What a scene looks like this frame, apart from its motion.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Look {
    pub scene: Scene,
    pub light: bool,
    /// How far the morning has come over the night, from 0 to 1, in the scene
    /// that has both. It is on its way after the theme has changed.
    pub day: f32,
    /// The colours at the foot, the middle and the top of the light.
    pub tint: [Color32; 3],
    /// How far down the page the planet's edge comes at its highest, in points,
    /// and the far peaks of the fjord.
    pub rim: f32,
    /// The sun coming up over the rim, from 0 to 1.
    pub sun: f32,
    /// How bright the stars are, from 0 to 1.
    pub stars: f32,
    /// The planet's size against what it is on the new tab page. Larger is
    /// nearer, with a flatter edge.
    pub zoom: f32,
    /// How much of the scene is there, for one coming in over another.
    pub there: f32,
}

impl Look {
    /// `scene` in Heion's own colours, with `accent` taking over the top of
    /// the light, and the rest of it as far as `follow` says.
    ///
    /// On a light background, limit the saturation of the aurora and
    /// particles once here for both the animated scenes and their previews.
    pub fn new(scene: Scene, dark: bool, accent: Color32, follow: f32, rim: f32) -> Self {
        const TEAL: Color32 = Color32::from_rgb(0x35, 0xd0, 0xba);
        const SKY: Color32 = Color32::from_rgb(0x5a, 0xa5, 0xd2);
        let accent = crate::rim::vivid(accent);
        let tint = if dark {
            [
                theme::mix(TEAL, accent, follow),
                theme::mix(SKY, accent, 0.35 + 0.4 * follow),
                accent,
            ]
        } else if scene == Scene::Fjord {
            [turned(accent, -0.095), turned(accent, -0.04), accent]
        } else {
            // Cool shadows at the foot of the wave, more colour at its crest.
            [
                theme::mix(
                    Color32::from_rgb(115, 145, 178),
                    turned(accent, -0.035),
                    0.32,
                ),
                theme::mix(Color32::from_rgb(137, 170, 197), accent, 0.48),
                theme::mix(
                    Color32::from_rgb(148, 166, 204),
                    turned(accent, 0.045),
                    0.55,
                ),
            ]
        };
        Self {
            scene,
            light: !dark,
            day: Self::day(dark),
            tint,
            rim,
            sun: 0.0,
            stars: 1.0,
            zoom: 1.0,
            there: 1.0,
        }
    }

    /// What [`Look::day`] is once the theme has settled.
    pub fn day(dark: bool) -> f32 {
        if dark { 0.0 } else { 1.0 }
    }

    /// The planet's radius on a page of this size.
    fn radius(size: Vec2, light: bool) -> f32 {
        // By day we are closer, looking across the sunlit cloud tops.
        (size.x * 0.85).max(size.y * 0.9) * if light { 1.55 } else { 1.0 }
    }

    /// How far below its highest point the rim has fallen `aside` points from
    /// the middle.
    pub fn drop(size: Vec2, aside: f32, light: bool) -> f32 {
        let radius = Self::radius(size, light);
        radius - (radius * radius - aside * aside).max(0.0).sqrt()
    }
}

/// `colour`, that much of a full turn further round the wheel.
fn turned(colour: Color32, by: f32) -> Color32 {
    let mut hue = egui::ecolor::Hsva::from(colour);
    hue.h = (hue.h + by).rem_euclid(1.0);
    hue.into()
}

/// Where a scene has got to: its clock, its opening, and the pointer over it.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Moment {
    pub time: f32,
    /// Seconds since the scene was first shown, which is when it opens. It
    /// does so once: the pages that share a scene share its sky.
    opening: f32,
    /// Seconds since the page opened, as its opening counts them.
    pub intro: f32,
    /// Where the pointer is on the page, in points, trailing it a little.
    pub pointer: Vec2,
    /// How much the pointer is there, from 0 to 1.
    pub presence: f32,
    ripple: Option<(Vec2, f32)>,
}

/// Long enough after opening that everything has arrived.
pub(crate) const SETTLED: f32 = 60.0;

impl Moment {
    /// A moment that shows a scene well when it does not move.
    pub const STILL: Self = Self {
        time: 14.0,
        opening: SETTLED,
        intro: SETTLED,
        pointer: Vec2::ZERO,
        presence: 0.0,
        ripple: None,
    };

    /// How far something that starts at `start` and takes `length` seconds has
    /// got, from 0 to 1, quick at first and long in settling.
    pub fn enter(&self, start: f32, length: f32) -> f32 {
        let t = 1.0 - ((self.intro - start) / length).clamp(0.0, 1.0);
        1.0 - t.powi(4)
    }

    /// The pointer's place about the middle of `size`, from -0.5 to 0.5, and
    /// nothing while it is away.
    pub fn lean(&self, size: Vec2) -> Vec2 {
        (self.pointer / size - Vec2::splat(0.5)) * self.presence
    }
}

#[derive(Clone)]
struct Clock {
    moment: Moment,
    last: f64,
    key: Option<u64>,
    seen: Vec<u64>,
    pace: f32,
}

impl Clock {
    fn at(ui: &Ui, id: Id, middle: Vec2) -> Self {
        ui.ctx()
            .data(|data| data.get_temp::<Self>(id))
            .unwrap_or_else(|| Self {
                moment: Moment {
                    time: 0.0,
                    opening: 0.0,
                    intro: 0.0,
                    pointer: middle,
                    presence: 0.0,
                    ripple: None,
                },
                last: ui.input(|input| input.time),
                key: None,
                seen: Vec::new(),
                pace: 1.0,
            })
    }

    /// Turn to the page `key` names. A page seen for the first time opens;
    /// the first of them all takes its time, and later ones are quicker,
    /// since a new tab is opened to be used.
    fn turn(&mut self, key: u64) {
        if self.key == Some(key) {
            return;
        }
        self.key = Some(key);
        if self.seen.contains(&key) {
            self.moment.intro = SETTLED;
        } else {
            self.pace = if self.seen.is_empty() { 1.0 } else { 2.2 };
            self.moment.intro = 0.0;
            self.seen.push(key);
        }
    }

    /// How long since the last frame. A slow one plays slowly rather than
    /// skipping what it missed.
    fn step(&mut self, now: f64) -> f32 {
        let step = (now - self.last).clamp(0.0, 0.05) as f32;
        self.last = now;
        step
    }
}

/// How long the opening goes on for, all of it.
pub(crate) const OPENING: f32 = 3.2;

/// Move the scene kept under `id` on to this frame. `key` names the page it is
/// behind.
pub(crate) fn advance(ui: &Ui, id: Id, area: Rect, key: u64, scene: Scene, motion: bool) -> Moment {
    let (now, focused, hover, moved) = ui.input(|input| {
        (
            input.time,
            input.focused,
            input.pointer.hover_pos(),
            input.pointer.delta() != Vec2::ZERO,
        )
    });
    let hover = hover.filter(|at| focused && area.contains(*at));
    let mut clock = Clock::at(ui, id, area.size() * 0.5);
    clock.turn(key);
    let step = clock.step(now);
    let pace = clock.pace;
    let moment = &mut clock.moment;
    let shown = if motion {
        // A software renderer or failed shader gives us a still picture.
        // The dashboard can still enter and follow the pointer over it.
        let moving = !renderer(ui.ctx())
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .is_broken(scene);
        moment.intro = (moment.intro + step * pace).min(SETTLED);
        moment.opening = (moment.opening + step).min(SETTLED);
        let opening = moment.intro.min(moment.opening) < OPENING;
        if moving && (focused || opening) {
            moment.time += step;
        }
        let follow = 1.0 - (-step * 7.0).exp();
        if let Some(at) = hover {
            let to = at - area.min;
            if moment.presence < 0.02 {
                moment.pointer = to;
            }
            moment.pointer += (to - moment.pointer) * follow;
        }
        let there = if hover.is_some() { 1.0 } else { 0.0 };
        moment.presence += (there - moment.presence) * follow;
        if (there - moment.presence).abs() < 0.004 {
            moment.presence = there;
        }
        if let Some((_, age)) = &mut moment.ripple {
            *age += step;
        }
        moment.ripple = moment.ripple.filter(|(_, age)| moving && *age < 2.4);
        let trailing = hover.is_some_and(|at| (at - area.min - moment.pointer).length() > 0.5);
        let quick = opening
            || moved && hover.is_some()
            || trailing
            || moment.presence != there
            || moment.ripple.is_some();
        // Smooth while something answers the reader; half that while the
        // scene drifts by itself, which is too slow to tell.
        if quick {
            ui.ctx().request_repaint();
        } else if focused && moving {
            ui.ctx().request_repaint_after(Duration::from_millis(33));
        }
        if moving {
            *moment
        } else {
            Moment {
                time: Moment::STILL.time,
                ..*moment
            }
        }
    } else {
        moment.intro = SETTLED;
        moment.opening = SETTLED;
        Moment::STILL
    };
    ui.ctx().data_mut(|data| data.insert_temp(id, clock));
    shown
}

/// The opening alone, for a page whose background is still.
///
/// The clock behind it stands at the still moment, so what moves with the
/// scene stays put as well.
pub(crate) fn arrive(ui: &Ui, id: Id, key: u64, motion: bool) -> Moment {
    let mut clock = Clock::at(ui, id, Vec2::ZERO);
    clock.turn(key);
    let step = clock.step(ui.input(|input| input.time));
    clock.moment.intro = if motion {
        (clock.moment.intro + step * clock.pace).min(SETTLED)
    } else {
        SETTLED
    };
    let intro = clock.moment.intro;
    if intro < OPENING {
        ui.ctx().request_repaint();
    }
    ui.ctx().data_mut(|data| data.insert_temp(id, clock));
    Moment {
        intro,
        ..Moment::STILL
    }
}

/// A part of a scene's look on its way to `to`, wherever the scene is drawn:
/// setup and the new tab page are one place seen from two, and going from the
/// first to the second is a move of the camera.
///
/// It gathers speed and loses it again, as a camera does. `pace` is how
/// quickly; at 5 it is all but there in a second.
pub(crate) fn glide(ui: &Ui, part: &str, to: f32, pace: f32, motion: bool) -> f32 {
    let id = Id::unique("heion_scene_part").with(part);
    let step = ui.input(|input| input.stable_dt).min(0.05);
    let (mut at, mut speed) = ui
        .ctx()
        .data(|data| data.get_temp::<(f32, f32)>(id))
        .unwrap_or((to, 0.0));
    if motion && (at != to || speed != 0.0) {
        // A spring damped exactly enough not to swing past.
        let away = at - to;
        let pull = speed + pace * away;
        let decay = (-pace * step).exp();
        at = to + (away + pull * step) * decay;
        speed = (speed - pace * pull * step) * decay;
        let near = to.abs().max(1.0) * 0.0002;
        if (at - to).abs() < near && speed.abs() < near {
            (at, speed) = (to, 0.0);
        } else {
            ui.ctx().request_repaint();
        }
    } else {
        (at, speed) = (to, 0.0);
    }
    ui.ctx().data_mut(|data| data.insert_temp(id, (at, speed)));
    at
}

/// Send a ring of light out from `at`, a place on the page.
pub(crate) fn ripple(ui: &Ui, id: Id, at: Vec2) {
    ui.ctx().data_mut(|data| {
        if let Some(mut clock) = data.get_temp::<Clock>(id) {
            clock.moment.ripple = Some((at, 0.0));
            data.insert_temp(id, clock);
        }
    });
    ui.ctx().request_repaint();
}

fn renderer(ctx: &egui::Context) -> Arc<Mutex<Renderer>> {
    let id = Id::unique("heion_scene_renderer");
    ctx.data_mut(|data| {
        data.get_temp_mut_or_default::<Arc<Mutex<Renderer>>>(id)
            .clone()
    })
}

/// Paint `look` over `rect`.
pub(crate) fn paint(
    painter: &Painter,
    rect: Rect,
    corners: CornerRadius,
    look: Look,
    moment: Moment,
) {
    if !rect.is_positive() {
        return;
    }
    let renderer = renderer(painter.ctx());
    // Under the callback, so a page is never see-through while the driver
    // makes up its mind.
    let ground = match look.scene {
        Scene::Fjord => fjord::ground(look.light),
        _ if look.light => Color32::from_rgb(240, 245, 250),
        _ => Color32::from_rgb(5, 8, 15),
    };
    painter.rect_filled(rect, corners, ground.gamma_multiply(look.there));
    let plates = if look.scene == Scene::Fjord {
        let Some(plates) = fjord::Plates::wanted(painter.ctx(), &look) else {
            return;
        };
        Some(plates)
    } else {
        None
    };
    let broken = renderer
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .is_broken(look.scene);
    if broken {
        match plates {
            Some(plates) => plates.still(painter, rect, corners, &look),
            None => picture(painter, rect, corners, look),
        }
        return;
    }
    let context = painter.ctx().clone();
    painter.add(egui::PaintCallback {
        rect,
        callback: Arc::new(egui_glow::CallbackFn::new(move |info, painter| {
            let view = info.viewport_in_pixels();
            let at = Place {
                view: [
                    view.left_px,
                    view.from_bottom_px,
                    view.width_px,
                    view.height_px,
                ],
                scale: info.pixels_per_point,
                corners,
            };
            let mut renderer = renderer.lock().unwrap_or_else(PoisonError::into_inner);
            // SAFETY: egui runs its callbacks with the window's context
            // current, on the thread that owns it.
            let done = unsafe { renderer.draw(painter, at, look, moment, plates.as_ref()) };
            if !done {
                // A failed first draw needs one more frame for the still,
                // even when motion is disabled and the clock is idle.
                context.request_repaint();
            }
        })),
    });
}

/// `look` as a small still picture: the swatch in the background picker, a
/// page shown in small, and the scene itself where the GPU cannot draw it.
pub(crate) fn picture(painter: &Painter, rect: Rect, corners: CornerRadius, look: Look) {
    if look.scene == Scene::Fjord {
        fjord::swatch(painter, rect, corners, &look);
        return;
    }
    // One is kept for each shape there is on a page, so that two of them do
    // not make each other's anew on every frame.
    let large = rect.width() > 360.0;
    let tall = rect.height() / rect.width();
    let shape = (large, (tall * 8.0).round() as i32);
    let size = if large {
        [640, ((640.0 * tall) as usize).clamp(120, 480)]
    } else {
        [256, 160]
    };
    let id = Id::unique(("heion_scene_picture", look.scene, look.light, shape));
    let key = (look.tint, (look.rim / rect.height() * 100.0) as i32);
    let kept = painter
        .ctx()
        .data(|data| data.get_temp::<(([Color32; 3], i32), egui::TextureHandle)>(id));
    let texture = match kept {
        Some((made, texture)) if made == key => texture,
        _ => {
            let image = still(look, rect.size(), size);
            let texture =
                painter
                    .ctx()
                    .load_texture("Heion scene", image, egui::TextureOptions::LINEAR);
            painter
                .ctx()
                .data_mut(|data| data.insert_temp(id, (key, texture.clone())));
            texture
        },
    };
    painter.add(
        RectShape::filled(rect, corners, Color32::WHITE.gamma_multiply(look.there))
            .with_texture(texture.id(), Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0))),
    );
}

/// The scene worked out here, simply and small.
fn still(look: Look, size: Vec2, [width, height]: [usize; 2]) -> egui::ColorImage {
    let tint = look
        .tint
        .map(|colour| [colour.r(), colour.g(), colour.b()].map(f32::from));
    let mut light = vec![[0.0_f32; 3]; width * height];
    match look.scene {
        // It has pictures of its own.
        Scene::Fjord => {},
        Scene::Horizon => still_horizon(&mut light, look, size, [width, height], tint),
        Scene::Wave => still_wave(&mut light, [width, height], tint),
    }
    let centre = vec2(size.x * 0.5, look.rim + Look::radius(size, look.light));
    let pixels = light
        .into_iter()
        .enumerate()
        .map(|(pixel, light)| {
            let ground = if !look.light {
                [5.0, 8.0, 15.0]
            } else {
                let at = vec2(
                    (pixel % width) as f32 / width as f32 * size.x,
                    (pixel / width) as f32 / height as f32 * size.y,
                );
                if look.scene == Scene::Horizon {
                    daylight(at - centre, size, look.rim)
                } else {
                    [244.0, 247.0, 251.0]
                }
            };
            // Light adds up in the dark, and on a pale page it is a wash.
            let most = light[0].max(light[1]).max(light[2]).max(1.0);
            let least = light[0].min(light[1]).min(light[2]);
            let mut amount = (most / 240.0).min(0.70);
            if look.light && look.scene == Scene::Horizon {
                // Fade the curtains before the top of the sky like the shader.
                let y = (pixel / width) as f32 / height as f32;
                let x = (pixel % width) as f32 / width as f32;
                let dawn = (-28.0 * (x - 0.735).powi(2)).exp();
                amount *= (y * 4.0).min(1.0) * 0.53 * (1.0 - dawn * 0.92);
            }
            let [r, g, b] = std::array::from_fn(|index| {
                if look.light {
                    let wash = light[index] / most * (205.0 + 50.0 * least / most);
                    ground[index] + (wash - ground[index]) * amount
                } else {
                    ground[index] + light[index]
                }
                .clamp(0.0, 255.0) as u8
            });
            Color32::from_rgb(r, g, b)
        })
        .collect();
    egui::ColorImage::new([width, height], pixels)
}

fn shine(light: &mut [f32; 3], tint: [f32; 3], amount: f32) {
    for (sum, part) in light.iter_mut().zip(tint) {
        *sum += part * amount;
    }
}

/// A line that wanders between 0 and 1, the same way each time.
fn wander(at: f32) -> f32 {
    let point = |index: f32| ((index * 12.9898).sin() * 43_758.547).rem_euclid(1.0);
    let part = at - at.floor();
    let eased = part * part * (3.0 - 2.0 * part);
    egui::lerp(point(at.floor())..=point(at.floor() + 1.0), eased)
}

/// Sample a small two-dimensional value field. Crossing two independent
/// one-dimensional waves makes stripes on the curved planet.
fn cloud_noise(x: f32, y: f32) -> f32 {
    let line = y.floor() * 137.0;
    let t = y - y.floor();
    egui::lerp(
        wander(line + x)..=wander(line + 137.0 + x),
        t * t * (3.0 - 2.0 * t),
    )
}

/// Keep the same off-centre sunrise, cloud banks and blue ocean in a
/// picker thumbnail and on systems without a hardware renderer.
fn daylight(relative: Vec2, size: Vec2, rim: f32) -> [f32; 3] {
    let radius = Look::radius(size, true);
    let above = relative.length() - radius;
    let unit = size.x.min(size.y * 1.45).max(1.0);
    let altitude = above / unit;
    let east = (relative.x - size.x * 0.235) / unit;
    let dawn = (-9.0 * east * east).exp();
    let mix =
        |a: [f32; 3], b: [f32; 3], t: f32| std::array::from_fn(|i| egui::lerp(a[i]..=b[i], t));
    if above > 0.0 {
        let height = (above / rim.max(1.0)).clamp(0.0, 1.0);
        let sky = mix([242.0, 239.0, 247.0], [186.0, 209.0, 237.0], height);
        let band = mix([147.0, 185.0, 231.0], [255.0, 176.0, 115.0], dawn);
        let haze = mix(sky, band, (-altitude * 19.0).exp());
        let distance = east.hypot(altitude - 0.002);
        let glow = (-distance * 8.0).exp();
        let lit = mix(haze, [255.0, 213.0, 168.0], glow);
        return mix(lit, [255.0; 3], ((0.027 - distance) * 70.0).clamp(0.0, 1.0));
    }
    let along = relative.x.atan2(-relative.y) * radius / unit;
    let depth = (-above * (2.0 * radius + above)).max(0.0).sqrt() / unit;
    let front = cloud_noise(along * 7.0 + 1.8, depth * 6.0);
    let bank = cloud_noise(along * 17.0, depth * 22.0 + 3.0 * front);
    let flecks = cloud_noise(along * 92.0, depth * 117.0);
    let cloud = (front * 0.79 + bank * 0.62 + flecks * 0.54 - 0.74).clamp(0.0, 1.0);
    let glint = (-east * east / (0.002 - 0.15 * altitude) + altitude * 6.0).exp();
    let sea = mix([22.0, 56.0, 101.0], [251.0, 187.0, 131.0], glint);
    let top = mix([201.0, 224.0, 251.0], [255.0, 222.0, 186.0], dawn);
    let mist = mix([125.0, 176.0, 235.0], [255.0, 196.0, 139.0], dawn);
    mix(mix(sea, top, cloud), mist, (altitude * 23.0).exp())
}

fn still_horizon(
    light: &mut [[f32; 3]],
    look: Look,
    size: Vec2,
    [width, height]: [usize; 2],
    [low, mid, high]: [[f32; 3]; 3],
) {
    let rim = look.rim;
    let radius = Look::radius(size, look.light);
    // The rim is a point or two wide, which a picture this small would lose.
    let grain = size.y / height as f32;
    for (index, light) in light.iter_mut().enumerate() {
        let at = vec2(
            ((index % width) as f32 + 0.5) / width as f32 * size.x,
            ((index / width) as f32 + 0.5) / height as f32 * size.y,
        );
        let away = vec2(at.x - size.x * 0.5, at.y - rim - radius);
        let above = away.length() - radius;
        let across = away.x / (size.x * 0.5);
        let heat = 0.35 + 0.65 * (-across * across * 3.0).exp();
        let edge = above / grain;
        shine(
            light,
            [240.0, 255.0, 255.0],
            (-edge * edge * 0.7).exp() * heat,
        );
        let reach = if above > 0.0 { 0.10 } else { 0.03 } * size.y;
        shine(light, low, (-above.abs() / reach).exp() * 0.42 * heat);
        if above <= 0.0 {
            continue;
        }
        // Three curtains, one behind another, each gathered into folds and
        // each fold into rays.
        let turn = away.x.atan2(-away.y) * radius / size.x;
        for curtain in 0..3 {
            let far = curtain as f32;
            let foot = 0.02 + 0.07 * far * wander(turn * 5.0 + far * 3.7);
            let h = above / rim.max(1.0) * if look.light { 1.65 } else { 1.0 } - foot;
            if h <= 0.0 {
                continue;
            }
            let fold = wander(turn * 6.5 + far * 11.3 + 2.0);
            let rays = 0.45 + 0.55 * wander(turn * 62.0 + far * 29.0);
            let middle = 1.0 - 0.45 * (-across * across * 7.0).exp();
            let fade = (h * 14.0).min(1.0) * (-h * 3.0).exp() * fold * fold * rays * middle;
            shine(light, low, fade * (1.0 - h * 2.2).max(0.0) * 1.1);
            shine(
                light,
                mid,
                fade * (1.0 - (h - 0.32).abs() * 3.0).max(0.0) * 0.8,
            );
            shine(light, high, fade * (h * 1.9).min(1.0));
        }
    }
}

fn still_wave(
    light: &mut [[f32; 3]],
    [width, height]: [usize; 2],
    [low, mid, high]: [[f32; 3]; 3],
) {
    const ROWS: usize = 34;
    const POINTS: usize = 78;
    for row in 0..ROWS {
        // From the far edge of the sheet to the near one.
        let near = row as f32 / (ROWS - 1) as f32;
        for point in 0..POINTS {
            let x = point as f32 / (POINTS - 1) as f32 * 1.1 - 0.05;
            let hill = x.max(0.0).powf(1.5) * (0.26 + 0.20 * (x * 6.4 + near * 3.4).sin());
            let ripple = 0.022 * (x * 15.0 + near * 9.0).sin();
            let y = 0.52 + 0.52 * near.powf(1.6) - (hill + ripple) * (1.0 - 0.45 * near);
            let lift = ((hill + ripple) * 2.6).clamp(0.0, 1.0);
            let centre = vec2(x * width as f32, y * height as f32);
            let spread = 0.55 + 1.15 * near;
            let reach = (spread * 2.2).ceil() as i32;
            for down in -reach..=reach {
                for aside in -reach..=reach {
                    let column = centre.x as i32 + aside;
                    let line = centre.y as i32 + down;
                    if !(0..width as i32).contains(&column) || !(0..height as i32).contains(&line) {
                        continue;
                    }
                    let away = vec2(column as f32 + 0.5, line as f32 + 0.5) - centre;
                    let amount =
                        (-away.length_sq() / (spread * spread)).exp() * (0.95 - 0.35 * near);
                    let light = &mut light[line as usize * width + column as usize];
                    shine(light, low, amount * (1.0 - lift));
                    shine(
                        light,
                        mid,
                        amount * (1.0 - (lift - 0.5).abs() * 2.0).max(0.0) * 0.6,
                    );
                    shine(light, high, amount * lift);
                }
            }
        }
    }
}

/// What a scene is drawn with, made the first time it is.
#[derive(Default)]
enum State<T> {
    /// Not tried yet: it needs a current context, which only a draw has.
    #[default]
    Untried,
    Ready(Box<T>),
    /// Not retried: a driver that cannot today cannot on the next frame.
    Broken,
}

impl<T> State<T> {
    fn is_broken(&self) -> bool {
        matches!(self, Self::Broken)
    }

    fn get(&mut self, make: impl FnOnce() -> Option<T>) -> Option<&mut T> {
        if matches!(self, Self::Untried) {
            *self = make().map_or(Self::Broken, |made| Self::Ready(Box::new(made)));
        }
        match self {
            Self::Ready(made) => Some(made),
            Self::Untried | Self::Broken => None,
        }
    }
}

/// The fjord is kept apart from the other two, so that a page only ever
/// builds the shaders it shows.
#[derive(Default)]
struct Renderer {
    state: State<Programs>,
    fjord: State<fjord::Land>,
}

/// Where a scene is drawn: the pixels it takes up, how many of them there are
/// to a point, and how its corners are rounded.
#[derive(Clone, Copy)]
struct Place {
    view: [i32; 4],
    scale: f32,
    corners: CornerRadius,
}

impl Place {
    /// The page's size, in points.
    fn page(&self) -> Vec2 {
        vec2(self.view[2] as f32, self.view[3] as f32) / self.scale
    }

    fn edges(&self) -> [f32; 4] {
        self.view.map(|edge| edge as f32)
    }

    fn corner(&self) -> [f32; 4] {
        let CornerRadius { nw, ne, sw, se } = self.corners;
        [nw, ne, se, sw].map(f32::from)
    }
}

/// Whether the driver draws on the CPU, where a scene would take a good part
/// of a second a frame, and typing over it with it.
///
/// # Safety
///
/// A GL context must be current.
unsafe fn drawn_by_the_cpu(gl: &glow::Context) -> bool {
    // SAFETY: a current context, which the caller promises.
    let device = unsafe { gl.get_parameter_string(glow::RENDERER) }.to_lowercase();
    let software = ["llvmpipe", "softpipe", "swiftshader", "basic render"]
        .iter()
        .any(|name| device.contains(name));
    if software {
        log::info!("scene: still pictures on {device}");
    }
    software
}

struct Programs {
    sky: Program,
    haze: Program,
    wave: Program,
    /// Bound for every draw. A core profile wants one even where the shader
    /// makes its corners from `gl_VertexID` and there is no buffer.
    array: glow::VertexArray,
    framebuffer: glow::Framebuffer,
    texture: glow::Texture,
    size: (i32, i32),
}

/// A program and where its uniforms are, looked up once.
struct Program {
    program: glow::Program,
    places: Vec<(&'static str, Option<glow::UniformLocation>)>,
}

const CORNERS: &str = include_str!("full.vert");
const SKY: &str = include_str!("sky.frag");
const HAZE: &str = concat!(include_str!("aurora.glsl"), include_str!("haze.frag"));
const POINTS: &str = include_str!("wave.vert");
const POINT: &str = include_str!("wave.frag");

/// Points across the wave's sheet and back.
const GRID: (i32, i32) = (200, 116);

impl Program {
    /// # Safety
    ///
    /// A GL context must be current.
    unsafe fn new(
        gl: &glow::Context,
        name: &str,
        vertex: &str,
        fragment: &str,
        uniforms: &[&'static str],
    ) -> Option<Self> {
        let header = if gl.version().is_embedded {
            "#version 300 es\nprecision highp float;\nprecision highp int;\nprecision highp sampler2D;\n"
        } else {
            "#version 150\n"
        };
        // SAFETY: a current context, which the caller promises. Everything
        // made here is kept or deleted before returning.
        unsafe {
            let program = gl.create_program().ok()?;
            let mut shaders = Vec::with_capacity(2);
            let mut built = true;
            for (kind, body) in [
                (glow::VERTEX_SHADER, vertex),
                (glow::FRAGMENT_SHADER, fragment),
            ] {
                let Ok(shader) = gl.create_shader(kind) else {
                    built = false;
                    break;
                };
                gl.shader_source(shader, &format!("{header}{body}"));
                gl.compile_shader(shader);
                gl.attach_shader(program, shader);
                shaders.push(shader);
                if !gl.get_shader_compile_status(shader) {
                    log::warn!("scene {name}: {}", gl.get_shader_info_log(shader));
                    built = false;
                    break;
                }
            }
            if built {
                gl.link_program(program);
                built = gl.get_program_link_status(program);
                if !built {
                    log::warn!("scene {name}: {}", gl.get_program_info_log(program));
                }
            }
            for shader in shaders {
                gl.detach_shader(program, shader);
                gl.delete_shader(shader);
            }
            if !built {
                gl.delete_program(program);
                return None;
            }
            let places = uniforms
                .iter()
                .map(|name| (*name, gl.get_uniform_location(program, name)))
                .collect();
            Some(Self { program, places })
        }
    }

    fn at(&self, name: &str) -> Option<&glow::UniformLocation> {
        self.places
            .iter()
            .find(|(each, _)| *each == name)
            .and_then(|(_, place)| place.as_ref())
    }

    /// # Safety
    ///
    /// The program's context must be current, and the program in use.
    unsafe fn set(&self, gl: &glow::Context, name: &str, value: &[f32]) {
        let place = self.at(name);
        // SAFETY: as the caller promises.
        unsafe {
            match *value {
                [x] => gl.uniform_1_f32(place, x),
                [x, y] => gl.uniform_2_f32(place, x, y),
                [x, y, z] => gl.uniform_3_f32(place, x, y, z),
                [x, y, z, w] => gl.uniform_4_f32(place, x, y, z, w),
                _ => {},
            }
        }
    }

    /// # Safety
    ///
    /// As [`Program::set`].
    unsafe fn tint(&self, gl: &glow::Context, tint: [Color32; 3]) {
        for (name, colour) in ["low", "mid", "high"].into_iter().zip(tint) {
            let value =
                [colour.r(), colour.g(), colour.b()].map(|channel| f32::from(channel) / 255.0);
            // SAFETY: as the caller promises.
            unsafe { self.set(gl, name, &value) };
        }
    }
}

impl Programs {
    /// # Safety
    ///
    /// A GL context must be current.
    unsafe fn new(gl: &glow::Context) -> Option<Self> {
        // SAFETY: a current context, which the caller promises.
        unsafe {
            if drawn_by_the_cpu(gl) {
                return None;
            }
            let sky = Program::new(
                gl,
                "sky",
                CORNERS,
                SKY,
                &[
                    "view", "scale", "corner", "time", "intro", "kind", "light", "low", "mid",
                    "high", "planet", "pointer", "ripple", "sun", "stars", "haze", "there",
                ],
            )?;
            let haze = Program::new(
                gl,
                "haze",
                CORNERS,
                HAZE,
                &[
                    "size", "time", "intro", "low", "mid", "high", "planet", "pointer", "light",
                ],
            )?;
            let wave = Program::new(
                gl,
                "wave",
                POINTS,
                POINT,
                &[
                    "view", "scale", "corner", "light", "low", "mid", "high", "camera", "grow",
                    "time", "intro", "touch", "shock", "grid", "there", "spacing",
                ],
            )?;
            let array = gl.create_vertex_array().ok()?;
            let framebuffer = gl.create_framebuffer().ok()?;
            let texture = gl.create_texture().ok()?;
            gl.bind_texture(glow::TEXTURE_2D, Some(texture));
            for (name, value) in [
                (glow::TEXTURE_MIN_FILTER, glow::LINEAR),
                (glow::TEXTURE_MAG_FILTER, glow::LINEAR),
                (glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE),
                (glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE),
            ] {
                gl.tex_parameter_i32(glow::TEXTURE_2D, name, value as i32);
            }
            Some(Self {
                sky,
                haze,
                wave,
                array,
                framebuffer,
                texture,
                size: (0, 0),
            })
        }
    }

    /// Draw the aurora and the clouds into the small texture.
    ///
    /// # Safety
    ///
    /// The context these were made on must be current.
    unsafe fn air(&mut self, gl: &glow::Context, page: Vec2, look: &Look, moment: &Moment) {
        let shrink = (1500.0 / page.x).min(1000.0 / page.y).min(0.85);
        let size = (
            ((page.x * shrink) as i32).max(1),
            ((page.y * shrink) as i32).max(1),
        );
        // SAFETY: the caller promises the context. The bindings changed here
        // are put back below.
        unsafe {
            let draw = gl.get_parameter_framebuffer(glow::DRAW_FRAMEBUFFER_BINDING);
            gl.bind_framebuffer(glow::DRAW_FRAMEBUFFER, Some(self.framebuffer));
            if self.size != size {
                gl.bind_texture(glow::TEXTURE_2D, Some(self.texture));
                gl.tex_image_2d(
                    glow::TEXTURE_2D,
                    0,
                    glow::RGBA8 as i32,
                    size.0,
                    size.1,
                    0,
                    glow::RGBA,
                    glow::UNSIGNED_BYTE,
                    glow::PixelUnpackData::Slice(None),
                );
                gl.framebuffer_texture_2d(
                    glow::DRAW_FRAMEBUFFER,
                    glow::COLOR_ATTACHMENT0,
                    glow::TEXTURE_2D,
                    Some(self.texture),
                    0,
                );
                self.size = size;
            }
            gl.disable(glow::SCISSOR_TEST);
            gl.disable(glow::BLEND);
            gl.viewport(0, 0, size.0, size.1);
            gl.use_program(Some(self.haze.program));
            let haze = &self.haze;
            haze.set(gl, "size", &[page.x, page.y]);
            haze.set(gl, "time", &[moment.time]);
            haze.set(gl, "light", &[f32::from(u8::from(look.light))]);
            haze.set(gl, "intro", &[moment.opening]);
            haze.tint(gl, look.tint);
            haze.set(
                gl,
                "planet",
                &[
                    page.x * 0.5,
                    look.rim,
                    Look::radius(page, look.light) * look.zoom,
                ],
            );
            haze.set(
                gl,
                "pointer",
                &[moment.pointer.x, moment.pointer.y, moment.presence],
            );
            gl.draw_arrays(glow::TRIANGLES, 0, 3);
            gl.bind_framebuffer(glow::DRAW_FRAMEBUFFER, draw);
            gl.enable(glow::BLEND);
            gl.enable(glow::SCISSOR_TEST);
        }
    }

    /// # Safety
    ///
    /// The context these were made on must be current, with the framebuffer to
    /// draw into bound and its scissor set.
    unsafe fn draw(&mut self, gl: &glow::Context, at: Place, look: Look, moment: Moment) {
        let Place { view, scale, .. } = at;
        let (page, edges, corner) = (at.page(), at.edges(), at.corner());
        // SAFETY: the caller promises the context.
        unsafe {
            gl.bind_vertex_array(Some(self.array));
            gl.active_texture(glow::TEXTURE0);
            if look.scene == Scene::Horizon {
                self.air(gl, page, &look, &moment);
            }
            gl.viewport(view[0], view[1], view[2], view[3]);
            gl.blend_equation(glow::FUNC_ADD);
            gl.blend_func(glow::ONE, glow::ONE_MINUS_SRC_ALPHA);
            gl.bind_texture(glow::TEXTURE_2D, Some(self.texture));
            let sky = &self.sky;
            gl.use_program(Some(sky.program));
            sky.set(gl, "view", &edges);
            sky.set(gl, "scale", &[scale]);
            sky.set(gl, "corner", &corner);
            sky.set(gl, "time", &[moment.time]);
            sky.set(gl, "intro", &[moment.opening]);
            sky.set(gl, "there", &[look.there]);
            sky.set(gl, "light", &[f32::from(u8::from(look.light))]);
            sky.tint(gl, look.tint);
            sky.set(
                gl,
                "planet",
                &[
                    page.x * 0.5,
                    look.rim,
                    Look::radius(page, look.light) * look.zoom,
                ],
            );
            sky.set(
                gl,
                "pointer",
                &[moment.pointer.x, moment.pointer.y, moment.presence],
            );
            let (from, age) = moment.ripple.unwrap_or((Vec2::ZERO, -1.0));
            sky.set(gl, "ripple", &[from.x, from.y, age]);
            sky.set(gl, "sun", &[look.sun]);
            sky.set(gl, "stars", &[look.stars]);
            gl.uniform_1_i32(sky.at("haze"), 0);
            gl.uniform_1_i32(sky.at("kind"), i32::from(look.scene == Scene::Wave));
            gl.draw_arrays(glow::TRIANGLES, 0, 3);

            if look.scene == Scene::Wave {
                let camera = Camera::new(page, moment.lean(page));
                let wave = &self.wave;
                gl.use_program(Some(wave.program));
                wave.set(gl, "view", &edges);
                wave.set(gl, "scale", &[scale]);
                wave.set(gl, "corner", &corner);
                wave.set(gl, "light", &[f32::from(u8::from(look.light))]);
                wave.tint(gl, look.tint);
                wave.set(gl, "grow", &[(page.y / 900.0).clamp(0.6, 1.6)]);
                wave.set(gl, "time", &[moment.time]);
                wave.set(gl, "intro", &[moment.opening]);
                wave.set(gl, "there", &[look.there]);
                let touch = camera.ground(page, moment.pointer);
                wave.set(gl, "touch", &[touch.x, touch.y, moment.presence]);
                let shock = camera.ground(page, from);
                wave.set(gl, "shock", &[shock.x, shock.y, age]);
                gl.uniform_2_i32(wave.at("grid"), GRID.0, GRID.1);
                gl.uniform_matrix_4_f32_slice(wave.at("camera"), false, &camera.matrix());
                // Always on in GL ES, which has no such switch.
                let sized = !gl.version().is_embedded;
                if sized {
                    gl.enable(glow::PROGRAM_POINT_SIZE);
                }
                // Draw every fifth strand in a single pass once its dots
                // have settled. The rest of the sheet remains open.
                if look.light && moment.opening > 1.45 {
                    const SPACING: i32 = 5;
                    gl.uniform_1_i32(wave.at("spacing"), SPACING);
                    gl.draw_arrays_instanced(
                        glow::LINE_STRIP,
                        0,
                        GRID.0,
                        1 + (GRID.1 - 1) / SPACING,
                    );
                }
                gl.uniform_1_i32(wave.at("spacing"), 0);
                gl.draw_arrays(glow::POINTS, 0, GRID.0 * GRID.1);
                if sized {
                    gl.disable(glow::PROGRAM_POINT_SIZE);
                }
            }
        }
    }
}

impl Renderer {
    fn is_broken(&self, scene: Scene) -> bool {
        match scene {
            Scene::Fjord => self.fjord.is_broken(),
            Scene::Horizon | Scene::Wave => self.state.is_broken(),
        }
    }

    /// Returns whether that is all there is to draw until the scene moves.
    /// `plates` are the fjord's.
    ///
    /// # Safety
    ///
    /// As [`Programs::draw`].
    unsafe fn draw(
        &mut self,
        painter: &egui_glow::Painter,
        at: Place,
        look: Look,
        moment: Moment,
        plates: Option<&fjord::Plates>,
    ) -> bool {
        if at.view[2] <= 0 || at.view[3] <= 0 {
            return true;
        }
        let gl = painter.gl();
        // SAFETY: a current context, as the caller promises.
        unsafe {
            if let Some(plates) = plates {
                return self
                    .fjord
                    .get(|| fjord::Land::new(gl, &moment))
                    .is_some_and(|land| land.draw(painter, at, &look, &moment, plates));
            }
            let Some(programs) = self.state.get(|| Programs::new(gl)) else {
                return false;
            };
            programs.draw(gl, at, look, moment);
        }
        true
    }
}

type Point = [f32; 3];

/// Where the wave is seen from.
struct Camera {
    eye: Point,
    right: Point,
    up: Point,
    forward: Point,
    /// How wide and tall the view is, one unit ahead.
    spread: Vec2,
}

fn dot(a: Point, b: Point) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: Point, b: Point) -> Point {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn unit(a: Point) -> Point {
    let length = dot(a, a).sqrt().max(f32::EPSILON);
    a.map(|part| part / length)
}

impl Camera {
    /// The view over a page of this size, leaning with the pointer.
    fn new(page: Vec2, lean: Vec2) -> Self {
        let eye = [-2.5 + lean.x * 1.3, 4.2 - lean.y * 0.8, 16.5];
        let to = [2.5, 0.8, -4.0];
        let forward = unit([to[0] - eye[0], to[1] - eye[1], to[2] - eye[2]]);
        let right = unit(cross(forward, [0.0, 1.0, 0.0]));
        let tall = 24.0_f32.to_radians().tan();
        Self {
            eye,
            right,
            up: cross(right, forward),
            forward,
            spread: vec2(tall * page.x / page.y.max(1.0), tall),
        }
    }

    /// The view and the perspective, by columns, as GL takes them.
    fn matrix(&self) -> [f32; 16] {
        const NEAR: f32 = 0.1;
        const FAR: f32 = 200.0;
        let row = |axis: Point, by: f32| {
            [
                axis[0] * by,
                axis[1] * by,
                axis[2] * by,
                -dot(axis, self.eye) * by,
            ]
        };
        let ahead = row(self.forward, 1.0);
        let mut depth = ahead.map(|part| part * (FAR + NEAR) / (FAR - NEAR));
        depth[3] -= 2.0 * FAR * NEAR / (FAR - NEAR);
        let rows = [
            row(self.right, 1.0 / self.spread.x),
            row(self.up, 1.0 / self.spread.y),
            depth,
            ahead,
        ];
        std::array::from_fn(|index| rows[index % 4][index / 4])
    }

    /// Which part of the sheet is under a place on the page.
    fn ground(&self, page: Vec2, at: Vec2) -> Vec2 {
        const LEVEL: f32 = -1.4;
        let across = (at.x / page.x * 2.0 - 1.0) * self.spread.x;
        let down = (1.0 - at.y / page.y * 2.0) * self.spread.y;
        let ray: Point = std::array::from_fn(|axis| {
            self.forward[axis] + self.right[axis] * across + self.up[axis] * down
        });
        // Above the skyline there is no ground; take the far edge instead.
        let far = if ray[1] < -0.01 {
            ((LEVEL - self.eye[1]) / ray[1]).min(60.0)
        } else {
            60.0
        };
        vec2(self.eye[0] + ray[0] * far, self.eye[2] + ray[2] * far)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn daylight_scenes_keep_a_pale_sky_and_colour_the_foreground() {
        for scene in [Scene::Horizon, Scene::Wave] {
            let picture = |accent| {
                let look = Look::new(scene, false, accent, 0.12, 160.0);
                still(look, vec2(400.0, 240.0), [200, 120])
            };
            let green = picture(Color32::from_rgb(0, 181, 144));
            let violet = picture(Color32::from_rgb(163, 87, 224));
            for image in [&green, &violet] {
                for pixel in &image.pixels()[..200 * 12] {
                    let [r, g, b, _] = pixel.to_array();
                    let darkest = r.min(g).min(b);
                    assert!(darkest > 175 && r.max(g).max(b) - darkest < 55, "{pixel:?}");
                }
            }
            // The lighter base must still leave the Space colour visible.
            assert!(
                green
                    .pixels()
                    .iter()
                    .zip(violet.pixels())
                    .skip(200 * 60)
                    .any(|(a, b)| a.g().abs_diff(b.g()) > 20)
            );
        }
    }

    #[test]
    fn horizon_sunrise_stays_over_the_reflection_across_aspect_ratios() {
        for size in [vec2(128.0, 72.0), vec2(1200.0, 800.0), vec2(480.0, 800.0)] {
            let radius = Look::radius(size, true);
            let x = size.x * 0.235;
            let unit = size.x.min(size.y * 1.45);
            let pole = vec2(x, -(radius * radius - x * x).sqrt());
            let colour =
                |offset: f32| daylight(pole - vec2(0.0, unit * offset), size, size.y * 0.62);
            let disc = colour(0.004);
            let surface = colour(-0.035);
            assert!(disc.iter().all(|c| *c > 245.0));
            assert!(surface[0] > surface[2] + 30.0);
            let west = daylight(vec2(-pole.x, pole.y + unit * 0.035), size, size.y * 0.62);
            assert!(west[2] > west[0]);
            assert!(Look::drop(size, x, true) < Look::drop(size, x, false));
        }
    }

    #[test]
    fn the_pointer_and_the_camera_agree() {
        let page = vec2(1200.0, 800.0);
        let camera = Camera::new(page, Vec2::ZERO);
        let matrix = camera.matrix();
        for at in [vec2(300.0, 600.0), vec2(900.0, 700.0)] {
            let ground = camera.ground(page, at);
            let point = [ground.x, -1.4, ground.y, 1.0];
            let clip: [f32; 4] = std::array::from_fn(|row| {
                (0..4).map(|col| matrix[col * 4 + row] * point[col]).sum()
            });
            let back = vec2(
                (clip[0] / clip[3] + 1.0) * 0.5 * page.x,
                (1.0 - clip[1] / clip[3]) * 0.5 * page.y,
            );
            assert!((back - at).length() < 0.5, "{at:?} came back as {back:?}");
        }
    }

    #[test]
    fn a_page_opens_once_and_later_pages_open_faster() {
        let ctx = egui::Context::default();
        let id = Id::unique("test_scene");
        let area = Rect::from_min_size(Pos2::ZERO, vec2(800.0, 600.0));
        let mut time = 0.0;
        let mut frame = |key, motion| {
            time += 0.05;
            let mut moment = Moment::STILL;
            let input = egui::RawInput {
                time: Some(time),
                screen_rect: Some(area),
                ..Default::default()
            };
            ctx.run_ui(input, |ui| {
                moment = advance(ui, id, area, key, Scene::Horizon, motion);
            })
            .textures_delta
            .clear();
            moment.intro
        };
        frame(1, true);
        let first = frame(1, true);
        assert!(first < 0.2, "{first}");
        frame(2, true);
        let second = frame(2, true) - 0.05;
        assert!(second > first, "{second} is no faster than {first}");
        assert!(frame(1, true) >= SETTLED);
        assert!(frame(3, false) >= SETTLED);
    }

    #[test]
    fn the_first_frame_after_shader_failure_draws_the_still() {
        let ctx = egui::Context::default();
        let area = Rect::from_min_size(Pos2::ZERO, vec2(256.0, 160.0));
        let look = Look::new(Scene::Horizon, false, Color32::GREEN, 0.12, 96.0);
        assert!(renderer(&ctx).lock().unwrap().state.get(|| None).is_none());
        let mut output = ctx.run_ui(Default::default(), |ui| {
            paint(ui.painter(), area, CornerRadius::ZERO, look, Moment::STILL);
        });
        output.textures_delta.clear();
        assert!(output.shapes.iter().any(|clip| {
            matches!(&clip.shape, egui::Shape::Rect(rect) if rect.rect == area && rect.brush.is_some())
        }));
    }

    #[test]
    fn a_still_fallback_rests_between_interactions() {
        let ctx = egui::Context::default();
        let id = Id::unique("fallback_clock");
        let area = Rect::from_min_size(Pos2::ZERO, vec2(256.0, 160.0));
        let mut time = 0.0;
        let mut frame = |scene, motion, events| {
            time += 0.05;
            let input = egui::RawInput {
                time: Some(time),
                screen_rect: Some(area),
                events,
                ..Default::default()
            };
            let mut shown = Moment::STILL;
            let mut output = ctx.run_ui(input, |ui| {
                shown = advance(ui, id, area, 1, scene, motion);
            });
            output.textures_delta.clear();
            (
                shown,
                output.viewport_output[&egui::ViewportId::ROOT].repaint_delay,
            )
        };
        // Horizon and Wave share programs, while Fjord can still animate.
        let renderer = renderer(&ctx);
        assert!(renderer.lock().unwrap().state.get(|| None).is_none());
        let (opening, delay) = frame(Scene::Horizon, true, vec![]);
        assert!(opening.intro < OPENING);
        assert_eq!(delay, Duration::ZERO);
        for _ in 0..75 {
            frame(Scene::Horizon, true, vec![]);
        }
        for scene in [Scene::Horizon, Scene::Wave] {
            let (still, delay) = frame(scene, true, vec![]);
            assert_eq!(still.time, Moment::STILL.time);
            assert_eq!(delay, Duration::MAX);
        }
        assert_eq!(
            frame(Scene::Fjord, true, vec![]).1,
            Duration::from_millis(33)
        );
        assert_eq!(frame(Scene::Fjord, false, vec![]).1, Duration::MAX);
        renderer.lock().unwrap().fjord = State::Broken;
        let pointer = egui::Event::PointerMoved(pos2(40.0, 50.0));
        let (hover, delay) = frame(Scene::Fjord, true, vec![pointer]);
        assert!(hover.lean(area.size()).length() > 0.0);
        assert_eq!(delay, Duration::ZERO);
        for _ in 0..25 {
            frame(Scene::Fjord, true, vec![]);
        }
        assert_eq!(frame(Scene::Fjord, true, vec![]).1, Duration::MAX);
    }

    #[test]
    fn the_camera_arrives_without_passing_its_mark() {
        let ctx = egui::Context::default();
        let place = |to, motion| {
            let mut at = 0.0;
            let input = egui::RawInput {
                predicted_dt: 0.016,
                ..Default::default()
            };
            ctx.run_ui(input, |ui| at = glide(ui, "test", to, 5.0, motion))
                .textures_delta
                .clear();
            at
        };
        assert_eq!(place(100.0, true), 100.0, "it starts where it is wanted");
        let mut last = 100.0;
        for _ in 0..400 {
            let at = place(300.0, true);
            assert!(at >= last && at <= 300.0, "{last} then {at}");
            last = at;
        }
        assert_eq!(last, 300.0);
        assert_eq!(
            place(100.0, false),
            100.0,
            "without motion it is simply there"
        );
    }

    #[test]
    fn the_rim_falls_away_from_the_middle() {
        let size = vec2(1200.0, 800.0);
        assert_eq!(Look::drop(size, 0.0, false), 0.0);
        assert!(Look::drop(size, 500.0, false) > Look::drop(size, 200.0, false));
        assert_eq!(
            Look::drop(size, 200.0, false),
            Look::drop(size, -200.0, false)
        );
    }
}
