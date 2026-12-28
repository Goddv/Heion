//! Light on the edges of glass.
//!
//! The pointer carries a light over the whole of Heion. A card, a field, a
//! menu or a button near it catches the light along the edge that faces it,
//! in the colour the reader chose, brightest where the pointer is closest. It
//! shines a little way into the surfaces of the pages Heion draws itself and
//! onto the page beside them, so a surface answers before the pointer has
//! reached it.
//!
//! It is drawn as meshes over whatever the surface is made of, so it is the
//! same light on the system's glass, on frost and on a flat card, and over
//! every background.
//!
//! There is one light and one place that moves it, [`Light::follow`], at the
//! start of a frame. [`crate::glass::paint`] lets it fall on everything it
//! draws, and [`touch`] on an outline drawn some other way.

use std::f32::consts::{PI, TAU};

use egui::epaint::CornerRadiusF32;
use egui::{Color32, Id, LayerId, Mesh, Painter, Pos2, Rect, Shape, Ui, Vec2};

use crate::glass;
use crate::theme::{self, Palette};

/// How far from a surface the pointer starts to light it, in points.
const REACH: f32 = 92.0;

/// Where the light is, kept from one frame to the next.
#[derive(Clone)]
struct Lamp {
    pass: u64,
    at: Pos2,
    colour: Color32,
    /// It is still catching up with the pointer.
    moving: bool,
    /// The layers it shines on and how much, from 0 to 1. It is on the one
    /// the pointer is over, so nothing behind a menu or a dialog answers.
    layers: Vec<(LayerId, f32)>,
}

impl Lamp {
    fn id() -> Id {
        Id::unique("heion_light")
    }
}

/// The light as one surface sees it this frame.
#[derive(Clone, Copy)]
pub struct Light {
    at: Pos2,
    /// How much of it is there, from 0 to 1.
    presence: f32,
    colour: Color32,
    /// The colour right by the pointer, where it is brightest.
    hot: Color32,
    dark: bool,
    moving: bool,
    /// How far from a surface it starts to show, in points.
    reach: f32,
}

impl Light {
    /// Move the light after the pointer, once a frame: the first call does,
    /// and a later one, by a page with a colour of its own, only colours it.
    pub fn follow(ui: &Ui, palette: &Palette, colour: Color32) -> Self {
        let ctx = ui.ctx();
        let pass = ctx.cumulative_pass_nr();
        let mut lamp = ctx
            .data(|data| data.get_temp::<Lamp>(Lamp::id()))
            .unwrap_or(Lamp {
                pass: pass.wrapping_sub(1),
                at: Pos2::ZERO,
                colour,
                moving: false,
                layers: Vec::new(),
            });
        lamp.colour = colour;
        if lamp.pass != pass {
            lamp.pass = pass;
            let (pointer, step) =
                ui.input(|input| (input.pointer.hover_pos(), input.stable_dt.min(0.05)));
            let under = pointer.map(|at| ctx.layer_id_at(at).unwrap_or(ui.layer_id()));
            lamp.step(pointer, under, step, palette.material.animation > 0.0);
        }
        ctx.data_mut(|data| data.insert_temp(Lamp::id(), lamp));
        Self::of(ui.painter(), palette.dark)
    }

    /// The light on what `painter` draws, on a page that is `dark` or not.
    pub fn of(painter: &Painter, dark: bool) -> Self {
        painter.ctx().data(|data| {
            data.get_temp::<Lamp>(Lamp::id()).map_or_else(
                || Self::new(Pos2::ZERO, 0.0, dark, Color32::WHITE),
                |lamp| {
                    let presence = lamp
                        .layers
                        .iter()
                        .find(|(layer, _)| *layer == painter.layer_id())
                        .map_or(0.0, |(_, presence)| *presence);
                    Self {
                        moving: lamp.moving,
                        ..Self::new(lamp.at, presence, dark, lamp.colour)
                    }
                },
            )
        })
    }

    fn new(at: Pos2, presence: f32, dark: bool, colour: Color32) -> Self {
        let colour = if dark { vivid(colour) } else { colour };
        Self {
            at,
            presence,
            colour,
            hot: if dark {
                theme::mix(colour, Color32::WHITE, 0.62)
            } else {
                theme::mix(colour, Color32::WHITE, 0.12)
            },
            dark,
            moving: false,
            reach: REACH,
        }
    }

    /// This light on something that is only `there` of the way in.
    pub fn on(mut self, there: f32) -> Self {
        self.presence *= there;
        self
    }

    /// This light on something small among others like it, which waits for
    /// the pointer to come closer: a whole form at once would be a glare.
    pub fn close(mut self) -> Self {
        self.reach = REACH * 0.5;
        self
    }

