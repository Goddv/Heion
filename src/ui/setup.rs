//! First run.
//!
//! The window is the stage. Behind everything is the background new tabs will
//! open on, moving: with the one the browser comes with, a fjord, which comes
//! up into view with every step until the sun rises over it on the last.
//! Choosing a colour changes the light; choosing another background brings
//! that one up in its place, and the rest of setup happens in front of it.
//!
//! There is no card. Each step is words and things to choose from standing on
//! that background; the step before drifts up and away, and the next one
//! comes in from below. Back and the way forward stay where they are, and an
//! arc of lights under them says how long this is and where it has got to.
//!
//! When it is done the scene stays. The new tab page is the same place, so the
//! camera moves on to where that page wants it, and the page arrives there.
//!
//! Every movement takes its time from the palette, which is zero under Reduce
//! Motion: everything then simply appears, still.
//!
//! First-run choices use the same settings as the browser chrome.

use std::time::Duration;

use crate::l10n::text as tr;
use egui::{
    Align2, Color32, CornerRadius, CursorIcon, FontId, Frame, Id, Key, Pos2, Rect, RichText, Sense,
    Stroke, TextEdit, Ui, Vec2, pos2, vec2,
};

use crate::dot_grid;
use crate::engines::{self, Mark};
use crate::glass::{self, Glass};
use crate::icons::{self, Icon};
use crate::morphicons;
use crate::newtab;
use crate::newtab_hero as hero;
use crate::overlay_glass::Role;
use crate::rim::Light;
use crate::scene::{self, Look, Scene};
use crate::settings::{Layout, NewTabBackground, SearchEngine};
use crate::theme::{self, Palette, Tier};

use super::backdrops::{Choice, Group};
use super::{ChromeContext, UiAction};

/// The welcome screen, the questions, and the final screen.
const STEPS: u8 = 8;
/// How long one step takes to give way to the next.
const SLIDE: f32 = 0.55;
/// How far a step stands off when it is one step away.
const SHIFT: f32 = 60.0;
/// How long one item of a step takes to arrive, and the gap between items.
const REVEAL: f64 = 0.55;
const STAGGER: f64 = 0.075;
/// How far below its place an item starts from.
const RISE: f32 = 16.0;
/// How long the sky has to itself before anything is said.
const OVERTURE: f64 = 0.7;
/// How long one background takes to come up over another.
const CHANGE: f64 = 0.9;
/// The band along the top with the name and Skip in it.
const HEADER: f32 = 58.0;
const MARGIN: f32 = 28.0;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Step {
    Welcome,
    Space,
    Base,
    Backdrop,
    Layout,
    Search,
    Limits,
    Ready,
}

impl Step {
    const ALL: [Self; STEPS as usize] = [
        Self::Welcome,
        Self::Space,
        Self::Base,
        Self::Backdrop,
        Self::Layout,
        Self::Search,
        Self::Limits,
        Self::Ready,
    ];

    fn at(index: u8) -> Self {
        Self::ALL[usize::from(index.min(STEPS - 1))]
    }

    /// Where this step comes; the inverse of [`Step::at`].
    fn index(self) -> u8 {
        self as u8
    }

    fn label(self) -> &'static str {
        tr(match self {
            Self::Welcome => "setup-step-welcome",
            Self::Space => "setup-step-space",
            Self::Base => "setup-step-base",
            Self::Backdrop => "setup-step-backdrop",
            Self::Layout => "setup-step-layout",
            Self::Search => "setup-step-search",
            Self::Limits => "setup-step-heads-up",
            Self::Ready => "setup-step-ready",
        })
    }

    /// Where the camera is: how far down the window the planet's edge comes,
    /// and how near the planet looks.
    fn camera(self) -> (f32, f32) {
        match self {
            Self::Welcome => (0.755, 1.9),
            Self::Space => (0.735, 1.7),
            Self::Base => (0.715, 1.52),
            Self::Backdrop => (0.695, 1.38),
            Self::Layout => (0.68, 1.26),
            Self::Search => (0.665, 1.16),
            Self::Limits => (0.65, 1.07),
            Self::Ready => (0.62, 0.98),
        }
    }
}

/// Where the setup has got to, and which way it is going.
fn step(ctx: &egui::Context, motion: bool) -> f32 {
    let duration = if motion { SLIDE } else { 0.0 };
    ctx.animate_value_with_time(Id::unique("heion_setup_at"), target(ctx) as f32, duration)
}

fn target(ctx: &egui::Context) -> u8 {
    ctx.data(|data| data.get_temp::<u8>(Id::unique("heion_setup_step")))
        .or_else(crate::shot::setup_step)
        .unwrap_or(0)
        .min(STEPS - 1)
}

/// Move to a step, once per press.
///
/// egui can run a frame's layout pass twice with the same input when a
/// widget's size changes, and Next and Back move relative to the current
/// step, so the repeat pass would answer the same click again and skip a
/// step. A double-click on Next is the same press twice; an assistant does
/// not take it as two answers.
fn go(ctx: &egui::Context, to: u8) {
    if moved_just_now(ctx) {
        return;
    }
    let time = ctx.input(|input| input.time);
    ctx.data_mut(|data| {
        data.insert_temp(Id::unique("heion_setup_moved"), time);
        data.insert_temp(Id::unique("heion_setup_step"), to.min(STEPS - 1));
    });
}

/// Whether the setup moved within the last moment, or is still sliding to
/// the step it moved to. A press that lands while a step is arriving is the
/// one that sent it there, seen again, however slowly the frames are coming.
fn moved_just_now(ctx: &egui::Context) -> bool {
    const SETTLE: f64 = 0.3;
    let time = ctx.input(|input| input.time);
    let recent = ctx
        .data(|data| data.get_temp::<f64>(Id::unique("heion_setup_moved")))
        .is_some_and(|at| time - at < SETTLE);
    let sliding = ctx
        .data(|data| data.get_temp::<f32>(Id::unique("heion_setup_shown_at")))
        .is_some_and(|at| (at - f32::from(target(ctx))).abs() > 0.02);
    recent || sliding
}

/// When the current step was arrived at, and whether that was this frame.
fn arrival(ctx: &egui::Context, now: u8) -> (f64, bool) {
    let id = Id::unique("heion_setup_arrived");
    let time = ctx.input(|input| input.time);
    match ctx.data(|data| data.get_temp::<(u8, f64)>(id)) {
        Some((step, at)) if step == now => (at, false),
        _ => {
            ctx.data_mut(|data| data.insert_temp(id, (now, time)));
            (time, true)
        },
    }
}

/// How far the `order`th item of the current step has faded in, eased.
fn reveal(ui: &Ui, order: usize, motion: bool) -> f32 {
    if !motion {
        return 1.0;
    }
    let ctx = ui.ctx();
    let (arrived, _) = arrival(ctx, target(ctx));
    let elapsed =
        ctx.input(|input| input.time) - arrived - opening_wait(ctx) - order as f64 * STAGGER;
    let t = (elapsed / REVEAL).clamp(0.0, 1.0) as f32;
    if t < 1.0 {
        ctx.request_repaint();
    }
    glass::ease_out(t)
}

/// When setup was first drawn.
fn opened(ctx: &egui::Context) -> f64 {
    let time = ctx.input(|input| input.time);
    ctx.data_mut(|data| {
        *data.get_temp_mut_or_insert_with(Id::unique("heion_setup_opened"), || time)
    })
}

/// How long the first thing setup shows waits, for the sky to open first.
/// Nothing after it waits.
fn opening_wait(ctx: &egui::Context) -> f64 {
    let (arrived, _) = arrival(ctx, target(ctx));
    if arrived - opened(ctx) < 0.01 {
        OVERTURE
    } else {
        0.0
    }
}

/// Draw `add` as the `order`th item of its step: it fades in as it comes up
/// to its place.
fn staged<R>(ui: &mut Ui, order: usize, motion: bool, add: impl FnOnce(&mut Ui) -> R) -> R {
    let shown = reveal(ui, order, motion);
    let down = egui::emath::TSTransform::from_translation(vec2(0.0, RISE * (1.0 - shown)));
    ui.scope(|ui| {
        ui.multiply_opacity(shown);
        ui.with_visual_transform(down, add).inner
    })
    .inner
}

/// The colour the screen is drawn in: the first Space's, easing to a new
/// one rather than jumping when it is changed.
fn tint(ctx: &egui::Context, target: Color32, motion: bool) -> Color32 {
    let id = Id::unique("heion_setup_tint");
    let shown = ctx
        .data(|data| data.get_temp::<Color32>(id))
        .unwrap_or(target);
    let next = if motion && shown != target {
        let dt = ctx.input(|input| input.stable_dt).min(0.1);
        let eased = theme::mix(shown, target, (dt * 9.0).min(1.0));
        // Within a step of the target is the target; rounding would
        // otherwise leave it a shade short for ever.
        let close = eased
            .to_array()
            .iter()
            .zip(target.to_array())
            .all(|(a, b)| a.abs_diff(b) <= 2);
        if close {
            target
        } else {
            ctx.request_repaint();
            eased
        }
    } else {
        target
    };
    ctx.data_mut(|data| data.insert_temp(id, next));
    next
}

/// What every part of a step is drawn with.
#[derive(Clone, Copy)]
struct View {
    /// What the surfaces are made of, and the ink for the bare background.
    palette: Palette,
    /// The first Space's colour, as it is this frame.
    colour: Color32,
    /// The pointer's light, in that colour.
    light: Light,
    motion: bool,
    /// The part of the window a step has.
    body: Rect,
    /// A window short enough to leave things out.
    short: bool,
}

/// How far one background has come up over the one before it.
#[derive(Clone, Copy)]
struct Change {
    from: NewTabBackground,
    to: NewTabBackground,
    at: f64,
}

/// The background on its way out, and how much of the chosen one is there.
fn changing(ctx: &egui::Context, to: NewTabBackground, motion: bool) -> (NewTabBackground, f32) {
    let id = Id::unique("heion_setup_background");
    let time = ctx.input(|input| input.time);
    let change = ctx.data_mut(|data| {
        let change = data.get_temp_mut_or_insert_with(id, || Change {
            from: to,
            to,
            at: f64::NEG_INFINITY,
        });
        if change.to != to {
            *change = Change {
                from: change.to,
                to,
                at: time,
            };
        }
        *change
    });
    let t = ((time - change.at) / CHANGE).clamp(0.0, 1.0) as f32;
    if !motion || t >= 1.0 {
        return (change.from, 1.0);
    }
    ctx.request_repaint();
    (change.from, t * t * (3.0 - 2.0 * t))
}

/// Send a ring out from `at`, through whatever is behind the step.
fn ripple(ui: &Ui, background: NewTabBackground, at: Pos2) {
    if background == NewTabBackground::Grid {
        dot_grid::Glow::ripple(ui, grid_id(), at);
    } else {
        let window = ui.ctx().content_rect();
        scene::ripple(ui, newtab::scene_id(), at - window.min);
    }
}

fn grid_id() -> Id {
    Id::unique("heion_setup_grid")
}

