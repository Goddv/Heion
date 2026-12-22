//! First run.
//!
//! The window is the stage. Behind everything is the background new tabs will
//! open on, moving: with the one the browser comes with, a planet seen from
//! orbit, which comes nearer the camera's view with every step until the sun
//! rises over it on the last. Choosing a colour changes the light; choosing
//! another background brings that one up in its place, and the rest of setup
//! happens in front of it.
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
use crate::glass::{self, Glass};
use crate::icons::{self, Icon};
use crate::morphicons;
use crate::newtab;
use crate::newtab_hero as hero;
use crate::overlay_glass::Role;
use crate::scene::{self, Look, Scene};
use crate::settings::{Layout, NewTabBackground, SearchEngine};
use crate::theme::{self, Palette, Tier};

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
    let shown = |scene: Scene| {
        chosen.scene() == Some(scene) || (there < 1.0 && before.scene() == Some(scene))
    };
    // The clock is the new tab page's, so that page finds the sky as setup
    // left it.
    const SETUP: u64 = u64::MAX;
    let moment = if shown(Scene::Horizon) || shown(Scene::Wave) {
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

/// The palette for words on `background`. Some backgrounds are dark whatever
/// the theme is, and in front of those setup is dark as well.
fn palette_over(chrome: &ChromeContext, background: NewTabBackground) -> Palette {
    let palette = newtab::page_palette(chrome, background);
    let dark = background.animated() || background == NewTabBackground::CustomImage;
    if palette.dark || !dark {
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

/// The title and subtitle every question shares.
fn heading(ui: &mut Ui, view: &View, title: &str, sub: &str) {
    let palette = &view.palette;
    let size = (ui.available_width() * 0.052).clamp(27.0, if view.short { 32.0 } else { 44.0 });
    let weight = if palette.dark { 250.0 } else { 330.0 };
    staged(ui, 0, view.motion, |ui| {
        ui.label(hero::set_thin(title, size, weight, palette.text));
    });
    ui.add_space(if view.short { 6.0 } else { 12.0 });
    staged(ui, 1, view.motion, |ui| {
        paragraph(ui, sub, 14.5, 560.0, palette.text_muted);
    });
    ui.add_space(if view.short { 16.0 } else { 32.0 });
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
    let surface = newtab::glass_surface_at(ui, rect, palette, role, 1.0).fade(there);
    let mut on = ui.new_child(egui::UiBuilder::new().max_rect(rect));
    if surface.is_native() {
        // The system fades the glass and what is on it as one.
        on.set_opacity(1.0);
    }
    let result = add(&mut on);
    surface.finish(ui, rect, role);
    result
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
    ui.add_space(if view.short { 8.0 } else { 20.0 });
    staged(ui, 7, motion, |ui| {
        paragraph(
            ui,
            tr("setup-welcome-description"),
            17.0,
            520.0,
            palette.text,
        );
    });
    if chrome.native_glass.window_backdrop && !view.short {
        ui.add_space(8.0);
        staged(ui, 9, motion, |ui| {
            let line = if cfg!(target_os = "windows") {
                tr("setup-system-glass-windows")
            } else {
                tr("setup-system-glass")
            };
            paragraph(ui, line, 13.5, 520.0, palette.text_muted);
        });
    }
    ui.add_space(if view.short { 14.0 } else { 26.0 });
    staged(ui, 11, motion, |ui| {
        if palette.dark != chrome.palette.dark {
            *ui.visuals_mut() = egui::Visuals {
                override_text_color: Some(palette.text),
                ..egui::Visuals::dark()
            };
        }
        super::language_picker(ui, chrome.settings, actions);
    });
}

fn space(ui: &mut Ui, chrome: &mut ChromeContext, actions: &mut Vec<UiAction>, view: &View) {
    let palette = &view.palette;
    heading(
        ui,
        view,
        tr("setup-name-your-first-space"),
        tr("setup-spaces-description"),
    );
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
                if let Some(colour) = tone_picker(ui, palette, current, width, id, false) {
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
    ui.add_space(12.0);
    staged(ui, 4, view.motion, |ui| {
        paragraph(
            ui,
            tr("setup-spaces-color-note"),
            12.5,
            480.0,
            palette.text_muted,
        );
    });
}

/// The Space's name, written large, on a line of its colour.
fn space_name(ui: &mut Ui, chrome: &mut ChromeContext, actions: &mut Vec<UiAction>, view: &View) {
    let palette = &view.palette;
    let size = if view.short { 34.0 } else { 50.0 };
    let width = ui.available_width().min(560.0);
    let (field, _) = ui.allocate_exact_size(vec2(width, size * 1.5), Sense::hover());
    let weight = if palette.dark { 220.0 } else { 320.0 };
    let mut set = |ui: &Ui, text: &dyn egui::TextBuffer, _wrap: f32| {
        hero::thin(ui.painter(), text.as_str(), size, weight, palette.text)
    };
    let mut editor = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(field)
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
    );
    let id = Id::unique("heion_setup_space_name");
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
                palette.text.gamma_multiply(0.38),
            ))
            .char_limit(40)
            .desired_width(width),
    );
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
    // The line runs out from the middle while the name is being written.
    let lit = glass::ease_out(ui.ctx().animate_bool_with_time(
        id.with("line"),
        edit.has_focus(),
        if view.motion { 0.5 } else { 0.0 },
    ));
    let y = field.max.y - 2.0;
    let half = width * 0.5;
    let line = |reach: f32, thick: f32, ink: Color32| {
        const PARTS: usize = 24;
        let mut mesh = egui::Mesh::default();
        for part in 0..=PARTS {
            let t = part as f32 / PARTS as f32 * 2.0 - 1.0;
            let x = field.center().x + t * reach;
            let ink = ink.gamma_multiply(1.0 - t.abs().powi(3));
            mesh.colored_vertex(pos2(x, y - thick * 0.5), ink);
            mesh.colored_vertex(pos2(x, y + thick * 0.5), ink);
            if part > 0 {
                let at = part as u32 * 2;
                mesh.add_triangle(at - 2, at - 1, at);
                mesh.add_triangle(at - 1, at, at + 1);
            }
        }
        ui.painter().add(mesh);
    };
    line(half, 1.0, palette.text.gamma_multiply(0.35));
    if lit > 0.0 {
        line(half * lit, 9.0, view.colour.gamma_multiply(0.16));
        line(half * lit, 2.0, view.colour);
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

/// Make `colour` the first Space's and the browser's accent, and keep a
/// tinted ground in step with it.
fn choose_colour(chrome: &mut ChromeContext, actions: &mut Vec<UiAction>, colour: Color32) {
    let was = theme::Ground::tinted(chrome.palette.accent);
    chrome
        .browser
        .set_space_colour(0, Some([colour.r(), colour.g(), colour.b()]));
    chrome.settings.accent = theme::AccentColor::Custom(colour.r(), colour.g(), colour.b());
    if chrome.settings.appearance.ground == was {
        chrome.settings.appearance.ground = theme::Ground::tinted(colour);
    }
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
    tabs: bool,
) -> Option<Color32> {
    let palette = *palette;
    let mut picked = None;
    let found = theme::Tone::find(current);
    let tone = ui
        .ctx()
        .data(|data| data.get_temp::<theme::Tone>(tone_id))
        .or(found.map(|(tone, _)| tone))
        .unwrap_or_default();

    if tabs {
        // The same tab slider every other choice in Settings uses.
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
    } else {
        // The tone, as a segmented control whose thumb slides between them.
        let (track, _) = ui.allocate_exact_size(vec2(width, 30.0), Sense::hover());
        ui.painter().rect_filled(
            track,
            palette.corner(Tier::Pill),
            palette.text.gamma_multiply(0.06),
        );
        let third = track.width() / 3.0;
        let at = ui.ctx().animate_value_with_time(
            tone_id.with("thumb"),
            theme::Tone::ALL
                .iter()
                .position(|&each| each == tone)
                .unwrap_or(1) as f32,
            palette.material.animation,
        );
        let thumb = Rect::from_min_size(
            pos2(track.min.x + 2.0 + at * third, track.min.y + 2.0),
            vec2(third - 4.0, track.height() - 4.0),
        );
        glass::paint(
            ui.painter(),
            thumb,
            &palette,
            Glass::tier(Tier::Pill).strength(0.9),
        );
        for (index, each) in theme::Tone::ALL.into_iter().enumerate() {
            let segment = Rect::from_min_size(
                pos2(track.min.x + index as f32 * third, track.min.y),
                vec2(third, track.height()),
            );
            let response = ui
                .interact(segment, tone_id.with(index), Sense::click())
                .on_hover_cursor(CursorIcon::PointingHand);
            // A strip of the tone's own colours under its name, so the choice
            // shows what it means.
            let sample = each.colours();
            for (dot, colour) in sample.iter().step_by(3).enumerate() {
                ui.painter().circle_filled(
                    pos2(segment.min.x + 16.0 + dot as f32 * 7.0, segment.center().y),
                    3.0,
                    *colour,
                );
            }
            let ink = if each == tone || response.hovered() {
                palette.text
            } else {
                palette.text_muted
            };
            ui.painter().text(
                pos2(segment.min.x + 46.0, segment.center().y),
                Align2::LEFT_CENTER,
                each.label(),
                FontId::proportional(12.0),
                ink,
            );
            response.widget_info(|| {
                egui::WidgetInfo::selected(
                    egui::Role::RadioButton,
                    true,
                    each == tone,
                    each.label(),
                )
            });
            if response.clicked() && each != tone {
                ui.ctx().data_mut(|data| data.insert_temp(tone_id, each));
                let hue = found.map_or(0, |(_, hue)| hue);
                picked = Some(each.colours()[hue]);
            }
        }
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
            response.hovered(),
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

/// The ground the window is built from, as small windows to choose between.
/// Where they fit in a row they stand along the planet's curve.
fn base(ui: &mut Ui, chrome: &mut ChromeContext, actions: &mut Vec<UiAction>, view: &View) {
    const GAP: f32 = 14.0;
    let palette = &view.palette;
    heading(
        ui,
        view,
        tr("setup-pick-a-base"),
        tr("setup-base-description"),
    );
    let families =
        super::settings_page::ground_families(palette, chrome.settings.appearance.ground);
    let count = families.len();
    let room = ui.available_width();
    let fits = |card: f32| (((room + GAP) / (card + GAP)).floor() as usize).clamp(1, count);
    let card = if fits(96.0) == count {
        ((room - GAP * (count - 1) as f32) / count as f32).min(156.0)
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
    for chunk in families.chunks(per_row) {
        let width = chunk.len() as f32 * card + (chunk.len() - 1) as f32 * GAP;
        let high = HIGH + drop(0) + 6.0;
        let (row, _) = ui.allocate_exact_size(vec2(width, high), Sense::hover());
        for (column, family) in chunk.iter().enumerate() {
            let at = Rect::from_min_size(
                row.min + vec2(column as f32 * (card + GAP), 6.0 + drop(column)),
                vec2(card, HIGH),
            );
            let selected = family.holds(chrome.settings.appearance.ground);
            let clicked = staged(ui, order, view.motion, |ui| {
                let mut slot = ui.new_child(egui::UiBuilder::new().id_salt(order).max_rect(at));
                let glow = slot.ctx().animate_bool_with_time(
                    slot.scope_id().with("glow"),
                    selected,
                    palette.material.animation,
                );
                halo(slot.painter(), at.shrink(4.0), 14.0, view.colour, glow);
                glass::paint(
                    slot.painter(),
                    at.translate(vec2(0.0, -3.0 * glow)),
                    palette,
                    Glass::tier(Tier::Card).strength(0.8).no_shadow(),
                );
                let response = super::settings_page::ground_card(
                    &mut slot,
                    palette,
                    &chrome.settings.appearance,
                    family.shown,
                    family.label,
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
                chrome.settings.appearance.ground = family.shown;
                actions.push(UiAction::SettingsChanged);
            }
        }
        ui.add_space(GAP);
    }
    // The chosen family's other shades, centred under the cards.
    let variants = staged(ui, order, view.motion, |ui| {
        let ground = chrome.settings.appearance.ground;
        super::settings_page::ground_variants(ui, palette, &families, ground, true)
    });
    if let Some(ground) = variants {
        chrome.settings.appearance.ground = ground;
        actions.push(UiAction::SettingsChanged);
    }
    ui.add_space(8.0);
    staged(ui, order + 1, view.motion, |ui| {
        paragraph(ui, tr("setup-base-note"), 12.5, 520.0, palette.text_muted);
    });
}

/// What new tabs open on. Setup is standing in front of it, so choosing one
/// shows it at full size.
fn backdrops(ui: &mut Ui, chrome: &mut ChromeContext, actions: &mut Vec<UiAction>, view: &View) {
    const GAP: f32 = 16.0;
    const LABEL: f32 = 26.0;
    let palette = &view.palette;
    heading(
        ui,
        view,
        tr("setup-pick-a-backdrop"),
        tr("setup-backdrop-description"),
    );
    let photo = chrome.wallpaper.texture.clone();
    let choices: Vec<NewTabBackground> = NewTabBackground::offered()
        .iter()
        .copied()
        .chain(photo.is_some().then_some(NewTabBackground::CustomImage))
        .collect();
    let room = ui.available_width();
    let columns = ((room + GAP) / (124.0 + GAP)).floor().clamp(2.0, 4.0);
    let widest = if view.short { 168.0 } else { 212.0 };
    let width = ((room - GAP * (columns - 1.0)) / columns).min(widest);
    let picture = vec2(width, (width * 0.57).round());
    let mut order = 2;
    for chunk in choices.chunks(columns as usize) {
        let across = chunk.len() as f32 * width + (chunk.len() - 1) as f32 * GAP;
        let (row, _) = ui.allocate_exact_size(vec2(across, picture.y + LABEL), Sense::hover());
        for (column, &choice) in chunk.iter().enumerate() {
            let at =
                Rect::from_min_size(row.min + vec2(column as f32 * (width + GAP), 0.0), picture);
            let chosen = chrome.settings.new_tab_background == choice;
            let id = Id::unique("heion_setup_backdrop").with(choice.label());
            let response = ui
                .interact(at.with_max_y(at.max.y + LABEL), id, Sense::click())
                .on_hover_cursor(CursorIcon::PointingHand);
            response.widget_info(|| {
                egui::WidgetInfo::selected(egui::Role::RadioButton, true, chosen, choice.label())
            });
            staged(ui, order, view.motion, |ui| {
                let (lit, pointed) = lights(ui, &response, chosen, palette);
                let at = at.translate(vec2(0.0, -4.0 * pointed.max(lit)));
                let radius = CornerRadius::same(14);
                halo(ui.painter(), at.shrink(4.0), 14.0, view.colour, lit);
                let shadow = Color32::BLACK.gamma_multiply(0.35);
                ui.painter()
                    .add(glass::shadow(at, 14.0, shadow, 16.0, glass::Inner::Under));
                newtab::paint_thumbnail(ui.painter(), at, radius, palette, choice, photo.as_ref());
                let edge = theme::mix(palette.text, palette.accent, lit)
                    .gamma_multiply(egui::lerp(0.18 + 0.30 * pointed..=1.0, lit));
                ui.painter().rect_stroke(
                    at,
                    radius,
                    Stroke::new(1.0 + 1.5 * lit, edge),
                    egui::StrokeKind::Inside,
                );
                let badge = at.right_top() + vec2(-BADGE_INSET, BADGE_INSET);
                check_badge(ui.painter(), palette, badge, lit);
                ui.painter().text(
                    pos2(at.center().x, at.max.y + 15.0),
                    Align2::CENTER_CENTER,
                    choice.label(),
                    FontId::proportional(13.0),
                    theme::mix(palette.text_muted, palette.text, lit.max(pointed)),
                );
            });
            order += 1;
            if response.clicked() && !chosen {
                chrome.settings.new_tab_background = choice;
                actions.push(UiAction::SettingsChanged);
                if view.motion {
                    ripple(ui, choice, at.center());
                }
            }
        }
        ui.add_space(12.0);
    }
}

fn layout(ui: &mut Ui, chrome: &mut ChromeContext, actions: &mut Vec<UiAction>, view: &View) {
    const GAP: f32 = 22.0;
    const INSET: f32 = 14.0;
    let palette = &view.palette;
    heading(
        ui,
        view,
        tr("setup-choose-a-layout"),
        tr("setup-switch-between-layouts"),
    );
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
    let card = vec2(width, picture.y + INSET + 74.0);
    let total = if across {
        vec2(width * count + GAP * (count - 1.0), card.y)
    } else {
        vec2(width, card.y * count + GAP * (count - 1.0))
    };
    let (board, _) = ui.allocate_exact_size(total, Sense::hover());
    let background = chrome.settings.new_tab_background;
    let photo = chrome.wallpaper.texture.clone();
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
            halo(ui.painter(), rect.shrink(4.0), 20.0, view.colour, lit);
            on_glass(ui, rect, palette, Role::DashboardCard, |ui| {
                layout_sketch(
                    ui,
                    palette,
                    Rect::from_min_size(rect.min + vec2(INSET, INSET), picture),
                    option,
                    acting,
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
                let top = rect.min.y + INSET + picture.y;
                ui.painter().text(
                    pos2(rect.min.x + INSET + 2.0, top + 19.0),
                    Align2::LEFT_CENTER,
                    option.label(),
                    FontId::proportional(15.0),
                    palette.text,
                );
                let note = ui.painter().layout(
                    option.note().to_owned(),
                    FontId::proportional(12.0),
                    palette.text_muted,
                    width - 2.0 * INSET - 30.0,
                );
                ui.painter().galley(
                    pos2(rect.min.x + INSET + 2.0, top + 31.0),
                    note,
                    palette.text_muted,
                );
                let badge = rect.max - vec2(BADGE_INSET + 4.0, BADGE_INSET + 4.0);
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

/// Where each search engine is, and the colour it is known by.
fn engine_mark(engine: SearchEngine) -> (&'static str, Color32) {
    match engine {
        SearchEngine::DuckDuckGo => ("duckduckgo.com", Color32::from_rgb(0xde, 0x58, 0x33)),
        SearchEngine::Google => ("google.com", Color32::from_rgb(0x42, 0x85, 0xf4)),
        SearchEngine::Bing => ("bing.com", Color32::from_rgb(0x00, 0x80, 0x9d)),
        SearchEngine::Startpage => ("startpage.com", Color32::from_rgb(0x65, 0x73, 0xff)),
    }
}

/// Where searches go: the field as it will be, with something being typed into
/// it, and the engines under it.
fn search(ui: &mut Ui, chrome: &mut ChromeContext, actions: &mut Vec<UiAction>, view: &View) {
    const GAP: f32 = 14.0;
    let palette = &view.palette;
    heading(
        ui,
        view,
        tr("setup-choose-a-search-engine"),
        tr("setup-search-description"),
    );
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
                halo(ui.painter(), rect.shrink(4.0), 20.0, view.colour, lit);
                on_glass(ui, rect, palette, Role::DashboardCard, |ui| {
                    let (host, mark) = engine_mark(engine);
                    let painter = ui.painter();
                    let tall = rect.height();
                    let disc = pos2(rect.center().x, rect.min.y + tall * 0.33);
                    let radius = tall * 0.165 * (1.0 + 0.08 * pointed);
                    painter.circle_filled(disc, radius, mark);
                    let first: String = label.chars().take(1).collect();
                    painter.text(
                        disc,
                        Align2::CENTER_CENTER,
                        first,
                        FontId::proportional(radius * 1.05),
                        Color32::WHITE,
                    );
                    painter.text(
                        pos2(rect.center().x, rect.min.y + tall * 0.65),
                        Align2::CENTER_CENTER,
                        label,
                        FontId::proportional(14.5),
                        palette.text,
                    );
                    painter.text(
                        pos2(rect.center().x, rect.min.y + tall * 0.82),
                        Align2::CENTER_CENTER,
                        host,
                        FontId::proportional(11.5),
                        palette.text_muted,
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
    ui.add_space(4.0);
    staged(ui, order, view.motion, |ui| {
        paragraph(ui, tr("setup-search-note"), 12.5, 480.0, palette.text_muted);
    });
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
        let glyph = Rect::from_center_size(field.left_center() + vec2(28.0, 0.0), vec2(18.0, 18.0));
        icons::draw_icon(painter, glyph, Icon::Search, palette.text_muted);
        let (host, _) = engine_mark(engine);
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
            hero::travelling(
                painter,
                field,
                field.height() * 0.5,
                [view.colour, view.colour, palette.accent],
                time as f32,
                0.9,
            );
        }
    });
}

/// What Heion cannot do yet, as four stars of one constellation.
fn limits(ui: &mut Ui, view: &View) {
    let palette = &view.palette;
    heading(
        ui,
        view,
        tr("setup-before-you-start"),
        tr("setup-platform-compatibility"),
    );
    let notes: [(Icon, &str, &str); 4] = [
        (
            Icon::Play,
            tr("setup-streaming-compatibility"),
            tr("setup-streaming-compatibility-note"),
        ),
        (
            Icon::Extensions,
            tr("setup-no-extensions"),
            tr("setup-the-engine-has-none-so-neither-does"),
        ),
        (
            Icon::Lock,
            tr("setup-fill-saved-logins"),
            tr("setup-fill-saved-logins-note"),
        ),
        (
            Icon::Warning,
            tr("setup-some-sites-just-break"),
            tr("setup-missing-apis-or-a-refused-user-agent"),
        ),
    ];
    const NODE: f32 = 21.0;
    let room = ui.available_width();
    let across = room >= 780.0;
    let width = if across {
        room.min(1000.0)
    } else {
        room.min(520.0)
    };
    let column = width / notes.len() as f32;
    let words = if across { column - 26.0 } else { width - 66.0 };
    let align = if across {
        egui::Align::Center
    } else {
        egui::Align::Min
    };
    let set = |text: &str, size: f32, ink: Color32| {
        let mut job =
            egui::text::LayoutJob::simple(text.to_owned(), FontId::proportional(size), ink, words);
        job.halign = align;
        ui.painter().layout_job(job)
    };
    let written: Vec<_> = notes
        .iter()
        .map(|(_, title, note)| {
            (
                set(title, 15.0, palette.text),
                set(note, 12.5, palette.text_muted),
            )
        })
        .collect();
    let tall = |index: usize| {
        let (title, note): &(_, _) = &written[index];
        title.size().y + 5.0 + note.size().y
    };
    // Where each star is, from the corner of the board.
    let mut stars = [Vec2::ZERO; 4];
    let mut height = 0.0_f32;
    if across {
        for (index, down) in [34.0, 4.0, 26.0, 0.0].into_iter().enumerate() {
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
    for (index, ((icon, ..), (title, note))) in notes.iter().zip(written).enumerate() {
        let star = at(index);
        let whole = if across {
            Rect::from_min_size(
                pos2(star.x - column * 0.5, star.y - NODE),
                vec2(column, board.max.y - star.y + NODE),
            )
        } else {
            Rect::from_min_size(
                pos2(board.min.x, star.y - NODE),
                vec2(width, title.size().y + 5.0 + note.size().y),
            )
        };
        let id = Id::unique("heion_setup_note").with(index);
        let response = ui.interact(whole, id, Sense::hover());
        let spoken = format!("{}. {}", notes[index].1, notes[index].2);
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &spoken));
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
            let (x, y) = if across {
                (star.x, star.y + NODE + 14.0)
            } else {
                (star.x + NODE + 18.0, star.y - NODE)
            };
            let under = y + title.size().y + 5.0;
            painter.galley(pos2(x, y), title, palette.text);
            painter.galley(pos2(x, under), note, palette.text_muted);
        });
    }
    ui.add_space(if view.short { 10.0 } else { 26.0 });
    staged(ui, 7, view.motion, |ui| {
        paragraph(
            ui,
            tr("setup-open-page-elsewhere"),
            12.5,
            560.0,
            palette.text_muted,
        );
    });
}

fn ready(ui: &mut Ui, chrome: &ChromeContext, view: &View) {
    let palette = &view.palette;
    let name = space_called(chrome);
    // Over the planet the sun is the flourish. Anywhere else there is a tick,
    // which draws itself, and a burst of the Space's colour.
    if chrome.settings.new_tab_background.scene() != Some(Scene::Horizon) && !view.short {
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
    let mut chips: Vec<(Icon, &str, Step)> = Vec::new();
    chips.push((Icon::Folder, space_called(chrome), Step::Space));
    if let Some((_, ground)) = super::settings_page::grounds(palette)
        .into_iter()
        .find(|(ground, _)| *ground == chrome.settings.appearance.ground)
    {
        chips.push((Icon::Stack, ground, Step::Base));
    }
    chips.push((
        Icon::Mountains,
        chrome.settings.new_tab_background.label(),
        Step::Backdrop,
    ));
    chips.push((Icon::Sidebar, chrome.settings.layout.label(), Step::Layout));
    chips.push((
        Icon::Search,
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
        for ((icon, label, step), text, width) in line {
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
                on_glass(ui, rect, palette, Role::SearchPill, |ui| {
                    let slot = pos2(rect.min.x + 21.0, rect.center().y);
                    icons::draw_icon(
                        ui.painter(),
                        Rect::from_center_size(slot, vec2(14.0, 14.0)),
                        icon,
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

/// A word along the top that does something.
fn text_button(ui: &Ui, right: Pos2, label: &str, id: &str, palette: &Palette) -> bool {
    let ink = palette.text_muted;
    let text = ui
        .painter()
        .layout_no_wrap(label.to_owned(), FontId::proportional(13.0), ink);
    let size = vec2(text.size().x + 24.0, 30.0);
    let rect = Rect::from_min_size(pos2(right.x - size.x + 12.0, right.y - 15.0), size);
    let response = ui
        .interact(rect, Id::unique(id), Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand);
    let lit = response.hovered() || response.has_focus();
    if lit {
        ui.painter().rect_filled(
            rect,
            CornerRadius::same(15),
            palette.text.gamma_multiply(0.10),
        );
    }
    let ink = if lit { palette.text } else { ink };
    ui.painter()
        .galley_with_override_text_color(rect.center() - text.size() * 0.5, text, ink);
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
    let arc = |from: f32, to: f32, ink: Color32| {
        let count = (((to - from) / last * 48.0).ceil() as usize).max(1);
        let line = (0..=count)
            .map(|part| place(from + (to - from) * part as f32 / count as f32))
            .collect();
        ui.painter()
            .add(egui::Shape::line(line, Stroke::new(1.5, ink)));
    };
    arc(0.0, last, palette.text.gamma_multiply(0.20));
    if at > 0.0 {
        arc(0.0, at, view.colour.gamma_multiply(0.9));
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
            theme::mix(view.colour, palette.text, near)
        } else {
            theme::mix(palette.bg, palette.text, 0.55 + 0.45 * pointed)
        };
        let radius = 3.2 + 1.8 * near + 1.2 * pointed;
        ui.painter().circle_filled(centre, radius, ink);
        // The step it is on is named, and any other when it is pointed at.
        let named = near.powi(2).max(pointed);
        let crowded = index != now && pointed == 0.0;
        if named > 0.0 && !crowded {
            ui.painter().text(
                centre + vec2(0.0, 17.0),
                Align2::CENTER_CENTER,
                label,
                FontId::proportional(11.5),
                palette.text.gamma_multiply(named),
            );
        }
        response.widget_info(|| {
            egui::WidgetInfo::selected(egui::Role::Button, true, index == now, label)
        });
        if response.clicked() {
            go(&ui.ctx().clone(), index);
        }
    }
}

/// The way forward in the middle, Back beside it, and a hint.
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
            on_glass(ui, rect, palette, Role::SearchPill, |ui| {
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

    // On the first step, a word about what is behind it instead: the keys are
    // easy to find, the sky answering the pointer less so.
    if window.width() >= 1000.0 {
        let hint = if now == 0 && view.motion {
            tr("setup-grid-hint")
        } else {
            tr("setup-return-hint")
        };
        ui.painter().text(
            pos2(window.max.x - MARGIN, window.max.y - 26.0),
            Align2::RIGHT_CENTER,
            hint,
            FontId::proportional(12.0),
            palette.text_muted.gamma_multiply(0.75),
        );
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

/// Sketch the layout as a small window, with the chosen backdrop in it.
///
/// `acting`, from 0 to 1, plays the layout's one move: another tab chosen in
/// the sidebar, or the full page's controls sliding in from the edge.
fn layout_sketch(
    ui: &Ui,
    palette: &Palette,
    rect: Rect,
    option: Layout,
    acting: f32,
    page_of: impl Fn(&egui::Painter, Rect, CornerRadius),
) {
    let painter = ui.painter();
    // Drawn for a window this wide, and scaled from there.
    let k = rect.width() / 182.0;
    let vec2 = |x: f32, y: f32| vec2(x * k, y * k);
    let radius = CornerRadius::same((6.0 * k) as u8);
    let window = palette.bg;
    let ink = palette.text_muted.gamma_multiply(0.35);
    let bar = |rect: Rect, color: Color32| painter.rect_filled(rect, CornerRadius::same(2), color);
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
    page_of(painter, page, CornerRadius::same((3.0 * k) as u8));
    // The new tab page in it: the time, and the field under it.
    let light = Color32::from_white_alpha(210);
    let middle = page.center();
    let text = painter.layout_no_wrap("10:09".into(), FontId::proportional(13.0 * k), light);
    painter.galley(middle - text.size() * 0.5 - vec2(0.0, 13.0), text, light);
    painter.rect_filled(
        Rect::from_center_size(middle + vec2(0.0, 4.0), vec2(58.0, 7.0)),
        CornerRadius::same((3.5 * k) as u8),
        Color32::from_white_alpha(70),
    );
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
            4.0,
            Color32::BLACK.gamma_multiply(0.25 * acting),
            8.0,
            glass::Inner::Under,
        ));
        painter.rect_filled(
            panel,
            CornerRadius::same(4),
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
                CornerRadius::same(2),
                if row == 0 {
                    palette.accent.gamma_multiply(0.7)
                } else {
                    ink
                },
            );
        }
    }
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
    let mut fill = theme::mix(palette.accent, Color32::WHITE, 0.10 * lift);
    if response.is_pointer_button_down_on() {
        fill = theme::mix(palette.accent, Color32::BLACK, 0.12);
    }
    let radius = CornerRadius::same((HIGH * 0.5) as u8);
    halo(
        ui.painter(),
        rect,
        HIGH * 0.5,
        view.colour,
        0.7 + 0.5 * lift,
    );
    ui.painter().rect_filled(rect, radius, fill);
    if response.has_focus() {
        ui.painter().rect_stroke(
            rect.expand(3.0),
            CornerRadius::same((HIGH * 0.5 + 3.0) as u8),
            Stroke::new(2.0, palette.text.gamma_multiply(0.7)),
            egui::StrokeKind::Outside,
        );
    }
    let ink = palette.ink_on(fill).0;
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