    /// How much of the light falls on a surface at `rect`, from 0 to 1.
    fn near(&self, rect: Rect) -> f32 {
        let far = rect.distance_to_pos(self.at) / self.reach;
        let amount = self.presence * (-far * far).exp();
        if amount < 0.012 { 0.0 } else { amount }
    }

    /// The same, and another frame if the light is on its way. Only a surface
    /// that it reaches asks for one, so the pointer costs nothing where there
    /// is nothing to light.
    fn reaches(&self, painter: &Painter, rect: Rect) -> f32 {
        if self.moving && rect.distance_to_pos(self.at) < self.reach * 2.2 {
            painter.ctx().request_repaint();
        }
        self.near(rect)
    }

    /// The light at `edge` out of what falls on the surface: how much there
    /// is of it, and how much of that is the bright middle.
    fn falls(&self, edge: Pos2) -> (f32, f32) {
        let far = (edge - self.at).length();
        let within = |reach: f32| (-(far / reach).powi(2)).exp();
        (within(165.0), within(58.0))
    }

    /// Its glow on the page round a surface. Drawn before the surface is, so
    /// that glass has it behind it. `lit` is how much the surface shines by
    /// itself, for one that has the keyboard or is the one chosen.
    pub fn under(&self, painter: &Painter, rect: Rect, radius: f32, lit: f32) {
        let near = self.reaches(painter, rect);
        if near.max(lit) <= 0.0 {
            return;
        }
        let strength = if self.dark { 0.40 } else { 0.26 };
        band(
            painter,
            &line(rect, radius),
            &[
                (-1.0, 0.8),
                (0.0, 0.8),
                (3.0, 0.52),
                (8.0, 0.27),
                (15.0, 0.11),
                (24.0, 0.03),
                (34.0, 0.0),
            ],
            |edge, _| {
                let (wide, core) = self.falls(edge);
                let amount = near * (0.55 * wide + 0.45 * core);
                self.colour
                    .gamma_multiply(amount.max(0.55 * lit) * strength)
            },
        );
    }

    /// The light in the surface, under what stands on it.
    pub fn fill(&self, painter: &Painter, rect: Rect, radius: f32) {
        if let Some(light) = self.falling(painter, rect, radius) {
            painter.add(light);
        }
    }

    /// That light as a shape, for a surface whose contents were drawn before
    /// its size was known.
    pub fn falling(&self, painter: &Painter, rect: Rect, radius: f32) -> Option<Shape> {
        let near = self.reaches(painter, rect);
        if near <= 0.0 || !rect.shrink(1.0).is_positive() {
            return None;
        }
        let strength = if self.dark { 0.17 } else { 0.12 };
        let ink = |at: Pos2| {
            let far = (at - self.at).length() / 135.0;
            self.colour
                .gamma_multiply((-far * far).exp() * near * strength)
        };
        // Rings from the place nearest the pointer out to the edge.
        const RINGS: u32 = 7;
        let bounds = rect.shrink(0.5);
        let edge = line(bounds, radius);
        let middle = fan_centre(bounds, radius, self.at);
        let count = edge.len() as u32;
        let mut mesh = Mesh::default();
        mesh.colored_vertex(middle, ink(middle));
        for ring in 1..=RINGS {
            for &(to, _) in &edge {
                let at = middle.lerp(to, ring as f32 / RINGS as f32);
                mesh.colored_vertex(at, ink(at));
            }
        }
        for index in 0..count {
            let next = (index + 1) % count;
            mesh.add_triangle(0, 1 + index, 1 + next);
            for ring in 0..RINGS - 1 {
                let (inner, outer) = (1 + ring * count, 1 + (ring + 1) * count);
                mesh.add_triangle(inner + index, outer + index, outer + next);
                mesh.add_triangle(inner + index, outer + next, inner + next);
            }
        }
        Some(Shape::mesh(mesh))
    }