/// The background, and the one it is taking over from.
fn backdrop(
    root: &Ui,
    chrome: &ChromeContext,
    palette: &Palette,
    colour: Color32,
    body: Rect,
    motion: bool,
) {
    let window = root.ctx().content_rect();
    let now = target(root.ctx());
    let painter = root.painter().clone();
    let chosen = chrome.settings.new_tab_background;
    let (before, there) = changing(root.ctx(), chosen, motion);
    let moving = chosen.scene().is_some() || (there < 1.0 && before.scene().is_some());
    // The clock is the new tab page's, so that page finds the sky as setup
    // left it.
    const SETUP: u64 = u64::MAX;
    let moment = if moving {
        scene::advance(root, newtab::scene_id(), window, SETUP, motion)
    } else {
        scene::arrive(root, newtab::scene_id(), SETUP, motion)
    };
    // The planet keeps below the words, down to where the buttons are.
    let (rim, zoom) = Step::at(now).camera();
    let gap = if Step::at(now) == Step::Ready {
        46.0
    } else {
        26.0
    };
    let rim = known_height(root.ctx(), now)
        .map_or(0.0, |high| {
            body.min.y + (body.height() - high).max(0.0) * ABOVE + high + gap
        })
        .min(body.max.y)
        .max(window.height() * rim);
    let part = |name, to, pace| scene::glide(root, name, to, pace, motion);
    let mut look = Look::new(
        chosen.scene().unwrap_or(Scene::Horizon),
        palette.dark,
        colour,
        part("follow", 0.72, 3.0),
        part("rim", rim, 3.2),
    );
    look.zoom = part("zoom", zoom, 3.2);
    look.sun = part(
        "sun",
        f32::from(u8::from(Step::at(now) == Step::Ready)),
        2.0,
    );
    look.day = part("day", look.day, 6.0);

    let grid =
        chosen == NewTabBackground::Grid || (there < 1.0 && before == NewTabBackground::Grid);
    let glow = dot_grid::Glow::sample(root, grid_id(), window, motion && grid);
    let paint = |choice: NewTabBackground, there: f32| {
        newtab::Background {
            choice,
            look: Look {
                scene: choice.scene().unwrap_or(look.scene),
                there,
                ..look
            },
            moment,
            glow: &glow,
            motion,
        }
        .paint(root, &painter, window, CornerRadius::ZERO, chrome, palette);
        if choice.uses_window_backdrop() && chrome.native_glass.new_tab_backdrop {
            let wash = super::day_wash(palette) * there;
            painter.rect_filled(window, CornerRadius::ZERO, palette.bg.gamma_multiply(wash));
        }
        if choice == NewTabBackground::CustomImage {
            // It could be a picture of anything, and there are words to read.
            painter.rect_filled(
                window,
                CornerRadius::ZERO,
                Color32::from_black_alpha(96).gamma_multiply(there),
            );
        }
    };
    if there < 1.0 {
        // Over the window's own glass there is nothing to come up over, so
        // the old one goes instead.
        let clear = chosen.uses_window_backdrop() && chrome.native_glass.new_tab_backdrop;
        paint(before, if clear { 1.0 - there } else { 1.0 });
    }
    paint(chosen, there);
    if let Some(capture) = &chrome.capture {
        crate::backdrop::capture_into(&painter, window, capture);
    }
}

/// The palette for words on `background`. A picture is dimmed to be read over,
/// whatever the theme is, and in front of one setup is dark as well.
fn palette_over(chrome: &ChromeContext, background: NewTabBackground) -> Palette {
    let palette = newtab::page_palette(chrome, background);
    if palette.dark || background != NewTabBackground::CustomImage {
        return palette;
    }
    let accent = chosen_colour(chrome);
    let mut night = theme::resolve(
        theme::ThemeMode::Dark,
        true,
        theme::AccentColor::Custom(accent.r(), accent.g(), accent.b()),
        &palette.appearance,
    )
    .with_translucency(palette.translucency);
    night.material.animation = palette.material.animation;
    night
}

/// The whole setup, or nothing at all.
///
/// Returns whether it took the frame. It takes the frame completely: no
/// chrome, no page, nothing behind it to click on by accident.
pub(crate) fn draw(root: &mut Ui, chrome: &mut ChromeContext, actions: &mut Vec<UiAction>) -> bool {
    if chrome.settings.seen_setup {
        return false;
    }
    let ctx = root.ctx().clone();
    let window = ctx.content_rect();
    let motion = chrome.palette.material.animation > 0.0;
    let time = ctx.input(|input| input.time);
    let first_frame = ctx
        .data(|data| data.get_temp::<f64>(Id::unique("heion_setup_opened")))
        .is_none();
    let opened = opened(&ctx);
    if first_frame {
        // From the first frame the browser is drawn in the first Space's
        // colour, not in a default accent that nothing on screen chose.
        let first = chosen_colour(chrome);
        if chrome.settings.accent != theme::AccentColor::Custom(first.r(), first.g(), first.b()) {
            choose_colour(chrome, actions, first);
        }
    }
    let now = target(&ctx);
    let (_, arrived) = arrival(&ctx, now);
    let background = chrome.settings.new_tab_background;
    let mut palette = palette_over(chrome, background);
    let colour = tint(&ctx, chosen_colour(chrome), motion);
    let short = window.height() < 640.0;
    let dock = if short { 112.0 } else { 152.0 };
    let body = Rect::from_min_max(
        pos2(window.min.x, window.min.y + HEADER),
        pos2(
            window.max.x,
            (window.max.y - dock).max(window.min.y + HEADER + 60.0),
        ),
    );
    backdrop(root, chrome, &palette, colour, body, motion);
    // Quiet words are read against a sky and not a surface, so they are less
    // quiet than they are elsewhere.
    palette.text_muted = theme::mix(palette.text_muted, palette.text, 0.45);

    // Setup's controls are the ones in Settings, on this page's glass.
    *root.visuals_mut() = theme::visuals(&palette);

    // Registered before the steps, so what is on them wins over it.
    let empty = root.interact(window, grid_id().with("click"), Sense::click());
    if motion
        && empty.clicked()
        && let Some(at) = empty.interact_pointer_pos()
    {
        ripple(root, background, at);
    }
    super::title_bar(
        root,
        window.with_max_y(window.min.y + HEADER * 0.7),
        Id::unique("heion_setup_title_bar"),
        actions,
    );
    if motion && arrived && Step::at(now) == Step::Ready {
        let (rim, _) = Step::Ready.camera();
        ripple(root, background, window.lerp_inside(vec2(0.5, rim)));
    }

    let view = View {
        light: Light::follow(root, &palette, colour),
        palette,
        colour,
        motion,
        body,
        short,
    };
    let at = step(&ctx, motion);
    ctx.data_mut(|data| data.insert_temp(Id::unique("heion_setup_shown_at"), at));
    // Only the neighbours are drawn. A step two away has nothing to contribute
    // but widget ids.
    for index in 0..STEPS {
        let offset = f32::from(index) - at;
        if offset.abs() >= 1.0 {
            continue;
        }
        let width = (body.width() - 2.0 * MARGIN).clamp(260.0, 1040.0);
        let rect = Rect::from_center_size(body.center(), vec2(width, body.height()));
        let mut ui = root.new_child(
            egui::UiBuilder::new()
                .id_salt(("heion_setup_panel", index))
                .max_rect(rect.translate(vec2(0.0, offset * SHIFT)))
                .layout(egui::Layout::top_down(egui::Align::Center)),
        );
        ui.set_clip_rect(body);
        // One is all but gone before the next is there to be read.
        ui.multiply_opacity((1.0 - 1.7 * offset.abs()).clamp(0.0, 1.0));
        if index != now {
            // Halfway past is not something to answer.
            ui.disable();
            // Disabling fades as well, which this has done for itself.
            ui.set_opacity((1.0 - 1.7 * offset.abs()).clamp(0.0, 1.0));
        }
        // A window too short for the step scrolls it rather than cutting it
        // off.
        egui::ScrollArea::vertical()
            .id_salt(("heion_setup_step", index))
            .auto_shrink([false, false])
            .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::VisibleWhenNeeded)
            .show(&mut ui, |ui| {
                centred(ui, index, body.height(), |ui| {
                    panel(ui, chrome, actions, Step::at(index), &view);
                });
            });
    }

    // What stays put, coming in once the sky has had its moment.
    let shown = if motion {
        let t = ((time - opened - OVERTURE - 0.5) / 0.9).clamp(0.0, 1.0) as f32;
        if t < 1.0 {
            ctx.request_repaint();
        }
        glass::ease_out(t)
    } else {
        1.0
    };
    let mut fixed = root.new_child(egui::UiBuilder::new().max_rect(window));
    fixed.multiply_opacity(shown);
    header(&mut fixed, chrome, actions, window, now, &view);
    progress(&fixed, window, at, now, &view);
    footer(&mut fixed, chrome, actions, window, dock, now, &view);
    keyboard(&ctx, chrome, actions, now);
    true
}

/// How much of the room a step does not need goes above it.
const ABOVE: f32 = 0.46;

fn height_id(index: u8) -> Id {
    Id::unique("heion_setup_height").with(index)
}

/// How high a step was the last time it was drawn.
fn known_height(ctx: &egui::Context, index: u8) -> Option<f32> {
    ctx.data(|data| data.get_temp::<f32>(height_id(index)))
}

/// Put what `add` draws in the middle of `room`, a little above it, going by
/// how high it was the last time.
fn centred(ui: &mut Ui, index: u8, room: f32, add: impl FnOnce(&mut Ui)) {
    let known = known_height(ui.ctx(), index);
    let spare = (room - known.unwrap_or(room * 0.6)).max(0.0);
    ui.add_space(spare * ABOVE);
    let top = ui.cursor().top();
    if known.is_none() {
        // Nobody should see it jump to its place.
        ui.set_opacity(0.0);
        ui.ctx().request_repaint();
    }
    add(ui);
    let height = ui.cursor().top() - top;
    if known.is_none_or(|known| (known - height).abs() > 0.5) {
        ui.ctx()
            .data_mut(|data| data.insert_temp(height_id(index), height));
        ui.ctx().request_repaint();
    }
}

fn panel(
    ui: &mut Ui,
    chrome: &mut ChromeContext,
    actions: &mut Vec<UiAction>,
    step: Step,
    view: &View,
) {
    match step {
        Step::Welcome => welcome(ui, chrome, actions, view),
        Step::Space => space(ui, chrome, actions, view),
        Step::Base => base(ui, chrome, actions, view),
        Step::Backdrop => backdrops(ui, chrome, actions, view),
        Step::Layout => layout(ui, chrome, actions, view),
        Step::Search => search(ui, chrome, actions, view),
        Step::Limits => limits(ui, view),
        Step::Ready => ready(ui, chrome, view),
    }
}

/// The question a step asks. What there is to answer it with says the rest.
fn heading(ui: &mut Ui, view: &View, title: &str) {
    let palette = &view.palette;
    let size = (ui.available_width() * 0.052).clamp(27.0, if view.short { 32.0 } else { 44.0 });
    let weight = if palette.dark { 250.0 } else { 330.0 };
    staged(ui, 0, view.motion, |ui| {
        ui.label(hero::set_thin(title, size, weight, palette.text));
    });
    ui.add_space(if view.short { 20.0 } else { 40.0 });
}

/// Centred words, no wider than reads well.
fn paragraph(ui: &mut Ui, words: &str, size: f32, width: f32, ink: Color32) {
    ui.allocate_ui_with_layout(
        vec2(ui.available_width().min(width), 0.0),
        egui::Layout::top_down(egui::Align::Center),
        |ui| ui.label(RichText::new(words).size(size).color(ink)),
    );
}

/// Draw `add` on a piece of glass at `rect`: the system's, where it has any.
fn on_glass<R>(
    ui: &mut Ui,
    rect: Rect,
    palette: &Palette,
    role: Role,
    add: impl FnOnce(&mut Ui) -> R,
) -> R {
    let there = ui.opacity();
    let light = Light::of(ui.painter(), palette.dark);
    let round = f32::from(role.radius()).min(rect.size().min_elem() * 0.5);
    light.under(ui.painter(), rect, round, 0.0);
    let surface = newtab::glass_surface_at(ui, rect, palette, role, 1.0).fade(there);
    let mut on = ui.new_child(egui::UiBuilder::new().max_rect(rect));
    if surface.is_native() {
        // The system fades the glass and what is on it as one.
        on.set_opacity(1.0);
    }
    light.fill(on.painter(), rect, round);
    let result = add(&mut on);
    light.over(on.painter(), rect, round, 0.0);
    surface.finish(ui, rect, role);
    result
}

/// A [`halo`] behind one of the choices, from just inside its edge.
fn halo_behind(
    painter: &egui::Painter,
    palette: &Palette,
    choice: Rect,
    tier: Tier,
    colour: Color32,
    amount: f32,
) {
    const INSIDE: f32 = 4.0;
    let round = (palette.rounding(tier, choice) - INSIDE).max(0.0);
    halo(painter, choice.shrink(INSIDE), round, colour, amount);
}

/// How lit a choice is: chosen, and under the pointer.
fn lights(ui: &Ui, response: &egui::Response, chosen: bool, palette: &Palette) -> (f32, f32) {
    let animation = palette.material.animation;
    let ease = |name: &str, on: bool, time: f32| {
        let id = response.id.with(name);
        glass::ease_out(ui.ctx().animate_bool_with_time(id, on, time))
    };
    let pointed = response.hovered() || response.has_focus();
    (
        ease("chosen", chosen, animation),
        ease("pointed", pointed, animation.min(0.14)),
    )
}

/// Light round a choice, under it.
fn halo(painter: &egui::Painter, rect: Rect, radius: f32, colour: Color32, amount: f32) {
    if amount > 0.0 {
        painter.add(glass::shadow(
            rect,
            radius,
            colour.gamma_multiply(0.42 * amount),
            30.0,
            glass::Inner::Under,
        ));
    }
}

fn welcome(ui: &mut Ui, chrome: &mut ChromeContext, actions: &mut Vec<UiAction>, view: &View) {
    let palette = &view.palette;
    let wide = ui.available_width();
    let size = (wide * 0.21)
        .min(view.body.height() * 0.34)
        .clamp(72.0, 196.0);
    let size = (size / 4.0).floor() * 4.0;
    let (rect, response) = ui.allocate_exact_size(vec2(wide, size * 0.92), Sense::hover());
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::accesskit::Role::Heading, true, heion_core::APP_NAME)
    });
    let style = hero::Style {
        ink: palette.text,
        shade: None,
        glow: palette.dark.then_some(view.colour),
        weight: if palette.dark { 80.0 } else { 150.0 },
        left: false,
        plain: false,
    };
    // Letter by letter, out of the dark and into focus.
    let elapsed = {
        let ctx = ui.ctx();
        let (arrived, _) = arrival(ctx, target(ctx));
        (ctx.input(|input| input.time) - arrived - opening_wait(ctx)) as f32
    };
    let motion = view.motion;
    if motion && elapsed < 2.4 {
        ui.ctx().request_repaint();
    }
    hero::word(
        ui,
        rect.center(),
        heion_core::APP_NAME,
        size,
        style,
        |index| {
            if motion {
                glass::ease_out(((elapsed - index as f32 * 0.12) / 1.3).clamp(0.0, 1.0))
            } else {
                1.0
            }
        },
    );
    ui.add_space(if view.short { 14.0 } else { 30.0 });
    staged(ui, 9, motion, |ui| {
        super::language_picker(ui, chrome.settings, false, actions);
    });
}

fn space(ui: &mut Ui, chrome: &mut ChromeContext, actions: &mut Vec<UiAction>, view: &View) {
    let palette = &view.palette;
    heading(ui, view, tr("setup-name-your-first-space"));
    staged(ui, 2, view.motion, |ui| {
        space_name(ui, chrome, actions, view);
    });
    ui.add_space(if view.short { 18.0 } else { 34.0 });
    staged(ui, 3, view.motion, |ui| {
        let width = ui.available_width().min(380.0);
        ui.allocate_ui_with_layout(
            vec2(width, 0.0),
            egui::Layout::top_down(egui::Align::Min),
            |ui| {
                let current = chosen_colour(chrome);
                let id = Id::unique("heion_setup_tone");
                if let Some(colour) = tone_picker(ui, palette, current, width, id) {
                    choose_colour(chrome, actions, colour);
                    // The light changes from where it was changed.
                    if view.motion
                        && let Some(at) = ui.input(|input| input.pointer.interact_pos())
                    {
                        ripple(ui, chrome.settings.new_tab_background, at);
                    }
                }
            },
        );
    });
}

/// The Space's name, written large in a field of the page's glass.
fn space_name(ui: &mut Ui, chrome: &mut ChromeContext, actions: &mut Vec<UiAction>, view: &View) {
    let palette = &view.palette;
    let size = if view.short { 26.0 } else { 34.0 };
    let width = ui.available_width().min(460.0);
    let (field, _) = ui.allocate_exact_size(vec2(width, size + 32.0), Sense::hover());
    let weight = if palette.dark { 250.0 } else { 330.0 };
    let id = Id::unique("heion_setup_space_name");
    let round = palette.rounding(Tier::Hero, field);
    let lit = glass::ease_out(ui.ctx().animate_bool_with_time(
        id.with("lit"),
        ui.ctx().memory(|memory| memory.has_focus(id)),
        if view.motion { 0.4 } else { 0.0 },
    ));
    view.light.under(ui.painter(), field, round, 0.8 * lit);
    let edit = on_glass(ui, field, palette, Role::SearchPill, |ui| {
        let mut set = |ui: &Ui, text: &dyn egui::TextBuffer, _wrap: f32| {
            hero::thin(ui.painter(), text.as_str(), size, weight, palette.text)
        };
        let mut editor = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(field.shrink2(vec2(24.0, 0.0)))
                .layout(egui::Layout::left_to_right(egui::Align::Center)),
        );
        let edit = editor.add(
            TextEdit::singleline(&mut chrome.settings.first_space)
                .id(id)
                .frame(Frame::NONE)
                .layouter(&mut set)
                .align(egui::Align2::CENTER_CENTER)
                .hint_text(hero::set_thin(
                    tr("common-home"),
                    size,
                    weight,
                    palette.text.gamma_multiply(0.42),
                ))
                .char_limit(40)
                .desired_width(field.width() - 48.0),
        );
        view.light.over(ui.painter(), field, round, lit);
        edit
    });
    // Typing can start as soon as the step is there.
    let ready = Id::unique("heion_setup_space_ready");
    let here = Step::at(target(ui.ctx())) == Step::Space;
    if here != ui.ctx().data(|data| data.get_temp(ready).unwrap_or(false)) {
        ui.ctx().data_mut(|data| data.insert_temp(ready, here));
        if here {
            edit.request_focus();
        }
    }
    if edit.lost_focus() {
        actions.push(UiAction::SettingsChanged);
    }
}

/// True for the first half of every `period` seconds: a slow tick for a
/// demonstration that repeats itself.
fn pulse(ui: &Ui, period: f64) -> bool {
    let time = ui.input(|input| input.time);
    ui.ctx().request_repaint_after(Duration::from_millis(100));
    (time / period).fract() < 0.5
}

/// The colour the first Space is shown in, which is also the accent.
fn chosen_colour(chrome: &ChromeContext) -> Color32 {
    chrome.browser.space_colour(0, chrome.settings.space_colour)
}

/// Make `colour` the first Space's and the browser's accent.
fn choose_colour(chrome: &mut ChromeContext, actions: &mut Vec<UiAction>, colour: Color32) {
    chrome
        .browser
        .set_space_colour(0, Some([colour.r(), colour.g(), colour.b()]));
    chrome.settings.accent = theme::AccentColor::Custom(colour.r(), colour.g(), colour.b());
    actions.push(UiAction::SettingsChanged);
}

/// Deep, classic or soft, then ten hues in that tone. Changing the tone keeps
/// the hue, so the colour deepens or pales in place rather than being lost.
///
/// Shared by setup and the Accent colour settings. Returns the colour picked
/// this frame, if one was.
pub(super) fn tone_picker(
    ui: &mut Ui,
    palette: &Palette,
    current: Color32,
    width: f32,
    tone_id: Id,
) -> Option<Color32> {
    let palette = *palette;
    let mut picked = None;
    let found = theme::Tone::find(current);
    let tone = ui
        .ctx()
        .data(|data| data.get_temp::<theme::Tone>(tone_id))
        .or(found.map(|(tone, _)| tone))
        .unwrap_or_default();

    // The same tab slider every other choice in Heion uses.
    let labels: Vec<&str> = theme::Tone::ALL.iter().map(|each| each.label()).collect();
    let selected = theme::Tone::ALL
        .iter()
        .position(|&each| each == tone)
        .unwrap_or(1);
    let chosen = ui
        .allocate_ui_with_layout(
            vec2(width, 0.0),
            egui::Layout::top_down(egui::Align::Min),
            |ui| crate::widgets::segmented(ui, selected, &labels, &palette),
        )
        .inner;
    if let Some(index) = chosen
        && index != selected
    {
        let each = theme::Tone::ALL[index];
        ui.ctx().data_mut(|data| data.insert_temp(tone_id, each));
        let hue = found.map_or(0, |(_, hue)| hue);
        picked = Some(each.colours()[hue]);
    }
    ui.add_space(14.0);

    let colours = tone.colours();
    let step = width / colours.len() as f32;
    let (row, _) = ui.allocate_exact_size(vec2(width, 34.0), Sense::hover());
    for (index, colour) in colours.into_iter().enumerate() {
        let dot = Rect::from_min_size(
            pos2(row.min.x + index as f32 * step, row.min.y),
            vec2(step, 34.0),
        );
        let chosen = current == colour;
        let response = ui
            .interact(dot, tone_id.with(("hue", index)), Sense::click())
            .on_hover_cursor(CursorIcon::PointingHand);
        let lit = glass::ease_out(ui.ctx().animate_bool_with_time(
            response.id,
            chosen,
            palette.material.animation,
        ));
        let hover = ui.ctx().animate_bool_with_time(
            response.id.with("hover"),
            response.hovered() || response.has_focus(),
            palette.material.animation.min(0.12),
        );
        let centre = dot.center();
        if lit > 0.0 {
            ui.painter().add(glass::shadow(
                Rect::from_center_size(centre, vec2(20.0, 20.0)),
                10.0,
                colour.gamma_multiply(0.7 * lit),
                12.0,
                glass::Inner::Under,
            ));
        }
        ui.painter()
            .circle_filled(centre, 9.0 + 1.5 * hover + 1.5 * lit, colour);
        // A clear ring, as macOS marks the chosen swatch, so the choice reads
        // without relying on the glow alone.
        if lit > 0.0 {
            ui.painter().circle_stroke(
                centre,
                14.0,
                Stroke::new(2.0, palette.text.gamma_multiply(0.85 * lit)),
            );
        }
        if response.has_focus() {
            icons::paint_focus(ui, &palette, dot.shrink(1.0), Tier::Control);
        }
        response.widget_info(|| {
            egui::WidgetInfo::selected(
                egui::Role::RadioButton,
                true,
                chosen,
                format!("{} {}", tone.label(), index + 1),
            )
        });
        if response.clicked() && !chosen {
            picked = Some(colour);
        }
    }
    picked
}