    /// The lit edge itself, over everything on the surface.
    pub fn over(
        &self,
        painter: &Painter,
        rect: Rect,
        radius: impl Into<CornerRadiusF32>,
        lit: f32,
    ) {
        let near = self.reaches(painter, rect);
        if near.max(lit) <= 0.0 {
            return;
        }
        let edge = line(rect.shrink(0.6), radius);
        // Once the pointer is on the surface, all of its edge shows.
        let inside = 1.0 - (rect.distance_to_pos(self.at) / 20.0).clamp(0.0, 1.0);
        let all = 0.26 * inside * self.presence;
        band(
            painter,
            &edge,
            &[(-15.0, 0.0), (-8.0, 0.12), (-3.5, 0.42), (-0.5, 1.0)],
            |edge, _| {
                let (wide, core) = self.falls(edge);
                let amount = near * (0.35 * wide + 0.65 * core);
                self.colour.gamma_multiply(amount.max(0.4 * lit) * 0.30)
            },
        );
        band(
            painter,
            &edge,
            &[(-1.25, 0.0), (-0.45, 1.0), (0.3, 1.0), (0.95, 0.0)],
            |edge, _| {
                let (wide, core) = self.falls(edge);
                let amount = (near * (0.72 * wide + 0.28 * core))
                    .max(all)
                    .max(0.85 * lit);
                theme::mix(self.colour, self.hot, core * near).gamma_multiply(amount)
            },
        );
    }

    /// A light going round a field's edge. `turn` is how many times it has
    /// been round.
    pub fn travelling(&self, painter: &Painter, rect: Rect, radius: f32, turn: f32, strength: f32) {
        if strength <= 0.0 {
            return;
        }
        let half = rect.size() * 0.5;
        band(
            painter,
            &line(rect.shrink(0.6), radius),
            &[(-1.25, 0.0), (-0.45, 1.0), (0.3, 1.0), (0.95, 0.0)],
            |edge, _| {
                let from = (edge - rect.center()) / half;
                let mut behind = (turn * TAU - from.y.atan2(from.x)).rem_euclid(TAU);
                // The head is short and the tail is long.
                if behind > PI {
                    behind = (TAU - behind) * 5.0;
                }
                theme::mix(self.hot, self.colour, (behind * 0.9).min(1.0))
                    .gamma_multiply((-behind * 1.35).exp() * strength)
            },
        );
    }
}

impl Lamp {
    fn step(&mut self, pointer: Option<Pos2>, under: Option<LayerId>, step: f32, trails: bool) {
        if let Some(layer) = under
            && !self.layers.iter().any(|(known, _)| *known == layer)
        {
            self.layers.push((layer, 0.0));
        }
        // It trails the pointer a little, as something with weight does, and
        // comes up where the pointer comes in.
        let to = pointer.unwrap_or(self.at);
        let dark = self.layers.iter().all(|(_, presence)| *presence < 0.02);
        self.at = if !trails || dark || (to - self.at).length() < 0.25 {
            to
        } else {
            self.at + (to - self.at) * (1.0 - (-20.0 * step).exp())
        };
        let mut moving = self.at != to;
        for (layer, presence) in &mut self.layers {
            let wanted = if Some(*layer) == under { 1.0 } else { 0.0 };
            if !trails || (wanted - *presence).abs() < 0.004 {
                *presence = wanted;
            } else {
                *presence += (wanted - *presence) * (1.0 - (-9.0 * step).exp());
                moving = true;
            }
        }
        self.layers
            .retain(|(layer, presence)| *presence > 0.0 || Some(*layer) == under);
        self.moving = moving;
    }
}

/// Let the light fall on the edge of an ordinary part of the app: something
/// that already has an outline of its own.
pub fn touch(painter: &Painter, rect: Rect, radius: impl Into<CornerRadiusF32>, dark: bool) {
    Light::of(painter, dark).over(painter, rect, radius, 0.0);
}

/// A colour with the light turned up, its hue kept: these are lights, and a
/// deep accent would otherwise put them out.
pub fn vivid(colour: Color32) -> Color32 {
    let brightest = colour.r().max(colour.g()).max(colour.b()).max(1);
    let up = |channel: u8| (f32::from(channel) * 236.0 / f32::from(brightest)) as u8;
    if brightest >= 236 {
        colour
    } else {
        Color32::from_rgb(up(colour.r()), up(colour.g()), up(colour.b()))
    }
}

/// The edge a drawn surface has when no light falls on it: bright along the
/// top, where glass catches the sky. Clear glass has a thickness as well,
/// which shows as a second, fainter line inside the first.
pub fn rest(painter: &Painter, rect: Rect, radius: f32, dark: bool, clear: bool) {
    let edge = line(rect.shrink(0.5), radius);
    let ink = |up: f32| {
        let (top, side) = match (dark, clear) {
            (true, true) => (0.34, 0.09),
            (true, false) => (0.17, 0.10),
            (false, true) => (0.95, 0.55),
            (false, false) => (0.80, 0.60),
        };
        Color32::WHITE.gamma_multiply(side + (top - side) * up.max(0.0).powi(2))
    };
    if !dark {
        // White on a pale page wants something to stand against.
        band(
            painter,
            &edge,
            &[(-0.2, 0.0), (0.4, 1.0), (1.4, 0.0)],
            |_, _| Color32::from_black_alpha(8),
        );
    }
    band(
        painter,
        &edge,
        &[(-1.1, 0.0), (-0.4, 1.0), (0.3, 1.0), (0.8, 0.0)],
        |_, out| ink(-out.y),
    );
    if clear {
        band(
            painter,
            &edge,
            &[(-7.0, 0.0), (-3.2, 0.30), (-1.2, 0.0)],
            |_, out| ink(out.y.abs()).gamma_multiply(0.45),
        );
    }
}