/// What the window is built from, as small windows to choose between.
/// Where they fit in a row they stand along the planet's curve.
fn base(ui: &mut Ui, chrome: &mut ChromeContext, actions: &mut Vec<UiAction>, view: &View) {
    const GAP: f32 = 14.0;
    let palette = &view.palette;
    heading(ui, view, tr("setup-pick-a-base"));
    let bases = theme::Base::ALL;
    let count = bases.len();
    let room = ui.available_width();
    let fits = |card: f32| (((room + GAP) / (card + GAP)).floor() as usize).clamp(1, count);
    let card = if fits(96.0) == count {
        ((room - GAP * (count - 1) as f32) / count as f32).min(176.0)
    } else {
        124.0
    };
    let per_row = fits(card);
    let curved = per_row == count;
    const HIGH: f32 = 96.0;
    let drop = |column: usize| {
        let middle = (count - 1) as f32 * 0.5;
        let aside = (column as f32 - middle) / middle.max(1.0);
        if curved { 26.0 * aside * aside } else { 0.0 }
    };
    let mut order = 2;
    for chunk in bases.chunks(per_row) {
        let width = chunk.len() as f32 * card + (chunk.len() - 1) as f32 * GAP;
        let high = HIGH + drop(0) + 6.0;
        let (row, _) = ui.allocate_exact_size(vec2(width, high), Sense::hover());
        for (column, &base) in chunk.iter().enumerate() {
            let at = Rect::from_min_size(
                row.min + vec2(column as f32 * (card + GAP), 6.0 + drop(column)),
                vec2(card, HIGH),
            );
            let selected = chrome.settings.appearance.base == base;
            let clicked = staged(ui, order, view.motion, |ui| {
                let mut slot = ui.new_child(egui::UiBuilder::new().id_salt(order).max_rect(at));
                let glow = slot.ctx().animate_bool_with_time(
                    slot.scope_id().with("glow"),
                    selected,
                    palette.material.animation,
                );
                halo_behind(slot.painter(), palette, at, Tier::Card, view.colour, glow);
                glass::paint(
                    slot.painter(),
                    at.translate(vec2(0.0, -3.0 * glow)),
                    palette,
                    Glass::tier(Tier::Card).strength(0.8).no_shadow(),
                );
                let response = super::settings_page::base_card(
                    &mut slot,
                    palette,
                    &chrome.settings.appearance,
                    base,
                    selected,
                    card,
                );
                check_badge(
                    slot.painter(),
                    palette,
                    pos2(response.rect.max.x - 10.0, response.rect.min.y + 8.0),
                    glass::ease_out(glow),
                );
                response.clicked()
            });
            order += 1;
            if clicked && !selected {
                chrome.settings.appearance.base = base;
                actions.push(UiAction::SettingsChanged);
            }
        }
        ui.add_space(GAP);
    }
}

/// What new tabs open on. Setup is standing in front of it, so choosing one
/// shows it at full size.
fn backdrops(ui: &mut Ui, chrome: &mut ChromeContext, actions: &mut Vec<UiAction>, view: &View) {
    const GAP: f32 = 16.0;
    const CAPTION: f32 = 24.0;
    const LABEL: f32 = 26.0;
    const WIDEST_ROW: usize = 6;
    let palette = &view.palette;
    heading(ui, view, tr("setup-pick-a-backdrop"));
    let room = ui.available_width();
    let columns = ((room + GAP) / (104.0 + GAP))
        .floor()
        .clamp(2.0, WIDEST_ROW as f32) as usize;
    let widest = if view.short { 168.0 } else { 204.0 };
    let width = ((room - GAP * (columns - 1) as f32) / columns as f32).min(widest);
    let picture = vec2(width, (width * 0.57).round());

    let [animated, still, mut custom] = Group::ALL.map(|group| group.choices(chrome.wallpaper));
    // The latest pictures, as many as there is room for beside the way to add
    // one. The rest are in the start page's own menu.
    let places = if columns == WIDEST_ROW {
        columns - still.len()
    } else {
        columns
    };
    // The chosen one is always among them.
    custom.sort_by_key(|choice| (matches!(choice, Choice::Add), choice.chosen(chrome)));
    custom.drain(..custom.len().saturating_sub(places));
    // Each row is one group, or two that fit side by side.
    let mut rows: Vec<Vec<(Option<Group>, Vec<Choice>)>> = Vec::new();
    let mut rest = animated;
    let mut name = Some(Group::Animated);
    while !rest.is_empty() {
        let after = rest.split_off(columns.min(rest.len()));
        rows.push(vec![(name.take(), rest)]);
        rest = after;
    }
    if columns == WIDEST_ROW {
        rows.push(vec![
            (Some(Group::Static), still),
            (Some(Group::Custom), custom),
        ]);
    } else {
        let mut rest = still;
        let mut name = Some(Group::Static);
        while !rest.is_empty() {
            let after = rest.split_off(columns.min(rest.len()));
            rows.push(vec![(name.take(), rest)]);
            rest = after;
        }
        rows.push(vec![(Some(Group::Custom), custom)]);
    }

    let mut order = 2;
    let across = columns as f32 * (width + GAP) - GAP;
    for row in rows {
        let above = if row.iter().any(|(name, _)| name.is_some()) {
            CAPTION
        } else {
            0.0
        };
        let (space, _) =
            ui.allocate_exact_size(vec2(across, above + picture.y + LABEL), Sense::hover());
        let mut from = space.min;
        for (name, choices) in row {
            if let Some(name) = name {
                staged(ui, order, view.motion, |ui| {
                    let ink = theme::mix(palette.text_muted, palette.text, 0.35);
                    let words = newtab::small_capitals(name.label(), ink);
                    let words = ui.painter().layout_job(words);
                    ui.painter().galley(from + vec2(2.0, 2.0), words, ink);
                });
            }
            for choice in choices {
                let at = Rect::from_min_size(from + vec2(0.0, above), picture);
                from.x += width + GAP;
                backdrop_tile(ui, chrome, actions, view, &choice, at, LABEL, order);
                order += 1;
            }
        }
        ui.add_space(8.0);
    }
}

/// One backdrop to choose, at `at`, with its name in the `below` under it.
#[expect(clippy::too_many_arguments)]
fn backdrop_tile(
    ui: &mut Ui,
    chrome: &mut ChromeContext,
    actions: &mut Vec<UiAction>,
    view: &View,
    choice: &Choice,
    at: Rect,
    below: f32,
    order: usize,
) {
    let palette = &view.palette;
    let chosen = choice.chosen(chrome);
    let key = match choice {
        Choice::Kept(picture) => Id::unique("heion_setup_picture").with(picture.id),
        choice => Id::unique("heion_setup_backdrop").with(choice.label()),
    };
    let response = ui
        .interact(at.with_max_y(at.max.y + below), key, Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand);
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::Role::RadioButton, true, chosen, choice.label())
    });
    let wallpaper = chrome.wallpaper;
    staged(ui, order, view.motion, |ui| {
        let (lit, pointed) = lights(ui, &response, chosen, palette);
        let at = at.translate(vec2(0.0, -4.0 * pointed.max(lit)));
        let radius = palette.corner(Tier::Panel);
        let round = f32::from(radius.nw);
        halo_behind(ui.painter(), palette, at, Tier::Panel, view.colour, lit);
        if !matches!(choice, Choice::Add) {
            let shadow = Color32::BLACK.gamma_multiply(0.35);
            ui.painter()
                .add(glass::shadow(at, round, shadow, 16.0, glass::Inner::Under));
        }
        view.light.under(ui.painter(), at, round, 0.0);
        choice.paint(ui, at, radius, palette, wallpaper);
        let edge = theme::mix(palette.text, palette.accent, lit)
            .gamma_multiply(egui::lerp(0.18 + 0.30 * pointed..=1.0, lit));
        ui.painter().rect_stroke(
            at,
            radius,
            Stroke::new(1.0 + 1.5 * lit, edge),
            egui::StrokeKind::Inside,
        );
        view.light.over(ui.painter(), at, round, 0.0);
        let badge = at.right_top() + vec2(-BADGE_INSET, BADGE_INSET);
        check_badge(ui.painter(), palette, badge, lit);
        let ink = theme::mix(palette.text_muted, palette.text, lit.max(pointed));
        let mut job = egui::text::LayoutJob::simple_singleline(
            choice.label().to_owned(),
            FontId::proportional(13.0),
            ink,
        );
        job.wrap = egui::text::TextWrapping::truncate_at_width(at.width());
        let words = ui.painter().layout_job(job);
        ui.painter().galley(
            pos2(at.center().x, at.max.y + 15.0) - words.size() * 0.5,
            words,
            ink,
        );
    });
    if response.clicked() && !chosen {
        choice.choose(chrome, actions);
        if view.motion
            && let Choice::Drawn(background) = choice
        {
            ripple(ui, *background, at.center());
        }
    }
}

fn layout(ui: &mut Ui, chrome: &mut ChromeContext, actions: &mut Vec<UiAction>, view: &View) {
    const GAP: f32 = 22.0;
    const INSET: f32 = 14.0;
    let palette = &view.palette;
    heading(ui, view, tr("setup-choose-a-layout"));
    let room = ui.available_width();
    let count = Layout::ALL.len() as f32;
    // Side by side while there is room for that, and one above the other where
    // there is not.
    let across = room >= 2.0 * 220.0 + GAP;
    let widest = if view.short { 250.0 } else { 340.0 };
    let width = if across {
        ((room - GAP * (count - 1.0)) / count).min(widest)
    } else {
        room.min(300.0)
    };
    let picture = vec2(width - 2.0 * INSET, ((width - 2.0 * INSET) * 0.52).round());
    let card = vec2(width, picture.y + INSET + 46.0);
    let total = if across {
        vec2(width * count + GAP * (count - 1.0), card.y)
    } else {
        vec2(width, card.y * count + GAP * (count - 1.0))
    };
    let (board, _) = ui.allocate_exact_size(total, Sense::hover());
    let background = chrome.settings.new_tab_background;
    let photo = chrome.wallpaper.photo();
    for (order, option) in Layout::ALL.into_iter().enumerate() {
        let step = if across {
            vec2(width + GAP, 0.0)
        } else {
            vec2(0.0, card.y + GAP)
        };
        let rect = Rect::from_min_size(board.min + step * order as f32, card);
        let chosen = chrome.settings.layout == option;
        let id = Id::unique("heion_setup_layout").with(order);
        let response = ui
            .interact(rect, id, Sense::click())
            .on_hover_cursor(CursorIcon::PointingHand);
        response.widget_info(|| {
            egui::WidgetInfo::selected(egui::Role::RadioButton, true, chosen, option.label())
        });
        // The sketch acts out its layout under the pointer: the sidebar moves
        // to another tab, and the full page shows its controls sliding in from
        // the edge, the way they will.
        let acting = glass::ease_out(ui.ctx().animate_bool_with_time(
            response.id.with("acting"),
            response.hovered() || (chosen && view.motion && pulse(ui, 2.6)),
            if view.motion { 0.32 } else { 0.0 },
        ));
        staged(ui, 2 + order, view.motion, |ui| {
            let (lit, pointed) = lights(ui, &response, chosen, palette);
            let rect = rect.translate(vec2(0.0, -4.0 * pointed));
            halo_behind(ui.painter(), palette, rect, Tier::Tile, view.colour, lit);
            on_glass(ui, rect, palette, Role::DashboardCard, |ui| {
                layout_sketch(
                    ui.painter(),
                    palette,
                    Rect::from_min_size(rect.min + vec2(INSET, INSET), picture),
                    option,
                    acting,
                    hero::bare_ink(palette, background.pictured(palette.dark)),
                    |painter, page, corners| {
                        newtab::paint_thumbnail(
                            painter,
                            page,
                            corners,
                            palette,
                            background,
                            photo.as_ref(),
                        );
                    },
                );
                let under =
                    Rect::from_min_max(pos2(rect.min.x, rect.min.y + INSET + picture.y), rect.max);
                ui.painter().text(
                    under.center(),
                    Align2::CENTER_CENTER,
                    option.label(),
                    FontId::proportional(15.0),
                    palette.text,
                );
                let badge = rect.right_top() + vec2(-BADGE_INSET, BADGE_INSET);
                check_badge(ui.painter(), palette, badge, lit);
                selected_edge(ui.painter(), palette, rect, Role::DashboardCard, lit);
            });
        });
        if response.clicked() && !chosen {
            chrome.settings.layout = option;
            actions.push(UiAction::SettingsChanged);
        }
    }
}

/// The accent line round a chosen piece of glass.
fn selected_edge(painter: &egui::Painter, palette: &Palette, rect: Rect, role: Role, lit: f32) {
    if lit > 0.0 {
        painter.rect_stroke(
            rect.shrink(1.0),
            CornerRadius::same(role.radius()),
            Stroke::new(2.0, palette.accent.gamma_multiply(lit)),
            egui::StrokeKind::Inside,
        );
    }
}

/// Where each search engine is.
fn engine_host(engine: SearchEngine) -> &'static str {
    match engine {
        SearchEngine::DuckDuckGo => "duckduckgo.com",
        SearchEngine::Google => "google.com",
        SearchEngine::Bing => "bing.com",
        SearchEngine::Startpage => "startpage.com",
    }
}

/// Where searches go: the field as it will be, with something being typed into
/// it, and the engines under it.
fn search(ui: &mut Ui, chrome: &mut ChromeContext, actions: &mut Vec<UiAction>, view: &View) {
    const GAP: f32 = 14.0;
    let palette = &view.palette;
    heading(ui, view, tr("setup-choose-a-search-engine"));
    let room = ui.available_width();
    let (field, _) = ui.allocate_exact_size(vec2(room.min(600.0), 58.0), Sense::hover());
    staged(ui, 2, view.motion, |ui| {
        search_demonstration(ui, field, chrome.settings.search_engine, view);
    });
    ui.add_space(if view.short { 16.0 } else { 26.0 });

    let count = SearchEngine::ALL.len();
    let columns = if room >= 4.0 * 132.0 + 3.0 * GAP {
        count
    } else {
        2
    };
    let width = ((room - GAP * (columns - 1) as f32) / columns as f32).min(168.0);
    let card = vec2(width, if view.short { 92.0 } else { 122.0 });
    let mut order = 3;
    for chunk in SearchEngine::ALL.chunks(columns) {
        let across = chunk.len() as f32 * width + (chunk.len() - 1) as f32 * GAP;
        let (row, _) = ui.allocate_exact_size(vec2(across, card.y), Sense::hover());
        for (column, &engine) in chunk.iter().enumerate() {
            let rect =
                Rect::from_min_size(row.min + vec2(column as f32 * (width + GAP), 0.0), card);
            let chosen = chrome.settings.search_engine == engine;
            let label = engine.label();
            let id = Id::unique("heion_setup_engine").with(label);
            let response = ui
                .interact(rect, id, Sense::click())
                .on_hover_cursor(CursorIcon::PointingHand);
            response.widget_info(|| {
                egui::WidgetInfo::selected(egui::Role::RadioButton, true, chosen, label)
            });
            staged(ui, order, view.motion, |ui| {
                let (lit, pointed) = lights(ui, &response, chosen, palette);
                let rect = rect.translate(vec2(0.0, -4.0 * pointed));
                halo_behind(ui.painter(), palette, rect, Tier::Tile, view.colour, lit);
                on_glass(ui, rect, palette, Role::DashboardCard, |ui| {
                    let painter = ui.painter();
                    let tall = rect.height();
                    let centre = pos2(rect.center().x, rect.min.y + tall * 0.38);
                    let size = tall * 0.33 * (1.0 + 0.08 * pointed);
                    let icon = Rect::from_center_size(centre, vec2(size, size));
                    engines::paint(painter, icon, engine, 1.0);
                    painter.text(
                        pos2(rect.center().x, rect.min.y + tall * 0.76),
                        Align2::CENTER_CENTER,
                        label,
                        FontId::proportional(14.5),
                        palette.text,
                    );
                    let badge = rect.right_top() + vec2(-BADGE_INSET, BADGE_INSET);
                    check_badge(painter, palette, badge, lit);
                    selected_edge(painter, palette, rect, Role::DashboardCard, lit);
                });
            });
            order += 1;
            if response.clicked() && !chosen {
                chrome.settings.search_engine = engine;
                actions.push(UiAction::SettingsChanged);
                if view.motion {
                    ripple(ui, chrome.settings.new_tab_background, field.center());
                }
            }
        }
        ui.add_space(GAP);
    }
}

/// A search being typed, over and over, and where it goes.
fn search_demonstration(ui: &mut Ui, field: Rect, engine: SearchEngine, view: &View) {
    const RATE: f64 = 13.0;
    const HOLD: f64 = 2.4;
    let palette = &view.palette;
    let words = tr("setup-search-example");
    let count = words.chars().count();
    let time = ui.input(|input| input.time);
    let typed = if view.motion {
        ui.ctx().request_repaint_after(Duration::from_millis(33));
        let whole = count as f64 / RATE + HOLD;
        ((time % whole) * RATE) as usize
    } else {
        count
    };
    let shown: String = words.chars().take(typed).collect();
    on_glass(ui, field, palette, Role::SearchPill, |ui| {
        let painter = ui.painter();
        let icon = Rect::from_center_size(field.left_center() + vec2(28.0, 0.0), vec2(20.0, 20.0));
        engines::paint(painter, icon, engine, 1.0);
        let host = engine_host(engine);
        let to = painter.layout_no_wrap(
            host.to_owned(),
            FontId::proportional(12.5),
            palette.text_muted,
        );
        let to_at = field.right_center() - vec2(24.0 + to.size().x, to.size().y * 0.5);
        let arrived = glass::ease_out(ui.ctx().animate_bool_with_time(
            Id::unique("heion_setup_engine_host").with(host),
            true,
            if view.motion { 0.35 } else { 0.0 },
        ));
        painter.galley_with_override_text_color(
            to_at + vec2(10.0 * (1.0 - arrived), 0.0),
            to,
            palette.text_muted.gamma_multiply(arrived),
        );
        let text = painter.layout_no_wrap(shown, FontId::proportional(16.0), palette.text);
        let at = field.left_center() + vec2(50.0, -text.size().y * 0.5);
        let end = at.x + text.size().x + 2.0;
        painter
            .with_clip_rect(field.with_max_x(to_at.x - 12.0))
            .galley(at, text, palette.text);
        if view.motion && (typed < count || (time * 1.8).fract() < 0.5) {
            painter.line_segment(
                [
                    pos2(end, field.center().y - 9.0),
                    pos2(end, field.center().y + 9.0),
                ],
                Stroke::new(1.5, view.colour),
            );
        }
        if view.motion {
            view.light.travelling(
                painter,
                field,
                palette.rounding(Tier::Hero, field),
                time as f32 / 6.0,
                0.9,
            );
        }
    });
}