const ARC_SEGMENTS: usize = 8;

/// A fan must start inside its outline. Clamping to the bounding box alone
/// puts its centre outside a rounded corner as the pointer passes beside it.
fn fan_centre(rect: Rect, radius: f32, pointer: Pos2) -> Pos2 {
    let radius = radius.clamp(0.0, rect.size().min_elem() * 0.5);
    let core = Rect::from_center_size(rect.center(), rect.size() - Vec2::splat(2.0 * radius));
    let centre = core.clamp(pointer);
    let delta = pointer - centre;
    // The outline joins its samples with chords. Stay inside even halfway
    // between two samples, where the chord is closest to the arc centre.
    let limit = radius * (PI / (4.0 * ARC_SEGMENTS as f32)).cos();
    if delta.length_sq() > limit * limit {
        centre + delta.normalized() * limit
    } else {
        pointer
    }
}

/// The outline of a rounded rectangle and the way out of it at each point,
/// with its straight parts broken up so that a light can fall on part of one.
fn line(rect: Rect, radius: impl Into<CornerRadiusF32>) -> Vec<(Pos2, Vec2)> {
    const STEP: f32 = 9.0;
    let corners = glass::outline(rect, radius, ARC_SEGMENTS);
    let sharp = |p: Pos2| {
        (p.x == rect.left() || p.x == rect.right()) && (p.y == rect.top() || p.y == rect.bottom())
    };
    let mut line = Vec::with_capacity(corners.len() * 2);
    for (index, &(from, normal)) in corners.iter().enumerate() {
        let (to, _) = corners[(index + 1) % corners.len()];
        if from == to {
            continue;
        }
        // A zero-radius arc has one position and several normals. Give it
        // one miter so an inward band cannot fold back over the corner.
        let out = if sharp(from) {
            let d = from - rect.center();
            Vec2::new(d.x.signum(), d.y.signum())
        } else {
            normal
        };
        line.push((from, out));
        let steps = ((to - from).length() / STEP).floor() as usize;
        // Leave the full 15 pt inward glow clear on either side of a miter.
        let start = 1 + usize::from(sharp(from));
        let end = steps.saturating_sub(usize::from(sharp(to)));
        for step in start..end {
            line.push((from.lerp(to, step as f32 / steps as f32), normal));
        }
    }
    line
}

/// A band along `line`: each row is a distance out from it, and how much of
/// `ink` there is that far out.
fn band(
    painter: &Painter,
    line: &[(Pos2, Vec2)],
    rows: &[(f32, f32)],
    ink: impl Fn(Pos2, Vec2) -> Color32,
) {
    let inks: Vec<Color32> = line.iter().map(|&(at, out)| ink(at, out)).collect();
    if inks.iter().all(|ink| *ink == Color32::TRANSPARENT) {
        return;
    }
    let count = line.len() as u32;
    let mut mesh = Mesh::default();
    for &(offset, amount) in rows {
        for (&(at, out), ink) in line.iter().zip(&inks) {
            mesh.colored_vertex(at + out * offset, ink.gamma_multiply(amount));
        }
    }
    for row in 0..rows.len() as u32 - 1 {
        for index in 0..count {
            let next = (index + 1) % count;
            let (a, b) = (row * count, (row + 1) * count);
            mesh.add_triangle(a + index, b + index, b + next);
            mesh.add_triangle(a + index, b + next, a + next);
        }
    }
    painter.add(mesh);
}

#[cfg(test)]
mod tests {
    use egui::{pos2, vec2};

    use super::*;

    fn card() -> Rect {
        Rect::from_min_size(pos2(100.0, 100.0), vec2(200.0, 120.0))
    }

    fn at(x: f32, y: f32) -> Light {
        Light::new(pos2(x, y), 1.0, true, Color32::from_rgb(200, 40, 40))
    }

    #[test]
    fn a_surface_is_lit_before_the_pointer_reaches_it() {
        assert_eq!(at(150.0, 150.0).near(card()), 1.0, "on it");
        let beside = at(340.0, 150.0).near(card());
        assert!(beside > 0.5 && beside < 1.0, "{beside}");
        assert_eq!(at(700.0, 150.0).near(card()), 0.0, "far off");
        assert_eq!(at(150.0, 150.0).on(0.0).near(card()), 0.0, "not there yet");
    }