/// What Heion cannot do yet, as four stars of one constellation.
fn limits(ui: &mut Ui, view: &View) {
    let palette = &view.palette;
    heading(ui, view, tr("setup-before-you-start"));
    let notes: [(Icon, &str); 3] = [
        (Icon::Play, tr("setup-streaming-compatibility")),
        (Icon::Extensions, tr("setup-no-extensions")),
        (Icon::Warning, tr("setup-some-sites-just-break")),
    ];
    const NODE: f32 = 21.0;
    let room = ui.available_width();
    let across = room >= 600.0;
    let width = room.min(if across { 780.0 } else { 420.0 });
    let column = width / notes.len() as f32;
    let words = if across { column - 26.0 } else { width - 66.0 };
    let align = if across {
        egui::Align::Center
    } else {
        egui::Align::Min
    };
    let written: Vec<_> = notes
        .iter()
        .map(|(_, note)| {
            let font = FontId::proportional(15.0);
            let mut job =
                egui::text::LayoutJob::simple((*note).to_owned(), font, palette.text, words);
            job.halign = align;
            ui.painter().layout_job(job)
        })
        .collect();
    let tall = |index: usize| written[index].size().y;
    // Where each star is, from the corner of the board.
    let mut stars = [Vec2::ZERO; 3];
    let mut height = 0.0_f32;
    if across {
        for (index, down) in [26.0, 0.0, 26.0].into_iter().enumerate() {
            stars[index] = vec2(column * (index as f32 + 0.5), NODE + 8.0 + down);
            height = height.max(stars[index].y + NODE + 14.0 + tall(index));
        }
    } else {
        for (index, star) in stars.iter_mut().enumerate() {
            *star = vec2(NODE + 8.0, height + NODE + 2.0);
            height += tall(index).max(2.0 * NODE) + 16.0;
        }
    }
    let (board, _) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
    let at = |index: usize| board.min + stars[index];

    // The lines between them, each drawn as the next star comes out, with a
    // light going along the whole of it.
    let time = ui.input(|input| input.time) as f32;
    let light = (time * 0.42).rem_euclid(notes.len() as f32 + 0.8);
    for index in 0..notes.len() - 1 {
        let drawn = reveal(ui, 3 + index, view.motion);
        let (from, to) = (at(index), at(index + 1));
        let along = (to - from).normalized();
        let from = from + along * (NODE + 7.0);
        let to = to - along * (NODE + 7.0);
        let end = from.lerp(to, drawn);
        ui.painter().line_segment(
            [from, end],
            Stroke::new(1.0, palette.text.gamma_multiply(0.28)),
        );
        let t = light - index as f32;
        if view.motion && (0.0..1.0).contains(&t) && drawn >= 1.0 {
            let glint = from.lerp(to, t);
            radial(ui.painter(), glint, 9.0, view.colour.gamma_multiply(0.7));
            ui.painter().circle_filled(glint, 1.6, palette.text);
        }
    }
    for (index, ((icon, words), note)) in notes.iter().zip(written).enumerate() {
        let star = at(index);
        let whole = if across {
            Rect::from_min_size(
                pos2(star.x - column * 0.5, star.y - NODE),
                vec2(column, board.max.y - star.y + NODE),
            )
        } else {
            Rect::from_min_size(pos2(board.min.x, star.y - NODE), vec2(width, 2.0 * NODE))
        };
        let id = Id::unique("heion_setup_note").with(index);
        let response = ui.interact(whole, id, Sense::hover());
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, *words));
        let pointed = glass::ease_out(ui.ctx().animate_bool_with_time(
            id,
            response.hovered(),
            if view.motion { 0.18 } else { 0.0 },
        ));
        staged(ui, 2 + index, view.motion, |ui| {
            let painter = ui.painter();
            let breath = if view.motion {
                0.5 + 0.5 * (time * 1.2 + index as f32 * 1.7).sin()
            } else {
                0.5
            };
            let glow = view
                .colour
                .gamma_multiply(0.20 + 0.10 * breath + 0.35 * pointed);
            radial(painter, star, NODE * 2.3, glow);
            painter.circle(
                star,
                NODE + 2.0 * pointed,
                theme::mix(palette.bg, view.colour, 0.16 + 0.24 * pointed),
                Stroke::new(1.0, theme::mix(view.colour, palette.text, 0.3 * pointed)),
            );
            icons::draw_icon(
                painter,
                Rect::from_center_size(star, Vec2::splat(18.0)),
                *icon,
                theme::mix(palette.text_muted, palette.text, pointed),
            );
            let at = if across {
                star + vec2(0.0, NODE + 14.0)
            } else {
                star + vec2(NODE + 18.0, -note.size().y * 0.5)
            };
            painter.galley(at, note, palette.text);
        });
    }
}

fn ready(ui: &mut Ui, chrome: &ChromeContext, view: &View) {
    let palette = &view.palette;
    let name = space_called(chrome);
    // Over the planet and the fjord the sun is the flourish. Anywhere else
    // there is a tick, which draws itself, and a burst of the Space's colour.
    let sunrise = matches!(
        chrome.settings.new_tab_background.scene(),
        Some(Scene::Fjord | Scene::Horizon)
    );
    if !sunrise && !view.short {
        let (mark, _) = ui.allocate_exact_size(vec2(96.0, 96.0), Sense::hover());
        done(ui, mark.center(), view);
        ui.add_space(14.0);
    }
    let size = (ui.available_width() * 0.075).clamp(32.0, if view.short { 44.0 } else { 68.0 });
    let weight = if palette.dark { 150.0 } else { 260.0 };
    staged(ui, 2, view.motion, |ui| {
        let words = crate::l10n::message("setup-space-ready", [("name", name.into())]);
        ui.label(hero::set_thin(&words, size, weight, palette.text));
    });
    ui.add_space(14.0);
    staged(ui, 4, view.motion, |ui| {
        paragraph(
            ui,
            tr("setup-change-layout-and-accent"),
            14.5,
            520.0,
            palette.text_muted,
        );
    });
    ui.add_space(if view.short { 16.0 } else { 26.0 });
    summary(ui, chrome, view);
}

/// The first Space's name, or what it is called without one.
fn space_called<'a>(chrome: &'a ChromeContext) -> &'a str {
    let name = chrome.settings.first_space.trim();
    if name.is_empty() {
        tr("common-home")
    } else {
        name
    }
}

/// A ring that draws itself round while the arrow that brought the reader here
/// turns into a tick.
fn done(ui: &Ui, centre: Pos2, view: &View) {
    let (palette, colour) = (&view.palette, view.colour);
    let elapsed = if view.motion {
        let ctx = ui.ctx();
        let (arrived, _) = arrival(ctx, target(ctx));
        let elapsed = (ctx.input(|input| input.time) - arrived) as f32;
        if elapsed < BURST {
            ctx.request_repaint();
        }
        elapsed
    } else {
        BURST
    };
    let ring = glass::ease_out((elapsed / 0.55).clamp(0.0, 1.0));
    let tick = glass::ease_out(((elapsed - 0.3) / 0.45).clamp(0.0, 1.0));
    burst(ui.painter(), centre, colour, palette.accent, elapsed);
    halo(
        ui.painter(),
        Rect::from_center_size(centre, vec2(56.0, 56.0)),
        28.0,
        colour,
        ring,
    );
    ui.painter()
        .circle_filled(centre, 34.0, theme::mix(palette.bg, colour, 0.35 * ring));
    let arc: Vec<Pos2> = (0..=64)
        .map(|segment| {
            let turn = segment as f32 / 64.0 * std::f32::consts::TAU * ring;
            let angle = turn - std::f32::consts::FRAC_PI_2;
            centre + vec2(angle.cos(), angle.sin()) * 38.0
        })
        .collect();
    ui.painter()
        .add(egui::Shape::line(arc, Stroke::new(3.0, colour)));
    morphicons::draw(
        ui.painter(),
        Rect::from_center_size(centre, vec2(40.0, 40.0)),
        &morphicons::ONWARD,
        &morphicons::DONE,
        tick,
        palette.text,
    );
}

/// How long the Ready step's burst lasts.
const BURST: f32 = 1.1;

/// Sparks going out from `centre` and fading, `elapsed` seconds in. Drawn
/// from the time alone, so there is nothing to keep between frames.
fn burst(painter: &egui::Painter, centre: Pos2, colour: Color32, accent: Color32, elapsed: f32) {
    const SPARKS: usize = 22;
    let t = elapsed / BURST;
    if !(0.0..1.0).contains(&t) {
        return;
    }
    let out = glass::ease_out(t);
    for spark in 0..SPARKS {
        // A fixed scatter, so every arrival looks the same and none look
        // regular.
        let jitter = ((spark as f32 * 12.9898).sin() * 43_758.547).fract().abs();
        let angle = spark as f32 / SPARKS as f32 * std::f32::consts::TAU + jitter * 0.4;
        let reach = 46.0 + 70.0 * jitter;
        let at = centre + vec2(angle.cos(), angle.sin()) * (40.0 + reach * out);
        let ink = if spark % 3 == 0 { accent } else { colour };
        painter.circle_filled(
            at,
            (2.8 - 1.2 * jitter) * (1.0 - t),
            ink.gamma_multiply(1.0 - t),
        );
    }
}

/// What was chosen, as chips that each go back to the step that chose it.
fn summary(ui: &mut Ui, chrome: &ChromeContext, view: &View) {
    const GAP: f32 = 10.0;
    const HIGH: f32 = 36.0;
    let palette = &view.palette;
    let mut chips: Vec<(Mark, &str, Step)> = Vec::new();
    chips.push((Icon::Folder.into(), space_called(chrome), Step::Space));
    let base = chrome.settings.appearance.base;
    chips.push((Icon::Stack.into(), tr(base.name()), Step::Base));
    chips.push((
        Icon::Mountains.into(),
        chrome.settings.new_tab_background.label(),
        Step::Backdrop,
    ));
    chips.push((
        Icon::Sidebar.into(),
        chrome.settings.layout.label(),
        Step::Layout,
    ));
    chips.push((
        Mark::Engine(chrome.settings.search_engine),
        chrome.settings.search_engine.label(),
        Step::Search,
    ));

    let font = FontId::proportional(13.0);
    let sized: Vec<_> = chips
        .into_iter()
        .map(|chip| {
            let text = ui
                .painter()
                .layout_no_wrap(chip.1.to_owned(), font.clone(), palette.text);
            let width = (text.size().x + 54.0).min(220.0);
            (chip, text, width)
        })
        .collect();
    // As many to a line as fit.
    let room = ui.available_width();
    let mut lines: Vec<Vec<_>> = vec![Vec::new()];
    let mut used = 0.0;
    for chip in sized {
        if used > 0.0 && used + GAP + chip.2 > room {
            lines.push(Vec::new());
            used = 0.0;
        }
        used += chip.2 + if used > 0.0 { GAP } else { 0.0 };
        if let Some(line) = lines.last_mut() {
            line.push(chip);
        }
    }
    let mut order = 5;
    for line in lines {
        let total = line.iter().map(|(_, _, width)| width).sum::<f32>()
            + GAP * line.len().saturating_sub(1) as f32;
        let (row, _) = ui.allocate_exact_size(vec2(total, HIGH), Sense::hover());
        let mut x = row.min.x;
        for ((mark, label, step), text, width) in line {
            let rect = Rect::from_min_size(pos2(x, row.min.y), vec2(width, HIGH));
            x += width + GAP;
            let id = Id::unique("heion_setup_chip").with(step.index());
            let response = ui
                .interact(rect, id, Sense::click())
                .on_hover_cursor(CursorIcon::PointingHand);
            response.widget_info(|| {
                egui::WidgetInfo::labeled(egui::accesskit::Role::Button, true, label)
            });
            staged(ui, order, view.motion, |ui| {
                let (_, pointed) = lights(ui, &response, false, palette);
                let rect = rect.translate(vec2(0.0, -2.0 * pointed));
                on_glass(ui, rect, palette, Role::Pill, |ui| {
                    let slot = pos2(rect.min.x + 21.0, rect.center().y);
                    mark.paint(
                        ui.painter(),
                        Rect::from_center_size(slot, vec2(15.0, 15.0)),
                        if step == Step::Space {
                            view.colour
                        } else {
                            theme::mix(palette.text_muted, palette.text, pointed)
                        },
                    );
                    let at = pos2(rect.min.x + 36.0, rect.center().y - text.size().y * 0.5);
                    ui.painter()
                        .with_clip_rect(rect.shrink2(vec2(14.0, 0.0)))
                        .galley(at, text, palette.text);
                });
            });
            order += 1;
            if response.clicked() {
                go(&ui.ctx().clone(), step.index());
            }
        }
        ui.add_space(GAP);
    }
}