    #[test]
    fn the_nearest_edge_is_the_brightest() {
        let light = at(310.0, 160.0);
        let (near, core) = light.falls(pos2(300.0, 160.0));
        let (far, _) = light.falls(pos2(100.0, 160.0));
        assert!(near > 0.9 && core > 0.9);
        assert!(far < near * 0.4, "{far} against {near}");
    }

    #[test]
    fn the_light_is_the_chosen_colour() {
        let red = at(0.0, 0.0);
        assert!(red.colour.r() > 220 && red.colour.g() < 60);
        let day = Light::new(Pos2::ZERO, 1.0, false, Color32::from_rgb(200, 40, 40));
        assert_eq!(day.colour, Color32::from_rgb(200, 40, 40));
    }

    #[test]
    fn an_outline_goes_all_the_way_round() {
        let line = line(card(), 20.0);
        for pair in line.windows(2) {
            assert!((pair[1].0 - pair[0].0).length() < 19.0);
        }
        let (first, last) = (line[0].0, line[line.len() - 1].0);
        assert!((first - last).length() < 19.0);
    }

    #[test]
    fn hover_fill_stays_inside_the_card_when_the_pointer_passes_a_corner() {
        let painter = egui::Context::default().layer_painter(LayerId::background());
        let bounds = card().shrink(0.5);
        for radius in [14.0_f32, 255.0] {
            let r = radius.min(bounds.height() * 0.5);
            let core = bounds.shrink(r);
            for pointer in [
                at(80.0, 90.0),
                at(320.0, 90.0),
                at(80.0, 230.0),
                at(320.0, 230.0),
            ] {
                let Some(Shape::Mesh(mesh)) = pointer.falling(&painter, card(), radius) else {
                    panic!("expected a hover fill");
                };
                for vertex in &mesh.vertices {
                    assert!(core.distance_to_pos(vertex.pos) <= r + 0.001, "{vertex:?}");
                }
            }
        }
        assert_eq!(fan_centre(bounds, 14.0, card().center()), card().center());
    }

    #[test]
    fn the_edge_to_edge_rim_keeps_the_sidebar_seam_square() {
        let corners = egui::CornerRadius {
            nw: 0,
            sw: 0,
            ne: 16,
            se: 16,
        };
        let edge = line(card(), corners);
        for (corner, normal) in [
            (card().left_top(), vec2(-1.0, -1.0)),
            (card().left_bottom(), vec2(-1.0, 1.0)),
        ] {
            assert_eq!(edge.iter().filter(|(p, _)| *p == corner).count(), 1);
            assert!(edge.contains(&(corner, normal)));
        }
        assert!(
            edge.iter()
                .all(|(p, _)| *p != card().right_top() && *p != card().right_bottom())
        );
        assert_eq!(
            line(card(), egui::CornerRadius::same(16)),
            line(card(), 16.0)
        );
    }

    #[test]
    fn it_shines_only_on_the_layer_the_pointer_is_over() {
        let page = LayerId::background();
        let menu = LayerId::new(egui::Order::Foreground, Id::unique("menu"));
        let mut lamp = Lamp {
            pass: 0,
            at: Pos2::ZERO,
            colour: Color32::WHITE,
            moving: false,
            layers: Vec::new(),
        };
        let on = |lamp: &Lamp, layer| {
            lamp.layers
                .iter()
                .find(|(known, _)| *known == layer)
                .map_or(0.0, |(_, presence)| *presence)
        };
        let at = pos2(40.0, 40.0);
        lamp.step(Some(at), Some(page), 0.016, true);
        assert_eq!(lamp.at, at, "it comes up where the pointer is");
        assert!(lamp.moving && on(&lamp, page) > 0.0 && on(&lamp, page) < 1.0);
        for _ in 0..90 {
            lamp.step(Some(at), Some(menu), 0.016, true);
        }
        assert_eq!((on(&lamp, page), on(&lamp, menu)), (0.0, 1.0));
        assert!(!lamp.moving);
        // With motion off it is where the pointer is and nowhere on the way.
        lamp.step(Some(pos2(300.0, 40.0)), Some(page), 0.016, false);
        assert_eq!((lamp.at.x, on(&lamp, page)), (300.0, 1.0));
        assert!(!lamp.moving);
        lamp.step(None, None, 0.016, false);
        assert_eq!(on(&lamp, page), 0.0, "the pointer has gone");
    }
}