/// A button along the top.
fn text_button(ui: &Ui, right: Pos2, label: &str, id: &str, palette: &Palette) -> bool {
    let text =
        ui.painter()
            .layout_no_wrap(label.to_owned(), FontId::proportional(13.0), palette.text);
    let size = vec2(text.size().x + 28.0, 30.0);
    let rect = Rect::from_min_size(pos2(right.x - size.x, right.y - 15.0), size);
    let response = ui
        .interact(rect, Id::unique(id), Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand);
    let (_, raised) = lights(ui, &response, false, palette);
    crate::widgets::paint_control(
        ui,
        rect,
        palette.rounding(Tier::Pill, rect),
        palette,
        1.6 * raised,
        0.0,
    );
    ui.painter()
        .galley(rect.center() - text.size() * 0.5, text, palette.text);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::accesskit::Role::Button, true, label));
    response.clicked()
}

/// The app's name, and the way out of here.
fn header(
    ui: &mut Ui,
    chrome: &mut ChromeContext,
    actions: &mut Vec<UiAction>,
    window: Rect,
    now: u8,
    view: &View,
) {
    let palette = &view.palette;
    // Beside the window's own buttons, whichever side they are on.
    let (left, y) = chrome
        .window_controls
        .map_or((window.min.x + MARGIN, window.min.y + 30.0), |controls| {
            (controls.right() + 20.0, controls.center().y)
        });
    let icon = Rect::from_center_size(pos2(left + 9.0, y), vec2(18.0, 18.0));
    super::paint_application_icon(ui, icon, palette.dark);
    let mut name = hero::set_thin(heion_core::APP_NAME, 13.0, 500.0, palette.text);
    name.sections[0].format.extra_letter_spacing = 1.6;
    let name = ui.painter().layout_job(name);
    ui.painter().galley(
        pos2(icon.max.x + 9.0, y - name.size().y * 0.5),
        name,
        palette.text,
    );
    let (right, y) = chrome
        .end_window_controls
        .map_or((window.max.x - MARGIN, y), |controls| {
            (controls.left() - 20.0, controls.center().y)
        });
    if Step::at(now) == Step::Ready {
        let label = tr("setup-start-over");
        if text_button(ui, pos2(right, y), label, "heion_setup_over", palette) {
            go(&ui.ctx().clone(), 0);
        }
    } else if text_button(
        ui,
        pos2(right, y),
        tr("setup-skip"),
        "heion_setup_skip",
        palette,
    ) {
        finish(chrome, actions);
    }
}

/// One light for each step along an arc like the planet's, those behind lit,
/// and each a way back to its step.
fn progress(ui: &Ui, window: Rect, at: f32, now: u8, view: &View) {
    let palette = &view.palette;
    let last = f32::from(STEPS - 1);
    let half = ((window.width() - 96.0) * 0.5).min(290.0);
    let level = window.max.y - if view.short { 30.0 } else { 40.0 };
    let place = |step: f32| {
        let t = step / last * 2.0 - 1.0;
        pos2(window.center().x + t * half, level - 11.0 * (1.0 - t * t))
    };
    let arc = |from: f32, to: f32, ink: Color32, width: f32| {
        let count = (((to - from) / last * 48.0).ceil() as usize).max(1);
        let line = (0..=count)
            .map(|part| place(from + (to - from) * part as f32 / count as f32))
            .collect();
        ui.painter()
            .add(egui::Shape::line(line, Stroke::new(width, ink)));
    };
    // The foot of a scene can be about as light as the colour. It is drawn
    // towards the ink, to keep the steps behind clearer than those ahead.
    let done = theme::mix(
        view.colour,
        palette.text,
        if palette.dark { 0.3 } else { 0.5 },
    );
    // At night a picture can be bright down there, mist or water, and lights
    // are lost on it without a dark edge. On a dark one the edge is not seen.
    let edge = palette.dark.then(|| Color32::from_black_alpha(107));
    if let Some(edge) = edge {
        arc(0.0, last, edge.gamma_multiply(0.6), 4.0);
    }
    let ahead = if palette.dark { 0.34 } else { 0.20 };
    arc(0.0, last, palette.text.gamma_multiply(ahead), 1.5);
    if at > 0.0 {
        arc(0.0, at, done.gamma_multiply(0.9), 1.5);
    }
    radial(
        ui.painter(),
        place(at),
        17.0,
        view.colour.gamma_multiply(0.75),
    );
    for index in 0..STEPS {
        let centre = place(f32::from(index));
        let label = Step::at(index).label();
        let response = ui
            .interact(
                Rect::from_center_size(centre, vec2(34.0, 34.0)),
                Id::unique("heion_setup_segment").with(index),
                Sense::click(),
            )
            .on_hover_cursor(CursorIcon::PointingHand);
        let near = (1.0 - (f32::from(index) - at).abs()).clamp(0.0, 1.0);
        let pointed = ui.ctx().animate_bool_with_time(
            response.id,
            response.hovered() || response.has_focus(),
            palette.material.animation.min(0.12),
        );
        let ink = if f32::from(index) <= at + 0.01 {
            theme::mix(done, palette.text, near)
        } else {
            let faint = if palette.dark { 0.66 } else { 0.72 };
            theme::mix(palette.bg, palette.text, faint + (1.0 - faint) * pointed)
        };
        let radius = 3.2 + 1.8 * near + 1.2 * pointed;
        if let Some(edge) = edge {
            ui.painter().circle_filled(centre, radius + 1.4, edge);
        }
        ui.painter().circle_filled(centre, radius, ink);
        // A step is named while it is pointed at.
        if pointed > 0.0 {
            let name = ui.painter().layout_no_wrap(
                label.to_owned(),
                FontId::proportional(11.5),
                palette.text.gamma_multiply(pointed),
            );
            let room = Rect::from_center_size(centre + vec2(0.0, 17.0), name.size());
            if let Some(edge) = edge {
                let shade = egui::Shadow {
                    offset: [0, 0],
                    blur: 12,
                    spread: 2,
                    color: edge.gamma_multiply(pointed),
                };
                ui.painter().add(shade.as_shape(room, 6));
            }
            ui.painter().galley(room.min, name, palette.text);
        }
        response.widget_info(|| {
            egui::WidgetInfo::selected(egui::Role::Button, true, index == now, label)
        });
        if response.clicked() {
            go(&ui.ctx().clone(), index);
        }
    }
}

/// The way forward in the middle and Back beside it.
fn footer(
    ui: &mut Ui,
    chrome: &mut ChromeContext,
    actions: &mut Vec<UiAction>,
    window: Rect,
    dock: f32,
    now: u8,
    view: &View,
) {
    const BACK: f32 = 46.0;
    let palette = &view.palette;
    let step = Step::at(now);
    let y = window.max.y - dock + if view.short { 24.0 } else { 32.0 };
    let label = match step {
        Step::Welcome => tr("setup-set-it-up"),
        Step::Ready => tr("setup-start-browsing"),
        Step::Limits => tr("setup-finish"),
        _ => tr("setup-next"),
    };
    // The arrow on the way forward becomes a tick for the last of it.
    let ending = glass::ease_out(ui.ctx().animate_bool_with_time(
        Id::unique("heion_setup_ending"),
        now + 2 >= STEPS,
        palette.material.animation.max(0.0) * 1.4,
    ));
    let (forward, pressed) = primary_pill(ui, pos2(window.center().x, y), label, ending, view);
    if pressed {
        advance(&ui.ctx().clone(), chrome, actions, now);
    }

    let there = ui.ctx().animate_bool_with_time(
        Id::unique("heion_setup_back_there"),
        now > 0,
        palette.material.animation,
    );
    if there > 0.0 {
        let label = tr("common-back");
        let centre = pos2(forward.min.x - 14.0 - BACK * 0.5, y);
        let rect = Rect::from_center_size(centre, Vec2::splat(BACK));
        let response = ui
            .interact(rect, Id::unique("heion_setup_back"), Sense::click())
            .on_hover_cursor(CursorIcon::PointingHand)
            .on_hover_text(label);
        response.widget_info(|| {
            egui::WidgetInfo::labeled(egui::accesskit::Role::Button, now > 0, label)
        });
        let (_, pointed) = lights(ui, &response, false, palette);
        ui.scope(|ui| {
            ui.multiply_opacity(there);
            on_glass(ui, rect, palette, Role::Pill, |ui| {
                icons::draw_icon(
                    ui.painter(),
                    Rect::from_center_size(centre - vec2(2.0 * pointed, 0.0), vec2(17.0, 17.0)),
                    Icon::Back,
                    theme::mix(palette.text_muted, palette.text, pointed),
                );
            });
        });
        if response.clicked() && now > 0 {
            go(&ui.ctx().clone(), now - 1);
        }
    }
}

fn advance(ctx: &egui::Context, chrome: &mut ChromeContext, actions: &mut Vec<UiAction>, now: u8) {
    if now + 1 < STEPS {
        go(ctx, now + 1);
    } else if !moved_just_now(ctx) {
        // The press that arrived here, seen again on the last step's button,
        // is not a second press.
        finish(chrome, actions);
    }
}

/// Return goes forward and Escape back, as in any macOS assistant; the
/// arrow keys move too, unless a field is taking the keys.
fn keyboard(ctx: &egui::Context, chrome: &mut ChromeContext, actions: &mut Vec<UiAction>, now: u8) {
    let typing = ctx.egui_wants_keyboard_input();
    let (enter, escape, left, right) = ctx.input(|input| {
        (
            input.key_pressed(Key::Enter),
            input.key_pressed(Key::Escape),
            input.key_pressed(Key::ArrowLeft),
            input.key_pressed(Key::ArrowRight),
        )
    });
    if enter {
        advance(ctx, chrome, actions, now);
    } else if (escape || (left && !typing)) && now > 0 {
        go(ctx, now - 1);
    } else if right && !typing && now + 1 < STEPS {
        go(ctx, now + 1);
    }
}

/// How far a card's check sits in from its corner, to its centre: the same
/// from the side and from the bottom, so it sits square in the corner.
const BADGE_INSET: f32 = 16.0;

/// A tick in an accent disc, growing in from nothing as `lit` rises, so a
/// choice is marked by a shape as well as by colour.
fn check_badge(painter: &egui::Painter, palette: &Palette, centre: Pos2, lit: f32) {
    if lit <= 0.0 {
        return;
    }
    // A little past full size on the way in, then settling.
    let pop = lit + 0.18 * (lit * std::f32::consts::PI).sin();
    let radius = 9.0 * pop;
    painter.circle_filled(centre, radius, palette.accent);
    let ink = palette.ink_on(palette.accent).0;
    icons::draw_icon(
        painter,
        Rect::from_center_size(centre, egui::Vec2::splat(radius * 1.1)),
        Icon::Check,
        ink.gamma_multiply(lit),
    );
}

/// A disc fading from `colour` at its centre to nothing at its edge.
fn radial(painter: &egui::Painter, centre: Pos2, radius: f32, colour: Color32) {
    const SEGMENTS: u32 = 64;
    const RINGS: [(f32, f32); 4] = [(0.0, 1.0), (0.35, 0.72), (0.7, 0.28), (1.0, 0.0)];
    let mut mesh = egui::Mesh::default();
    mesh.colored_vertex(centre, colour);
    for &(at, alpha) in &RINGS[1..] {
        for segment in 0..SEGMENTS {
            let angle = segment as f32 / SEGMENTS as f32 * std::f32::consts::TAU;
            mesh.colored_vertex(
                centre + vec2(angle.cos(), angle.sin()) * radius * at,
                colour.gamma_multiply(alpha),
            );
        }
    }
    for segment in 0..SEGMENTS {
        let next = (segment + 1) % SEGMENTS;
        mesh.add_triangle(0, 1 + segment, 1 + next);
    }
    for ring in 0..RINGS.len() as u32 - 2 {
        let inner = 1 + ring * SEGMENTS;
        let outer = inner + SEGMENTS;
        for segment in 0..SEGMENTS {
            let next = (segment + 1) % SEGMENTS;
            mesh.add_triangle(inner + segment, outer + segment, outer + next);
            mesh.add_triangle(inner + segment, outer + next, inner + next);
        }
    }
    painter.add(mesh);
}

/// How round the corners of a sketched window this wide are: this system's
/// window's, as small as the rest of it.
pub(super) fn sketch_radius(palette: &Palette, width: f32) -> f32 {
    f32::from(palette.radius(Tier::Window)) * 0.6 * width / SKETCH
}

/// The width a window is sketched at. Any other is scaled from there.
const SKETCH: f32 = 182.0;

/// Sketch the layout as a small window, with the chosen backdrop in it.
///
/// `acting`, from 0 to 1, plays the layout's one move: another tab chosen in
/// the sidebar, or the full page's controls sliding in from the edge.
///
/// Shared by first run and by Settings, which draws it in other colours too.
pub(super) fn layout_sketch(
    painter: &egui::Painter,
    palette: &Palette,
    rect: Rect,
    option: Layout,
    acting: f32,
    // What the page's own words are written in.
    words: Color32,
    page_of: impl Fn(&egui::Painter, Rect, CornerRadius),
) {
    let k = rect.width() / SKETCH;
    let vec2 = |x: f32, y: f32| vec2(x * k, y * k);
    let small = |tier: Tier| f32::from(palette.radius(tier)) * 0.6 * k;
    let radius = CornerRadius::same(sketch_radius(palette, rect.width()) as u8);
    let window = palette.bg;
    let ink = palette.text_muted.gamma_multiply(0.35);
    let bar = |rect: Rect, color: Color32| {
        painter.rect_filled(rect, palette.corner(Tier::Hairline), color)
    };
    painter.rect_filled(rect, radius, window);

    // A miniature window: three dots, then the page with a heading and a few
    // lines of text, so both options read as a browser rather than a shape.
    let dots = rect.min + vec2(8.0, 8.0);
    for (index, color) in [
        Color32::from_rgb(0xff, 0x5f, 0x57),
        Color32::from_rgb(0xfe, 0xbc, 0x2e),
        Color32::from_rgb(0x28, 0xc8, 0x40),
    ]
    .into_iter()
    .enumerate()
    {
        painter.circle_filled(
            dots + vec2(index as f32 * 6.0, 0.0),
            2.0 * k,
            color.gamma_multiply(0.85),
        );
    }
    let page = match option {
        Layout::Sidebar => {
            let column = Rect::from_min_max(
                pos2(rect.min.x + 6.0 * k, rect.min.y + 16.0 * k),
                pos2(rect.min.x + 50.0 * k, rect.max.y - 6.0 * k),
            );
            let tab = |row: f32| {
                Rect::from_min_size(
                    pos2(column.min.x, column.min.y + row * 11.0 * k),
                    egui::vec2(column.width(), 8.0 * k),
                )
            };
            for row in 0..4 {
                bar(tab(row as f32), ink);
            }
            // The selection slides to the next tab rather than jumping.
            bar(tab(acting * 2.0), palette.accent.gamma_multiply(0.7));
            Rect::from_min_max(
                pos2(column.max.x + 6.0 * k, rect.min.y + 6.0 * k),
                rect.max - vec2(6.0, 6.0),
            )
        },
        Layout::FullPage => {
            // The edge that reveals the controls when the pointer reaches it.
            painter.rect_filled(
                Rect::from_min_size(
                    rect.min + vec2(2.0, 22.0),
                    egui::vec2(2.5 * k, rect.height() - 34.0 * k),
                ),
                palette.corner(Tier::Hairline),
                palette.accent,
            );
            Rect::from_min_max(rect.min + vec2(10.0, 16.0), rect.max - vec2(6.0, 6.0))
        },
    };
    page_of(
        painter,
        page,
        CornerRadius::same((small(Tier::Window) * 0.5) as u8),
    );
    start_page_sketch(painter, palette, page.center(), k, words);
    if option == Layout::FullPage && acting > 0.0 {
        // The controls, floating over the page from the edge.
        let width = 46.0 * k;
        let panel = Rect::from_min_size(
            pos2(
                rect.min.x + 4.0 * k - (width + 4.0 * k) * (1.0 - acting),
                rect.min.y + 16.0 * k,
            ),
            egui::vec2(width, rect.height() - 22.0 * k),
        );
        let painter = painter.with_clip_rect(rect);
        painter.add(glass::shadow(
            panel,
            small(Tier::Control),
            Color32::BLACK.gamma_multiply(0.25 * acting),
            8.0,
            glass::Inner::Under,
        ));
        painter.rect_filled(
            panel,
            small(Tier::Control),
            theme::mix(palette.bg, palette.text, 0.06),
        );
        for row in 0..3 {
            painter.rect_filled(
                Rect::from_min_size(
                    pos2(
                        panel.min.x + 5.0 * k,
                        panel.min.y + (6.0 + row as f32 * 10.0) * k,
                    ),
                    egui::vec2(width - 10.0 * k, 6.0 * k),
                ),
                palette.corner(Tier::Hairline),
                if row == 0 {
                    palette.accent.gamma_multiply(0.7)
                } else {
                    ink
                },
            );
        }
    }
}

/// The start page's time about `middle`, and the field under it.
pub(super) fn start_page_sketch(
    painter: &egui::Painter,
    palette: &Palette,
    middle: Pos2,
    k: f32,
    words: Color32,
) {
    let light = words.gamma_multiply(0.82);
    // Thin as the page's own once it is large enough to be read so.
    let weight = if k > 2.0 { 250.0 } else { 400.0 };
    let time = crate::newtab_hero::thin(painter, "10:09", 13.0 * k, weight, light);
    painter.galley(
        middle - time.size() * 0.5 - vec2(0.0, 13.0 * k),
        time,
        light,
    );
    let field = Rect::from_center_size(middle + vec2(0.0, 4.0 * k), vec2(58.0, 7.0) * k);
    // An eighth of the real field's size.
    let radius = f32::from(palette.radius(Tier::Hero)) / 8.0 * k;
    pane_sketch(painter, palette, field, radius, words, 1.0);
}

/// The glass of the start page's field and cards, `there` as far as they are:
/// white by day and a little light by night.
pub(super) fn pane_sketch(
    painter: &egui::Painter,
    palette: &Palette,
    rect: Rect,
    radius: f32,
    words: Color32,
    there: f32,
) {
    let glass = if palette.dark {
        words.gamma_multiply(0.24)
    } else {
        Color32::from_white_alpha(184)
    };
    painter.rect(
        rect,
        radius,
        glass.gamma_multiply(there),
        Stroke::new(1.0, words.gamma_multiply(0.16 * there)),
        egui::StrokeKind::Inside,
    );
}

/// The way forward, in the accent colour, like a default button in AppKit,
/// centred on `centre`. Returns where it is and whether it was pressed.
///
/// It carries an arrow after its label that turns into a tick as `ending`
/// goes from 0 to 1, and leans forward under the pointer.
fn primary_pill(ui: &Ui, centre: Pos2, label: &str, ending: f32, view: &View) -> (Rect, bool) {
    const GLYPH: f32 = 16.0;
    const HIGH: f32 = 46.0;
    let palette = &view.palette;
    let font = FontId::proportional(14.5);
    let text = ui
        .painter()
        .layout_no_wrap(label.to_owned(), font, Color32::PLACEHOLDER);
    let content = text.size().x + 8.0 + GLYPH;
    // The width follows the words, so changing them does not make it jump.
    let width = ui.ctx().animate_value_with_time(
        Id::unique("heion_setup_forward_width"),
        (content + 52.0).max(132.0),
        if view.motion { 0.22 } else { 0.0 },
    );
    let rect = Rect::from_center_size(centre, vec2(width, HIGH));
    let response = ui
        .interact(rect, Id::unique("heion_setup_forward"), Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::accesskit::Role::Button, true, label));
    let lift = ui.ctx().animate_bool_with_time(
        response.id.with("hover"),
        response.hovered(),
        palette.material.animation.min(0.12),
    );
    let pressed = response.is_pointer_button_down_on();
    let round = palette.rounding(Tier::Pill, rect);
    halo(ui.painter(), rect, round, view.colour, 0.7 + 0.5 * lift);
    let raised = if pressed { -0.6 } else { lift };
    crate::widgets::paint_control(ui, rect, round, palette, raised, 1.0);
    if response.has_focus() {
        ui.painter().rect_stroke(
            rect.expand(3.0),
            round + 3.0,
            Stroke::new(2.0, palette.text.gamma_multiply(0.7)),
            egui::StrokeKind::Outside,
        );
    }
    let ink = crate::widgets::control_ink(palette, 1.0);
    let left = rect.center().x - content * 0.5;
    let after = left + text.size().x + 8.0 + 2.5 * lift * (1.0 - ending);
    let glyph = Rect::from_min_size(
        pos2(after, rect.center().y - GLYPH * 0.5),
        vec2(GLYPH, GLYPH),
    );
    ui.painter().galley_with_override_text_color(
        pos2(left, rect.center().y - text.size().y * 0.5),
        text,
        ink,
    );
    morphicons::draw(
        ui.painter(),
        glyph,
        &morphicons::ONWARD,
        &morphicons::DONE,
        ending,
        ink,
    );
    (rect, response.clicked())
}

/// Done. The one field that is not a preference: it is how the browser knows
/// not to ask again.
fn finish(chrome: &mut ChromeContext, actions: &mut Vec<UiAction>) {
    chrome.settings.seen_setup = true;
    let name = chrome.settings.first_space.trim().to_owned();
    chrome.settings.first_space = if name.is_empty() {
        tr("common-home").to_owned()
    } else {
        name
    };
    if let Some(first) = chrome.browser.workspaces.first_mut() {
        first.name = chrome.settings.first_space.clone();
    }
    actions.push(UiAction::SettingsChanged);
}
