//! First run.
//!
//! One glass card over the new tab page's dot grid, which lights up under the
//! pointer and sends a ring across itself when clicked. A soft glow in the
//! first Space's colour drifts behind it, and both take that colour as soon
//! as it is chosen, so the screen answers every choice before the browser
//! does. A stepper across the top says how long this is and where it has
//! got to; Back, Skip and Return are always there.
//!
//! Every movement takes its time from the palette, which is zero under Reduce
//! Motion: the card, the steps and the grid then simply appear, still.
//!
//! First-run choices use the same settings as the browser chrome.

use std::time::Duration;

use crate::l10n::text as tr;
use egui::{
    Align2, Color32, CornerRadius, CursorIcon, FontId, Frame, Id, Key, Pos2, Rect, RichText, Sense,
    Stroke, TextEdit, Ui, pos2, vec2,
};

use crate::dot_grid;
use crate::glass::{self, Glass};
use crate::icons::{self, Icon};
use crate::morphicons;
use crate::settings::Layout;
use crate::theme::{self, Palette, Preset, Surface, Tier};

use super::{ChromeContext, UiAction};

/// Whether setup skips the Look step and its presets. The Mac and Linux share
/// one Heion, the arrangement it ships; only Windows asks for a preset.
const SKIP_LOOK: bool = !cfg!(windows);
/// The welcome screen, the questions, and the final screen.
const STEPS: u8 = if SKIP_LOOK { 6 } else { 7 };
/// A full-card change is allowed to take longer than a hover.
const SLIDE: f32 = 0.42;
/// How far a panel is offset when it is one step away.
const SHIFT: f32 = 48.0;
/// How long the card takes to settle in when setup opens.
const OPEN: f64 = 0.7;
/// How long one item of a step takes to fade in, and the gap between items.
const REVEAL: f64 = 0.34;
const STAGGER: f64 = 0.07;
const PAD: f32 = 30.0;
const HEADER: f32 = 86.0;
const FOOTER: f32 = 76.0;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Step {
    Welcome,
    Look,
    Space,
    Base,
    Layout,
    Limits,
    Ready,
}

impl Step {
    fn at(index: u8) -> Self {
        match index + u8::from(SKIP_LOOK && index > 0) {
            0 => Self::Welcome,
            1 => Self::Look,
            2 => Self::Space,
            3 => Self::Base,
            4 => Self::Layout,
            5 => Self::Limits,
            _ => Self::Ready,
        }
    }

    /// Where this step sits in the stepper; the inverse of [`Step::at`].
    fn index(self) -> u8 {
        let raw = self as u8;
        raw - u8::from(SKIP_LOOK && raw > 1)
    }

    fn icon(self) -> Icon {
        match self {
            Self::Welcome => Icon::Home,
            Self::Look => Icon::Palette,
            Self::Space => Icon::Folder,
            Self::Base => Icon::Stack,
            Self::Layout => Icon::Sidebar,
            Self::Limits => Icon::Info,
            Self::Ready => Icon::Star,
        }
    }

    fn label(self) -> &'static str {
        tr(match self {
            Self::Welcome => "setup-step-welcome",
            Self::Look => "setup-step-look",
            Self::Space => "setup-step-space",
            Self::Base => "setup-step-base",
            Self::Layout => "setup-step-layout",
            Self::Limits => "setup-step-heads-up",
            Self::Ready => "setup-step-ready",
        })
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
    let elapsed = ctx.input(|input| input.time) - arrived - order as f64 * STAGGER;
    let t = (elapsed / REVEAL).clamp(0.0, 1.0) as f32;
    if t < 1.0 {
        ctx.request_repaint();
    }
    glass::ease_out(t)
}

/// Draw `add` faded in as the `order`th item of its step.
fn staged<R>(ui: &mut Ui, order: usize, motion: bool, add: impl FnOnce(&mut Ui) -> R) -> R {
    let shown = reveal(ui, order, motion);
    ui.scope(|ui| {
        ui.multiply_opacity(shown);
        add(ui)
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
    let palette = chrome.palette;
    let motion = palette.material.animation > 0.0;
    let time = ctx.input(|input| input.time);
    let colour = tint(&ctx, chosen_colour(chrome), motion);
    let now = target(&ctx);
    let (_, arrived) = arrival(&ctx, now);

    // ── The backdrop: base, drifting glow, and the grid.
    let painter = root.painter().clone();
    painter.rect_filled(window, CornerRadius::ZERO, palette.bg);
    aurora(&painter, window, &palette, colour, time, motion);
    if motion {
        ctx.request_repaint_after(Duration::from_millis(33));
    }
    let grid = grid_id();
    // Registered before the card, so the card's own clicks win over it.
    let backdrop = root.interact(window, grid.with("click"), Sense::click());
    let glow = dot_grid::Glow::sample(root, grid, window, motion);
    if backdrop.clicked()
        && let Some(at) = backdrop.interact_pointer_pos()
    {
        dot_grid::Glow::ripple(root, grid, at);
    }
    dot_grid::paint(
        &painter,
        window,
        CornerRadius::ZERO,
        &palette,
        colour,
        &glow,
    );

    // ── The card, settling in the first time setup is shown.
    let opened_id = Id::unique("heion_setup_opened");
    if ctx.data(|data| data.get_temp::<f64>(opened_id)).is_none() {
        // From the first frame the browser is drawn in the first Space's
        // colour, not in a default accent that nothing on screen chose.
        let first = chosen_colour(chrome);
        if chrome.settings.accent != theme::AccentColor::Custom(first.r(), first.g(), first.b()) {
            choose_colour(chrome, actions, first);
        }
    }
    let opened = ctx.data_mut(|data| *data.get_temp_mut_or_insert_with(opened_id, || time));
    let open = if motion {
        let t = ((time - opened) / OPEN).clamp(0.0, 1.0) as f32;
        if t < 1.0 {
            ctx.request_repaint();
        }
        glass::ease_out(t)
    } else {
        1.0
    };
    // The card takes a share of a large window rather than staying the size
    // it is on a small one, and gives way to the margins on a small one.
    let widest = if SKIP_LOOK { 760.0 } else { 880.0 };
    let widest = (window.width() * 0.55).clamp(widest, widest + 180.0);
    let tallest = (window.height() * 0.62).clamp(600.0, 720.0);
    let margin = (window.width().min(window.height()) * 0.06).clamp(16.0, 32.0) * 2.0;
    let width = (window.width() - margin).clamp(320.0, widest);
    let height = (window.height() - margin).clamp(300.0, tallest);
    let card = Rect::from_center_size(
        window.center() + vec2(0.0, 22.0 * (1.0 - open)),
        vec2(width, height) * (0.965 + 0.035 * open),
    );
    if arrived && Step::at(now) == Step::Ready {
        dot_grid::Glow::ripple(root, grid, card.center());
    }
    let mut card_painter = painter.clone();
    card_painter.multiply_opacity(open);
    card_painter.add(glass::shadow(
        card,
        f32::from(palette.radius(Tier::Panel)),
        colour.gamma_multiply(if palette.dark { 0.32 } else { 0.22 }),
        48.0,
        glass::Inner::Under,
    ));
    glass::paint(
        &card_painter,
        card,
        &palette,
        Glass::tier(Tier::Panel).strength(1.0),
    );
    // Clicks on the card are the card's, not the grid's.
    let _ = root.interact(card, grid.with("card"), Sense::click());

    let body = Rect::from_min_max(
        pos2(card.min.x, card.min.y + HEADER),
        pos2(card.max.x, card.max.y - FOOTER),
    );
    let at = step(&ctx, motion);
    ctx.data_mut(|data| data.insert_temp(Id::unique("heion_setup_shown_at"), at));
    // Only the neighbours are drawn. A panel two steps away is off the card
    // and has nothing to contribute but widget ids.
    for index in 0..STEPS {
        let offset = index as f32 - at;
        if offset.abs() >= 1.0 {
            continue;
        }
        let here = index == now;
        let rect = body.translate(vec2(-offset * SHIFT, 0.0));
        let mut ui = root.new_child(
            egui::UiBuilder::new()
                .max_rect(rect.shrink2(vec2(PAD, 0.0)))
                .layout(egui::Layout::top_down(egui::Align::Center)),
        );
        ui.set_clip_rect(body);
        ui.multiply_opacity(open * (1.0 - offset.abs()).clamp(0.0, 1.0));
        if !here {
            // Halfway past is not something to answer.
            ui.disable();
        }
        // A window too short for the step scrolls it rather than cutting it
        // off.
        egui::ScrollArea::vertical()
            .id_salt(("heion_setup_step", index))
            .auto_shrink([false, false])
            .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::VisibleWhenNeeded)
            .show(&mut ui, |ui| {
                panel(ui, chrome, actions, Step::at(index), body, colour, motion);
            });
    }

    let mut chrome_ui = root.new_child(egui::UiBuilder::new().max_rect(card));
    chrome_ui.multiply_opacity(open);
    header(&mut chrome_ui, chrome, actions, card, at, now, colour);
    footer(&mut chrome_ui, chrome, actions, card, now);
    keyboard(&ctx, chrome, actions, now);
    true
}

/// The grid behind the card, which anything on it can send a ring across.
fn grid_id() -> Id {
    Id::unique("heion_setup_grid")
}

/// Two soft pools of colour drifting slowly behind everything.
fn aurora(
    painter: &egui::Painter,
    window: Rect,
    palette: &Palette,
    colour: Color32,
    time: f64,
    motion: bool,
) {
    let t = if motion { time as f32 } else { 0.0 };
    let strength = if palette.dark { 0.30 } else { 0.20 };
    let second = theme::mix(colour, palette.text, 0.25);
    let size = window.width().max(window.height());
    for (centre, radius, colour) in [
        (
            pos2(
                window.min.x + window.width() * (0.28 + 0.06 * (t * 0.11).sin()),
                window.min.y + window.height() * (0.30 + 0.05 * (t * 0.13).cos()),
            ),
            size * 0.42,
            colour.gamma_multiply(strength),
        ),
        (
            pos2(
                window.min.x + window.width() * (0.74 + 0.05 * (t * 0.09).cos()),
                window.min.y + window.height() * (0.72 + 0.06 * (t * 0.12).sin()),
            ),
            size * 0.36,
            second.gamma_multiply(strength * 0.7),
        ),
    ] {
        radial(painter, centre, radius, colour);
    }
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

fn panel(
    ui: &mut Ui,
    chrome: &mut ChromeContext,
    actions: &mut Vec<UiAction>,
    step: Step,
    body: Rect,
    colour: Color32,
    motion: bool,
) {
    match step {
        Step::Welcome => welcome(ui, chrome, actions, body, colour, motion),
        Step::Look => material(ui, chrome, actions, body, motion),
        Step::Space => space(ui, chrome, actions, body, colour, motion),
        Step::Base => base(ui, chrome, actions, body, motion),
        Step::Layout => layout(ui, chrome, actions, body, motion),
        Step::Limits => limits(ui, chrome, body, colour, motion),
        Step::Ready => ready(ui, chrome, body, colour, motion),
    }
}

/// The title and subtitle every question shares.
fn heading(ui: &mut Ui, palette: &Palette, title: &str, sub: &str, motion: bool) {
    staged(ui, 0, motion, |ui| {
        ui.label(RichText::new(title).size(30.0).color(palette.text));
    });
    ui.add_space(10.0);
    staged(ui, 1, motion, |ui| {
        ui.allocate_ui_with_layout(
            vec2(520.0, 0.0),
            egui::Layout::top_down(egui::Align::Center),
            |ui| {
                ui.label(RichText::new(sub).size(13.5).color(palette.text_muted));
            },
        );
    });
    ui.add_space(24.0);
}

fn welcome(
    ui: &mut Ui,
    chrome: &mut ChromeContext,
    actions: &mut Vec<UiAction>,
    body: Rect,
    colour: Color32,
    motion: bool,
) {
    let palette = chrome.palette;
    let time = ui.input(|input| input.time) as f32;
    // A short window keeps the words and leaves out the picture.
    let compact = body.height() < 340.0;
    ui.add_space((body.height() - if compact { 220.0 } else { 400.0 }).max(0.0) * 0.5);

    // The icon floats on a slow breath of the Space's colour, with what the
    // browser does circling it.
    if !compact {
        let (slot, _) =
            ui.allocate_exact_size(vec2(ui.available_width().min(380.0), 168.0), Sense::hover());
        let shown = reveal(ui, 0, motion);
        let (bob, breath) = if motion {
            ((time * 1.4).sin() * 4.0, 0.5 + 0.5 * (time * 1.1).sin())
        } else {
            (0.0, 0.5)
        };
        let icon = Rect::from_center_size(
            slot.center() + vec2(0.0, bob + 10.0 * (1.0 - shown)),
            vec2(96.0, 96.0),
        );
        let bubbles = orbit(ui, slot, motion, shown);
        let painter = ui.painter().clone();
        let mut halo = painter.clone();
        halo.multiply_opacity(shown);
        for bubble in bubbles.iter().filter(|bubble| !bubble.front) {
            bubble.paint(&halo, &palette, colour);
        }
        halo.add(glass::shadow(
            icon.shrink(12.0),
            30.0,
            colour.gamma_multiply(0.45 + 0.25 * breath),
            30.0 + 14.0 * breath,
            glass::Inner::Under,
        ));
        for ring in 0..2 {
            let grow = if motion {
                ((time * 0.35 + ring as f32 * 0.5).fract()).powf(0.8)
            } else {
                0.4 + 0.3 * ring as f32
            };
            halo.circle_stroke(
                icon.center(),
                54.0 + 42.0 * grow,
                Stroke::new(1.2, colour.gamma_multiply(0.45 * (1.0 - grow))),
            );
        }
        if let Some(texture) = super::application_icon(ui, palette.dark) {
            egui::Image::new((texture.id(), icon.size()))
                .tint(Color32::WHITE.gamma_multiply(shown))
                .paint_at(ui, icon);
        }
        for bubble in bubbles.iter().filter(|bubble| bubble.front) {
            bubble.paint(&halo, &palette, colour);
        }
        ui.add_space(22.0);
    }
    staged(ui, 1, motion, |ui| {
        ui.label(
            RichText::new(heion_core::APP_NAME)
                .size(48.0)
                .strong()
                .color(palette.text),
        );
    });
    ui.add_space(12.0);
    staged(ui, 2, motion, |ui| {
        ui.allocate_ui_with_layout(
            vec2(440.0, 0.0),
            egui::Layout::top_down(egui::Align::Center),
            |ui| {
                ui.label(
                    RichText::new(tr("setup-welcome-description"))
                        .size(15.0)
                        .color(palette.text_muted),
                );
            },
        );
    });
    ui.add_space(16.0);
    staged(ui, 3, motion, |ui| {
        if chrome.native_glass.window_backdrop {
            ui.label(RichText::new(tr("setup-system-glass")).color(palette.text_muted));
            ui.add_space(10.0);
        }
        super::language_picker(ui, chrome.settings, actions);
    });
}

/// What Heion is for, as icons going round the app icon.
const FEATURES: [Icon; 6] = [
    Icon::Sidebar,
    Icon::Palette,
    Icon::Lock,
    Icon::Star,
    Icon::Download,
    Icon::Globe,
];

/// One icon of the orbit, placed for this frame.
struct Bubble {
    centre: Pos2,
    radius: f32,
    icon: Icon,
    /// Nearer the reader than the app icon, so drawn over it.
    front: bool,
    /// How near: 0 at the back of the orbit, 1 at the front.
    depth: f32,
    hover: f32,
}

impl Bubble {
    fn paint(&self, painter: &egui::Painter, palette: &Palette, colour: Color32) {
        let fade = 0.45 + 0.55 * self.depth;
        if self.hover > 0.0 {
            painter.add(glass::shadow(
                Rect::from_center_size(self.centre, egui::Vec2::splat(self.radius * 1.4)),
                self.radius,
                colour.gamma_multiply(0.55 * self.hover),
                16.0,
                glass::Inner::Under,
            ));
        }
        painter.circle(
            self.centre,
            self.radius,
            theme::mix(palette.bg, colour, 0.10 + 0.30 * self.hover)
                .gamma_multiply(0.6 + 0.4 * fade),
            Stroke::new(
                1.0,
                theme::mix(palette.text_muted, colour, self.hover)
                    .gamma_multiply(0.25 + 0.5 * self.hover),
            ),
        );
        icons::draw_icon(
            painter,
            Rect::from_center_size(self.centre, egui::Vec2::splat(self.radius * 0.95)),
            self.icon,
            theme::mix(palette.text_muted, palette.text, self.hover)
                .gamma_multiply(fade.max(self.hover)),
        );
    }
}

/// Lay the orbit out round `slot`. It turns slowly, stops while the pointer is
/// on one of its icons, and a click on one sends a ring across the grid.
fn orbit(ui: &Ui, slot: Rect, motion: bool, shown: f32) -> Vec<Bubble> {
    let ctx = ui.ctx();
    let id = Id::unique("heion_setup_orbit");
    let (phase, hovered) = ctx
        .data(|data| data.get_temp::<(f32, bool)>(id))
        .unwrap_or((0.4, false));
    let phase = if motion && !hovered {
        phase + ctx.input(|input| input.stable_dt).min(0.1) * 0.22
    } else {
        phase
    };
    let (rx, ry) = ((slot.width() * 0.5 - 26.0).max(120.0), 52.0);
    let mut any = false;
    let mut bubbles: Vec<Bubble> = FEATURES
        .into_iter()
        .enumerate()
        .map(|(index, icon)| {
            let angle = phase + index as f32 / FEATURES.len() as f32 * std::f32::consts::TAU;
            let depth = 0.5 + 0.5 * angle.sin();
            // Out from behind the icon as the step arrives.
            let reach = glass::ease_out(shown);
            let centre = slot.center() + vec2(angle.cos() * rx, angle.sin() * ry) * reach;
            let base = 13.0 + 6.0 * depth;
            let hit = Rect::from_center_size(centre, egui::Vec2::splat(base * 2.0 + 6.0));
            let response = ui
                .interact(hit, id.with(index), Sense::click())
                .on_hover_cursor(CursorIcon::PointingHand);
            any |= response.hovered();
            let hover = glass::ease_out(ctx.animate_bool_with_time(
                response.id.with("lift"),
                response.hovered(),
                if motion { 0.16 } else { 0.0 },
            ));
            if response.clicked() {
                dot_grid::Glow::ripple(ui, grid_id(), centre);
            }
            Bubble {
                centre,
                radius: base * (1.0 + 0.22 * hover),
                icon,
                front: angle.sin() > 0.0,
                depth,
                hover,
            }
        })
        .collect();
    ctx.data_mut(|data| data.insert_temp(id, (phase, any)));
    // Back to front, so nearer icons cover farther ones.
    bubbles.sort_by(|a, b| a.depth.total_cmp(&b.depth));
    bubbles
}

fn material(
    ui: &mut Ui,
    chrome: &mut ChromeContext,
    actions: &mut Vec<UiAction>,
    body: Rect,
    motion: bool,
) {
    let palette = chrome.palette;
    ui.add_space((body.height() - 300.0).max(0.0) * 0.5);
    heading(
        ui,
        &palette,
        tr("setup-pick-how-it-should-feel"),
        tr("setup-this-is-one-material-and-every-surface"),
        motion,
    );
    ui.horizontal_wrapped(|ui| {
        // Centred by hand: `horizontal_wrapped` starts at the left edge.
        let width = 150.0 * 5.0 + ui.spacing().item_spacing.x * 4.0;
        ui.add_space(((ui.available_width() - width) * 0.5).max(0.0));
        for (order, preset) in Preset::ALL.into_iter().enumerate() {
            let chosen = chrome.settings.appearance.preset == Some(preset);
            let clicked = staged(ui, 2 + order, motion, |ui| {
                preset_card(ui, &palette, preset, chosen).clicked()
            });
            if clicked && !chosen {
                // A material, not a colour scheme: whether the accent follows
                // the Space is left as it was.
                let workspace_accent = chrome.settings.appearance.workspace_accent;
                chrome.settings.appearance = theme::Appearance {
                    workspace_accent,
                    ..preset.appearance()
                };
                actions.push(UiAction::SettingsChanged);
            }
        }
    });
}

fn space(
    ui: &mut Ui,
    chrome: &mut ChromeContext,
    actions: &mut Vec<UiAction>,
    body: Rect,
    colour: Color32,
    motion: bool,
) {
    let palette = chrome.palette;
    ui.add_space((body.height() - 300.0).max(0.0) * 0.5);
    heading(
        ui,
        &palette,
        tr("setup-name-your-first-space"),
        tr("setup-spaces-description"),
        motion,
    );
    const FORM: f32 = 300.0;
    const PREVIEW: egui::Vec2 = vec2(230.0, 168.0);
    const GAP: f32 = 34.0;
    let wide = ui.available_width() >= FORM + GAP + PREVIEW.x;
    ui.horizontal_top(|ui| {
        let width = if wide { FORM + GAP + PREVIEW.x } else { FORM };
        ui.add_space(((ui.available_width() - width) * 0.5).max(0.0));
        staged(ui, 2, motion, |ui| {
            ui.allocate_ui_with_layout(
                vec2(FORM, 0.0),
                egui::Layout::top_down(egui::Align::Min),
                |ui| space_form(ui, chrome, actions, FORM),
            );
        });
        if wide {
            ui.add_space(GAP);
            staged(ui, 3, motion, |ui| {
                let (rect, _) = ui.allocate_exact_size(PREVIEW, Sense::hover());
                space_preview(ui, chrome, rect, colour, motion);
            });
        }
    });
}

fn space_form(ui: &mut Ui, chrome: &mut ChromeContext, actions: &mut Vec<UiAction>, width: f32) {
    let palette = chrome.palette;
    let field = Rect::from_min_size(ui.cursor().min, vec2(width, 42.0));
    glass::paint(ui.painter(), field, &palette, Glass::of(Surface::Input));
    let mut editor = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(field.shrink2(vec2(14.0, 0.0)))
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
    );
    let edit = editor.add(
        TextEdit::singleline(&mut chrome.settings.first_space)
            .frame(Frame::NONE)
            .font(FontId::proportional(15.0))
            .text_color(palette.text)
            .hint_text(RichText::new(tr("common-home")).color(palette.text_muted))
            .desired_width(f32::INFINITY),
    );
    if edit.has_focus() {
        ui.painter().rect_stroke(
            field.expand(2.0),
            palette.corner(Tier::Pill),
            Stroke::new(2.0, palette.accent.gamma_multiply(0.55)),
            egui::StrokeKind::Outside,
        );
    }
    if edit.lost_focus() {
        actions.push(UiAction::SettingsChanged);
    }
    ui.advance_cursor_after_rect(field);
    ui.add_space(20.0);

    colour_picker(ui, chrome, actions, width);
    ui.add_space(14.0);
    ui.label(
        RichText::new(tr("setup-spaces-color-note"))
            .size(11.5)
            .color(palette.text_muted),
    );
}

/// The sidebar as it will look: the Space's name, its colour, a few tabs.
fn space_preview(ui: &Ui, chrome: &ChromeContext, rect: Rect, colour: Color32, motion: bool) {
    let palette = chrome.palette;
    let painter = ui.painter().with_clip_rect(rect.expand(24.0));
    glass::paint(
        &painter,
        rect,
        &palette,
        Glass::tier(Tier::Card).strength(0.9),
    );
    let name = chrome.settings.first_space.trim();
    let name = if name.is_empty() {
        tr("common-home")
    } else {
        name
    };
    let top = rect.min + vec2(16.0, 18.0);
    painter.circle_filled(top + vec2(4.0, 0.0), 4.5, colour);
    let title = painter.layout_no_wrap(name.to_owned(), FontId::proportional(13.0), palette.text);
    let room = rect.width() - 50.0;
    let title_rect = Rect::from_min_size(top + vec2(16.0, -title.size().y * 0.5), title.size());
    painter
        .with_clip_rect(Rect::from_min_size(
            title_rect.min,
            vec2(room, title.size().y),
        ))
        .galley(title_rect.min, title, palette.text);
    // A caret after the name while it is typed, blinking with the field's.
    if motion && ui.ctx().memory(|memory| memory.focused().is_some()) {
        let blink = (ui.input(|input| input.time) * 2.0).fract() < 0.5;
        if blink {
            let x = (title_rect.max.x + 2.0).min(rect.min.x + 16.0 + room);
            painter.line_segment(
                [
                    pos2(x, title_rect.min.y + 1.0),
                    pos2(x, title_rect.max.y - 1.0),
                ],
                Stroke::new(1.2, colour),
            );
        }
    }
    let rows = [0.72, 0.55, 0.64, 0.4];
    let time = ui.input(|input| input.time) as f32;
    // The selected row walks down the list, the way tabs are switched.
    let selected = if motion {
        ((time * 0.6) as usize) % rows.len()
    } else {
        0
    };
    for (row, fraction) in rows.into_iter().enumerate() {
        let line = Rect::from_min_size(
            pos2(rect.min.x + 10.0, rect.min.y + 40.0 + row as f32 * 28.0),
            vec2(rect.width() - 20.0, 24.0),
        );
        let lit = ui.ctx().animate_bool_with_time(
            Id::unique("heion_setup_preview_row").with(row),
            row == selected,
            palette.material.animation.max(0.0),
        );
        if lit > 0.0 {
            painter.rect_filled(
                line,
                palette.corner(Tier::Row),
                colour.gamma_multiply(0.22 * lit),
            );
        }
        painter.circle_filled(
            pos2(line.min.x + 12.0, line.center().y),
            4.0,
            theme::mix(palette.text_muted, colour, lit).gamma_multiply(0.7),
        );
        painter.rect_filled(
            Rect::from_min_size(
                pos2(line.min.x + 24.0, line.center().y - 2.5),
                vec2((line.width() - 34.0) * fraction, 5.0),
            ),
            CornerRadius::same(3),
            palette.text_muted.gamma_multiply(0.35 + 0.3 * lit),
        );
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

/// The first Space's colour, in setup.
fn colour_picker(ui: &mut Ui, chrome: &mut ChromeContext, actions: &mut Vec<UiAction>, width: f32) {
    let current = chosen_colour(chrome);
    let palette = chrome.palette;
    if let Some(colour) = tone_picker(
        ui,
        &palette,
        current,
        width,
        Id::unique("heion_setup_tone"),
        false,
    ) {
        choose_colour(chrome, actions, colour);
    }
}

/// The ground the window is built from, as small windows to choose between.
fn base(
    ui: &mut Ui,
    chrome: &mut ChromeContext,
    actions: &mut Vec<UiAction>,
    body: Rect,
    motion: bool,
) {
    let palette = chrome.palette;
    ui.add_space((body.height() - 330.0).max(0.0) * 0.5);
    heading(
        ui,
        &palette,
        tr("setup-pick-a-base"),
        tr("setup-base-description"),
        motion,
    );
    let families =
        super::settings_page::ground_families(&palette, chrome.settings.appearance.ground);
    const GAP: f32 = 12.0;
    // Five in a row, narrowing to fit, and fewer in each row where even
    // narrow ones do not.
    let card = super::settings_page::ground_card_width(ui.available_width(), families.len(), GAP);
    let per_row =
        (((ui.available_width() + GAP) / (card + GAP)).floor() as usize).clamp(1, families.len());
    for (row, chunk) in families.chunks(per_row).enumerate() {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = GAP;
            let width = chunk.len() as f32 * card + (chunk.len() - 1) as f32 * GAP;
            ui.add_space(((ui.available_width() - width) * 0.5).max(0.0));
            for (column, family) in chunk.iter().enumerate() {
                let (ground, label) = (&family.shown, family.label);
                let order = 2 + row * per_row + column;
                let selected = family.holds(chrome.settings.appearance.ground);
                let clicked = staged(ui, order, motion, |ui| {
                    let response = super::settings_page::ground_card(
                        ui,
                        &palette,
                        &chrome.settings.appearance,
                        *ground,
                        label,
                        selected,
                        card,
                    );
                    let lit = ui.ctx().animate_bool_with_time(
                        response.id.with("badge"),
                        selected,
                        palette.material.animation,
                    );
                    check_badge(
                        ui.painter(),
                        &palette,
                        pos2(response.rect.max.x - 10.0, response.rect.min.y + 10.0),
                        glass::ease_out(lit),
                    );
                    response.clicked()
                });
                if clicked && !selected {
                    chrome.settings.appearance.ground = *ground;
                    actions.push(UiAction::SettingsChanged);
                }
            }
        });
        ui.add_space(GAP);
    }
    // The chosen family's other shades, centred under the cards.
    let variants = staged(ui, 10, motion, |ui| {
        let ground = chrome.settings.appearance.ground;
        super::settings_page::ground_variants(ui, &palette, &families, ground, true)
    });
    if let Some(ground) = variants {
        chrome.settings.appearance.ground = ground;
        actions.push(UiAction::SettingsChanged);
    }
    staged(ui, 12, motion, |ui| {
        ui.label(
            RichText::new(tr("setup-base-note"))
                .size(11.5)
                .color(palette.text_muted),
        );
    });
}

fn layout(
    ui: &mut Ui,
    chrome: &mut ChromeContext,
    actions: &mut Vec<UiAction>,
    body: Rect,
    motion: bool,
) {
    let palette = chrome.palette;
    ui.add_space((body.height() - 300.0).max(0.0) * 0.5);
    heading(
        ui,
        &palette,
        tr("setup-choose-a-layout"),
        tr("setup-switch-between-layouts"),
        motion,
    );
    const CARD: egui::Vec2 = vec2(210.0, 166.0);
    const INSET: f32 = 14.0;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 16.0;
        let width = CARD.x * Layout::ALL.len() as f32 + ui.spacing().item_spacing.x;
        ui.add_space(((ui.available_width() - width) * 0.5).max(0.0));
        for (order, option) in Layout::ALL.into_iter().enumerate() {
            let chosen = chrome.settings.layout == option;
            let clicked = staged(ui, 2 + order, motion, |ui| {
                let (rect, response) = ui.allocate_exact_size(CARD, Sense::click());
                let lit = glass::ease_out(ui.ctx().animate_bool_with_time(
                    response.id,
                    chosen,
                    palette.material.animation,
                ));
                let hover = glass::ease_out(ui.ctx().animate_bool_with_time(
                    response.id.with("hover"),
                    response.hovered(),
                    palette.material.animation.min(0.12),
                ));
                let rect = rect.translate(vec2(0.0, -4.0 * hover));
                glass::paint(
                    ui.painter(),
                    rect,
                    &palette,
                    Glass::tier(Tier::Card)
                        .strength(0.55 + 0.3 * hover + 0.45 * lit)
                        .glow(palette.appearance.glow * lit),
                );
                selection_ring(ui.painter(), &palette, rect, Tier::Card, lit);
                // The sketch acts out its layout under the pointer: the
                // sidebar moves to another tab, and the full page shows its
                // controls sliding in from the edge, the way they will.
                let acting = glass::ease_out(ui.ctx().animate_bool_with_time(
                    response.id.with("acting"),
                    response.hovered() || (chosen && motion && pulse(ui, 2.6)),
                    if motion { 0.32 } else { 0.0 },
                ));
                layout_sketch(
                    ui,
                    &palette,
                    Rect::from_min_size(
                        rect.min + vec2(INSET, INSET),
                        vec2(CARD.x - 2.0 * INSET, 80.0),
                    ),
                    option,
                    acting,
                );
                // Bottom right, clear of the sketch and beside the
                // description.
                check_badge(
                    ui.painter(),
                    &palette,
                    rect.max - vec2(BADGE_INSET, BADGE_INSET),
                    lit,
                );
                ui.painter().text(
                    pos2(rect.center().x, rect.min.y + 116.0),
                    Align2::CENTER_CENTER,
                    option.label(),
                    FontId::proportional(13.0),
                    palette.text,
                );
                let note = ui.painter().layout(
                    option.note().to_owned(),
                    FontId::proportional(11.0),
                    palette.text_muted,
                    CARD.x - 2.0 * INSET,
                );
                ui.painter().galley(
                    pos2(rect.center().x - note.size().x * 0.5, rect.min.y + 128.0),
                    note,
                    palette.text_muted,
                );
                let response = response.on_hover_cursor(CursorIcon::PointingHand);
                response.widget_info(|| {
                    egui::WidgetInfo::selected(
                        egui::Role::RadioButton,
                        true,
                        chosen,
                        option.label(),
                    )
                });
                response.clicked()
            });
            if clicked && !chosen {
                chrome.settings.layout = option;
                actions.push(UiAction::SettingsChanged);
            }
        }
    });
}

fn limits(ui: &mut Ui, chrome: &ChromeContext, body: Rect, colour: Color32, motion: bool) {
    let palette = chrome.palette;
    ui.add_space((body.height() - 360.0).max(0.0) * 0.5);
    heading(
        ui,
        &palette,
        tr("setup-before-you-start"),
        tr("setup-platform-compatibility"),
        motion,
    );
    let rows: [(Icon, &str, &str); 4] = [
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
    let width = ui.available_width().min(660.0);
    ui.allocate_ui_with_layout(
        vec2(width, 0.0),
        egui::Layout::top_down(egui::Align::Min),
        |ui| {
            for (order, (icon, title, note)) in rows.into_iter().enumerate() {
                staged(ui, 2 + order, motion, |ui| {
                    let (rect, response) =
                        ui.allocate_exact_size(vec2(width, 54.0), Sense::hover());
                    let hover = glass::ease_out(ui.ctx().animate_bool_with_time(
                        response.id,
                        response.hovered(),
                        if motion { 0.16 } else { 0.0 },
                    ));
                    // Under the pointer a row leans in and its icon takes the
                    // Space's colour, so reading down the list has a place.
                    let rect = rect.translate(vec2(4.0 * hover, 0.0));
                    glass::paint(
                        ui.painter(),
                        rect,
                        &palette,
                        Glass::tier(Tier::Card)
                            .strength(0.5 + 0.3 * hover)
                            .no_shadow(),
                    );
                    let badge = pos2(rect.min.x + 27.0, rect.center().y);
                    ui.painter().circle_filled(
                        badge,
                        15.0,
                        theme::mix(palette.bg, colour, 0.14 + 0.22 * hover),
                    );
                    icons::draw_icon(
                        ui.painter(),
                        Rect::from_center_size(badge, egui::Vec2::splat(15.0 + 2.0 * hover)),
                        icon,
                        theme::mix(palette.text_muted, colour, 0.35 + 0.65 * hover),
                    );
                    ui.painter().text(
                        pos2(rect.min.x + 52.0, rect.center().y - 9.0),
                        Align2::LEFT_CENTER,
                        title,
                        FontId::proportional(13.0),
                        palette.text,
                    );
                    ui.painter().text(
                        pos2(rect.min.x + 52.0, rect.center().y + 9.0),
                        Align2::LEFT_CENTER,
                        note,
                        FontId::proportional(11.5),
                        palette.text_muted,
                    );
                });
                ui.add_space(8.0);
            }
            ui.add_space(4.0);
            staged(ui, 6, motion, |ui| {
                ui.label(
                    RichText::new(tr("setup-open-page-elsewhere"))
                        .size(11.5)
                        .color(palette.text_muted),
                );
            });
        },
    );
}

fn ready(ui: &mut Ui, chrome: &ChromeContext, body: Rect, colour: Color32, motion: bool) {
    let palette = chrome.palette;
    let name = if chrome.settings.first_space.trim().is_empty() {
        tr("common-home").to_owned()
    } else {
        chrome.settings.first_space.trim().to_owned()
    };
    ui.add_space((body.height() - 300.0).max(0.0) * 0.5);
    let (mark, _) = ui.allocate_exact_size(vec2(96.0, 96.0), Sense::hover());
    // The ring draws itself round while the arrow that brought the reader
    // here turns into a tick, and a burst of the Space's colour goes out.
    let elapsed = if motion {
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
    let centre = mark.center();
    burst(ui.painter(), centre, colour, palette.accent, elapsed);
    ui.painter().add(glass::shadow(
        Rect::from_center_size(centre, vec2(56.0, 56.0)),
        28.0,
        colour.gamma_multiply(0.45 * ring),
        24.0,
        glass::Inner::Under,
    ));
    ui.painter()
        .circle_filled(centre, 34.0, theme::mix(palette.bg, colour, 0.35 * ring));
    let arc: Vec<Pos2> = (0..=64)
        .map(|segment| {
            let angle =
                -std::f32::consts::FRAC_PI_2 + segment as f32 / 64.0 * std::f32::consts::TAU * ring;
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
    ui.add_space(22.0);
    staged(ui, 1, motion, |ui| {
        ui.label(
            RichText::new(crate::l10n::message(
                "setup-space-ready",
                [("name", name.as_str().into())],
            ))
            .size(30.0)
            .color(palette.text),
        );
    });
    ui.add_space(12.0);
    staged(ui, 2, motion, |ui| {
        ui.allocate_ui_with_layout(
            vec2(520.0, 0.0),
            egui::Layout::top_down(egui::Align::Center),
            |ui| {
                ui.label(
                    RichText::new(tr("setup-change-layout-and-accent"))
                        .size(13.5)
                        .color(palette.text_muted),
                );
            },
        );
    });
    ui.add_space(20.0);
    summary(ui, chrome, colour, motion);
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
fn summary(ui: &mut Ui, chrome: &ChromeContext, colour: Color32, motion: bool) {
    let palette = chrome.palette;
    let name = chrome.settings.first_space.trim();
    let name = if name.is_empty() {
        tr("common-home")
    } else {
        name
    };
    let mut chips: Vec<(Icon, &str, Option<Color32>, Step)> = Vec::new();
    if !SKIP_LOOK && let Some(preset) = chrome.settings.appearance.preset {
        chips.push((Icon::Palette, preset.label(), None, Step::Look));
    }
    chips.push((Icon::Folder, name, Some(colour), Step::Space));
    if let Some((_, ground)) = super::settings_page::grounds(&palette)
        .into_iter()
        .find(|(ground, _)| *ground == chrome.settings.appearance.ground)
    {
        chips.push((Icon::Stack, ground, None, Step::Base));
    }
    chips.push((
        Icon::Sidebar,
        chrome.settings.layout.label(),
        None,
        Step::Layout,
    ));

    let font = FontId::proportional(12.5);
    let widths: Vec<f32> = chips
        .iter()
        .map(|(_, label, _, _)| {
            let text = ui.painter().layout_no_wrap(
                (*label).to_owned(),
                font.clone(),
                Color32::PLACEHOLDER,
            );
            (text.size().x + 50.0).min(220.0)
        })
        .collect();
    const GAP: f32 = 10.0;
    let total = widths.iter().sum::<f32>() + GAP * (chips.len() - 1) as f32;
    let (row, _) = ui.allocate_exact_size(vec2(total, 34.0), Sense::hover());
    let mut x = row.min.x;
    for (order, ((icon, label, dot, step), width)) in chips.into_iter().zip(widths).enumerate() {
        let shown = reveal(ui, 3 + order, motion);
        let rect = Rect::from_min_size(pos2(x, row.min.y + 8.0 * (1.0 - shown)), vec2(width, 34.0));
        x += width + GAP;
        let response = ui
            .interact(
                rect,
                Id::unique("heion_setup_chip").with(order),
                Sense::click(),
            )
            .on_hover_cursor(CursorIcon::PointingHand);
        let hover = glass::ease_out(ui.ctx().animate_bool_with_time(
            response.id,
            response.hovered(),
            if motion { 0.14 } else { 0.0 },
        ));
        let mut painter = ui.painter().clone();
        painter.multiply_opacity(shown);
        let rect = rect.translate(vec2(0.0, -2.0 * hover));
        glass::paint(
            &painter,
            rect,
            &palette,
            Glass::tier(Tier::Pill).strength(0.6 + 0.3 * hover),
        );
        let ink = theme::mix(palette.text_muted, palette.text, hover);
        icons::draw_icon(
            &painter,
            Rect::from_center_size(pos2(rect.min.x + 20.0, rect.center().y), vec2(14.0, 14.0)),
            icon,
            dot.unwrap_or(ink),
        );
        let text = painter.layout_no_wrap(label.to_owned(), font.clone(), palette.text);
        painter
            .with_clip_rect(rect.shrink2(vec2(14.0, 0.0)))
            .galley(
                pos2(rect.min.x + 34.0, rect.center().y - text.size().y * 0.5),
                text,
                palette.text,
            );
        response
            .widget_info(|| egui::WidgetInfo::labeled(egui::accesskit::Role::Button, true, label));
        if response.clicked() {
            go(&ui.ctx().clone(), step.index());
        }
    }
}

/// The app's name, Skip, and the stepper: one segment per step, filling as
/// the setup moves, each one a way back to its step.
fn header(
    ui: &mut Ui,
    chrome: &mut ChromeContext,
    actions: &mut Vec<UiAction>,
    card: Rect,
    at: f32,
    now: u8,
    colour: Color32,
) {
    let palette = chrome.palette;
    let top = card.min.y + 26.0;
    if let Some(texture) = super::application_icon(ui, palette.dark) {
        egui::Image::new((texture.id(), vec2(18.0, 18.0))).paint_at(
            ui,
            Rect::from_min_size(pos2(card.min.x + PAD, top - 9.0), vec2(18.0, 18.0)),
        );
    }
    ui.painter().text(
        pos2(card.min.x + PAD + 26.0, top),
        Align2::LEFT_CENTER,
        heion_core::APP_NAME,
        FontId::proportional(13.0),
        palette.text,
    );
    if Step::at(now) != Step::Ready {
        let label = tr("setup-skip");
        let text = ui.painter().layout_no_wrap(
            label.to_owned(),
            FontId::proportional(12.5),
            palette.text_muted,
        );
        let rect = Rect::from_min_size(
            pos2(card.max.x - PAD - text.size().x - 16.0, top - 13.0),
            vec2(text.size().x + 16.0, 26.0),
        );
        let response = ui
            .interact(rect, Id::unique("heion_setup_skip"), Sense::click())
            .on_hover_cursor(CursorIcon::PointingHand);
        if response.hovered() {
            ui.painter().rect_filled(
                rect,
                palette.corner(Tier::Row),
                palette.text.gamma_multiply(0.06),
            );
        }
        let ink = if response.hovered() {
            palette.text
        } else {
            palette.text_muted
        };
        ui.painter()
            .galley(rect.center() - text.size() * 0.5, text, ink);
        response
            .widget_info(|| egui::WidgetInfo::labeled(egui::accesskit::Role::Button, true, label));
        if response.clicked() {
            finish(chrome, actions);
        }
    }

    const GAP: f32 = 6.0;
    let track = card.width() - 2.0 * PAD;
    let segment = (track - GAP * (STEPS - 1) as f32) / STEPS as f32;
    let bar_y = card.min.y + 54.0;
    for index in 0..STEPS {
        let x = card.min.x + PAD + index as f32 * (segment + GAP);
        let bar = Rect::from_min_size(pos2(x, bar_y), vec2(segment, 4.0));
        let fill = (at - index as f32 + 1.0).clamp(0.0, 1.0);
        let hit = Rect::from_min_max(pos2(x, bar_y - 8.0), pos2(x + segment, bar_y + 28.0));
        let label = Step::at(index).label();
        let response = ui
            .interact(
                hit,
                Id::unique("heion_setup_segment").with(index),
                Sense::click(),
            )
            .on_hover_cursor(CursorIcon::PointingHand);
        let radius = CornerRadius::same(2);
        ui.painter()
            .rect_filled(bar, radius, palette.text_muted.gamma_multiply(0.18));
        if fill > 0.0 {
            ui.painter().rect_filled(
                Rect::from_min_size(bar.min, vec2(segment * fill, bar.height())),
                radius,
                colour,
            );
        }
        let ink = if index == now {
            palette.text
        } else if response.hovered() {
            theme::mix(palette.text_muted, palette.text, 0.5)
        } else {
            palette
                .text_muted
                .gamma_multiply(if index < now { 0.9 } else { 0.6 })
        };
        // Each step's icon, turning into a tick once it is behind.
        let done = glass::ease_out(ui.ctx().animate_bool_with_time(
            response.id.with("done"),
            index < now,
            palette.material.animation,
        ));
        let slot =
            Rect::from_center_size(pos2(bar.min.x + 6.0, bar.max.y + 12.0), vec2(12.0, 12.0));
        if done < 1.0 {
            icons::draw_icon(
                ui.painter(),
                slot.shrink(2.0 * done),
                Step::at(index).icon(),
                if index == now { colour } else { ink }.gamma_multiply(1.0 - done),
            );
        }
        if done > 0.0 {
            icons::draw_icon(
                ui.painter(),
                Rect::from_center_size(slot.center(), slot.size() * (0.5 + 0.5 * done)),
                Icon::Check,
                colour.gamma_multiply(done),
            );
        }
        ui.painter().text(
            pos2(bar.min.x + 17.0, bar.max.y + 12.0),
            Align2::LEFT_CENTER,
            label,
            FontId::proportional(11.0),
            ink,
        );
        response.widget_info(|| {
            egui::WidgetInfo::selected(egui::Role::Button, true, index == now, label)
        });
        if response.clicked() {
            go(&ui.ctx().clone(), index);
        }
    }
}

/// Back, a hint, and the way forward.
fn footer(
    ui: &mut Ui,
    chrome: &mut ChromeContext,
    actions: &mut Vec<UiAction>,
    card: Rect,
    now: u8,
) {
    let palette = chrome.palette;
    let bar = Rect::from_min_max(pos2(card.min.x, card.max.y - FOOTER), card.max);
    ui.painter().hline(
        bar.x_range().shrink(PAD),
        bar.min.y,
        Stroke::new(1.0, palette.text_muted.gamma_multiply(0.12)),
    );
    let step = Step::at(now);
    let row = |ui: &mut Ui, rect: Rect, layout: egui::Layout| {
        ui.new_child(egui::UiBuilder::new().max_rect(rect).layout(layout))
    };
    let mut left = row(
        ui,
        Rect::from_min_size(
            pos2(bar.min.x + PAD, bar.center().y - 20.0),
            vec2(220.0, 40.0),
        ),
        egui::Layout::left_to_right(egui::Align::Center),
    );
    if step == Step::Ready {
        if pill(&mut left, &palette, tr("setup-start-over")).clicked() {
            go(&ui.ctx().clone(), 0);
        }
    } else if now > 0 && pill(&mut left, &palette, tr("common-back")).clicked() {
        go(&ui.ctx().clone(), now - 1);
    }

    // On the first step, a word about the grid behind the card instead:
    // the keys are easy to find, the dots answering the pointer less so.
    let hint = if now == 0 && palette.material.animation > 0.0 {
        tr("setup-grid-hint")
    } else {
        tr("setup-return-hint")
    };
    ui.painter().text(
        bar.center(),
        Align2::CENTER_CENTER,
        hint,
        FontId::proportional(11.5),
        palette.text_muted.gamma_multiply(0.7),
    );

    let mut right = row(
        ui,
        Rect::from_min_size(
            pos2(bar.max.x - PAD - 220.0, bar.center().y - 20.0),
            vec2(220.0, 40.0),
        ),
        egui::Layout::right_to_left(egui::Align::Center),
    );
    let label = match step {
        Step::Welcome => tr("setup-set-it-up"),
        Step::Ready => tr("setup-start-browsing"),
        _ if now + 2 == STEPS => tr("setup-finish"),
        _ => tr("setup-next"),
    };
    // The arrow on the way forward becomes a tick for the last of it.
    let ending = glass::ease_out(ui.ctx().animate_bool_with_time(
        Id::unique("heion_setup_ending"),
        now + 2 >= STEPS,
        palette.material.animation.max(0.0) * 1.4,
    ));
    if primary_pill(&mut right, &palette, label, ending).clicked() {
        advance(&ui.ctx().clone(), chrome, actions, now);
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

/// One preset, drawn as itself.
///
/// The swatch is a palette resolved from that preset rather than a picture of
/// one, so the row is five materials and not five descriptions of glass.
fn preset_card(ui: &mut Ui, palette: &Palette, preset: Preset, chosen: bool) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(vec2(150.0, 132.0), Sense::click());
    let lit = glass::ease_out(ui.ctx().animate_bool_with_time(
        response.id,
        chosen,
        palette.material.animation,
    ));
    let hover = glass::ease_out(ui.ctx().animate_bool_with_time(
        response.id.with("hover"),
        response.hovered(),
        palette.material.animation.min(0.14),
    ));
    let rect = rect.translate(vec2(0.0, -6.0 * lit.max(0.6 * hover)));
    glass::paint(
        ui.painter(),
        rect,
        palette,
        Glass::tier(Tier::Card)
            .strength(0.55 + 0.2 * hover + 0.45 * lit)
            .glow(palette.appearance.glow * lit),
    );
    selection_ring(ui.painter(), palette, rect, Tier::Card, lit);

    let mine = theme::resolve(
        chrome_theme(palette),
        palette.dark,
        theme::AccentColor::Custom(palette.accent.r(), palette.accent.g(), palette.accent.b()),
        &preset.appearance(),
    );
    let swatch = Rect::from_min_size(rect.min + vec2(12.0, 19.0), vec2(126.0, 56.0));
    preset_swatch(ui, &mine, swatch);

    ui.painter().text(
        pos2(rect.center().x, rect.min.y + 90.0),
        Align2::CENTER_CENTER,
        preset.label(),
        FontId::proportional(13.0),
        palette.text,
    );
    ui.painter().text(
        pos2(rect.center().x, rect.min.y + 110.0),
        Align2::CENTER_CENTER,
        preset_blurb(preset),
        FontId::proportional(10.5),
        palette.text_muted,
    );
    // Said on the card as well as in the paragraph above it. Somebody meeting
    // five equally-confident options has no way to tell which one the rest of
    // the browser was actually built and tested against, and finding out by
    // choosing wrong is a poor first ten minutes.
    if preset == Preset::Heion {
        let tag = Rect::from_center_size(pos2(rect.center().x, rect.min.y + 8.0), vec2(78.0, 15.0));
        ui.painter().rect_filled(
            tag,
            CornerRadius::same((tag.height() * 0.5) as u8),
            palette.accent.gamma_multiply(0.22),
        );
        ui.painter().text(
            tag.center(),
            Align2::CENTER_CENTER,
            "RECOMMENDED",
            FontId::proportional(8.0),
            theme::mix(palette.text, palette.accent, 0.5),
        );
    }
    check_badge(
        ui.painter(),
        palette,
        pos2(rect.max.x - 12.0, rect.min.y + 12.0),
        lit,
    );
    let response = response.on_hover_cursor(CursorIcon::PointingHand);
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::Role::RadioButton, true, chosen, preset.label())
    });
    response
}

/// The accent ring macOS draws round a chosen option.
fn selection_ring(painter: &egui::Painter, palette: &Palette, rect: Rect, tier: Tier, lit: f32) {
    if lit > 0.0 {
        painter.rect_stroke(
            rect.shrink(1.0),
            palette.corner(tier),
            Stroke::new(2.0, palette.accent.gamma_multiply(lit)),
            egui::StrokeKind::Inside,
        );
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

/// What each preset is, in four words. The long form is its `note`, which the
/// Appearance page has room for and a 150pt card does not.
fn preset_blurb(preset: Preset) -> &'static str {
    match preset {
        Preset::Heion => tr("setup-quiet-settled-finished"),
        Preset::Candy => tr("setup-frosted-lit-colourful"),
        Preset::Flat => tr("setup-no-blur-no-sheen-square"),
        Preset::LiquidGlass if cfg!(target_os = "macos") => {
            tr("setup-native-glass-on-supported-macs")
        },
        Preset::LiquidGlass => tr("setup-frosted-glass-everywhere"),
        Preset::Material => tr("setup-generous-corners-no-glass"),
    }
}

fn chrome_theme(palette: &Palette) -> theme::ThemeMode {
    if palette.dark {
        theme::ThemeMode::Dark
    } else {
        theme::ThemeMode::Light
    }
}

/// A card, an input and a strip of chrome, small. Between them they show the
/// fill, the sheen, the edge and the corners, which is the whole of what
/// separates one preset from another.
fn preset_swatch(ui: &Ui, palette: &Palette, rect: Rect) {
    let painter = ui.painter().with_clip_rect(rect);
    let radius = CornerRadius::same(palette.radius(Tier::Card));
    painter.rect_filled(rect, radius, theme::mix(palette.bg, palette.accent, 0.45));
    let chrome = Rect::from_min_max(rect.min, pos2(rect.min.x + 34.0, rect.max.y));
    painter.rect_filled(chrome, radius, palette.bg.gamma_multiply(0.85));
    glass::paint(
        &painter,
        Rect::from_min_size(chrome.min + vec2(4.0, 6.0), vec2(26.0, 9.0)),
        palette,
        Glass::of(Surface::Input).no_shadow(),
    );
    glass::paint(
        &painter,
        Rect::from_min_size(chrome.min + vec2(4.0, 19.0), vec2(26.0, 9.0)),
        palette,
        Glass::tier(Tier::Row)
            .tint(palette.active)
            .glow(palette.appearance.glow)
            .no_shadow(),
    );
    glass::paint(
        &painter,
        Rect::from_min_size(
            pos2(chrome.max.x + 8.0, rect.min.y + 12.0),
            vec2(74.0, 20.0),
        ),
        palette,
        Glass::of(Surface::Card),
    );
    glass::paint(
        &painter,
        Rect::from_min_size(
            pos2(chrome.max.x + 8.0, rect.min.y + 38.0),
            vec2(74.0, 14.0),
        ),
        palette,
        Glass::of(Surface::Input),
    );
}

/// Sketch the layout at the size of an onboarding card.
///
/// `acting`, from 0 to 1, plays the layout's one move: another tab chosen in
/// the sidebar, or the full page's controls sliding in from the edge.
fn layout_sketch(ui: &Ui, palette: &Palette, rect: Rect, option: Layout, acting: f32) {
    let painter = ui.painter();
    let radius = CornerRadius::same(palette.radius(Tier::Control));
    let window = palette.bg.gamma_multiply(0.6);
    let ink = palette.text_muted.gamma_multiply(0.35);
    let faint = palette.text_muted.gamma_multiply(0.18);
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
            2.0,
            color.gamma_multiply(0.85),
        );
    }
    let page = match option {
        Layout::Sidebar => {
            let column = Rect::from_min_max(
                pos2(rect.min.x + 6.0, rect.min.y + 16.0),
                pos2(rect.min.x + 50.0, rect.max.y - 6.0),
            );
            let tab = |row: f32| {
                Rect::from_min_size(
                    pos2(column.min.x, column.min.y + row * 11.0),
                    vec2(column.width(), 8.0),
                )
            };
            for row in 0..4 {
                bar(tab(row as f32), ink);
            }
            // The selection slides to the next tab rather than jumping.
            bar(tab(acting * 2.0), palette.accent.gamma_multiply(0.7));
            Rect::from_min_max(
                pos2(column.max.x + 6.0, rect.min.y + 6.0),
                rect.max - vec2(6.0, 6.0),
            )
        },
        Layout::FullPage => {
            // The edge that reveals the controls when the pointer reaches it.
            painter.rect_filled(
                Rect::from_min_size(rect.min + vec2(2.0, 22.0), vec2(2.5, rect.height() - 34.0)),
                palette.corner(Tier::Hairline),
                palette.accent,
            );
            Rect::from_min_max(rect.min + vec2(10.0, 16.0), rect.max - vec2(6.0, 6.0))
        },
    };
    painter.rect_filled(page, CornerRadius::same(3), faint);
    let line = |y: f32, width: f32, color: Color32| {
        bar(
            Rect::from_min_size(pos2(page.min.x + 6.0, page.min.y + y), vec2(width, 4.0)),
            color,
        );
    };
    let span = page.width() - 12.0;
    line(7.0, span * 0.55, ink);
    for (row, fraction) in [0.95, 0.85, 0.9, 0.6].into_iter().enumerate() {
        line(
            18.0 + row as f32 * 8.0,
            span * fraction,
            faint.gamma_multiply(1.6),
        );
    }
    if option == Layout::FullPage && acting > 0.0 {
        // The controls, floating over the page from the edge.
        let width = 46.0;
        let panel = Rect::from_min_size(
            pos2(rect.min.x + 4.0 - width * (1.0 - acting), rect.min.y + 16.0),
            vec2(width, rect.height() - 22.0),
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
                    pos2(panel.min.x + 5.0, panel.min.y + 6.0 + row as f32 * 10.0),
                    vec2(width - 10.0, 6.0),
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

fn pill(ui: &mut Ui, palette: &Palette, label: &str) -> egui::Response {
    crate::widgets::label_button(ui, palette, label, 42.0, 46.0, false)
}

/// The way forward, in the accent colour, like a default button in AppKit.
///
/// It carries an arrow after its label that turns into a tick as `ending`
/// goes from 0 to 1, and leans forward under the pointer.
fn primary_pill(ui: &mut Ui, palette: &Palette, label: &str, ending: f32) -> egui::Response {
    let font = egui::FontId::proportional(13.0);
    let text = ui
        .painter()
        .layout_no_wrap(label.to_owned(), font, Color32::PLACEHOLDER);
    const GLYPH: f32 = 16.0;
    let (rect, response) = ui.allocate_exact_size(
        vec2((text.size().x + 46.0 + GLYPH + 6.0).max(96.0), 42.0),
        egui::Sense::click(),
    );
    let response = response.on_hover_cursor(CursorIcon::PointingHand);
    let enabled = ui.is_enabled();
    let lift = ui.ctx().animate_bool_with_time(
        response.id.with("hover"),
        enabled && response.hovered(),
        0.12,
    );
    let mut fill = theme::mix(palette.accent, Color32::WHITE, 0.10 * lift);
    if enabled && response.is_pointer_button_down_on() {
        fill = theme::mix(palette.accent, Color32::BLACK, 0.12);
    }
    let corner = palette.corner(Tier::Control);
    ui.painter().rect_filled(
        rect,
        corner,
        fill.gamma_multiply(if enabled { 1.0 } else { 0.45 }),
    );
    let ink = palette.ink_on(fill).0;
    if enabled && response.has_focus() {
        ui.painter().rect_stroke(
            rect.expand(2.5),
            corner,
            egui::Stroke::new(2.0, palette.accent.gamma_multiply(0.5)),
            egui::StrokeKind::Outside,
        );
    }
    let content = text.size().x + 6.0 + GLYPH;
    let left = rect.center().x - content * 0.5;
    let glyph = Rect::from_min_size(
        pos2(
            left + text.size().x + 6.0 + 2.5 * lift * (1.0 - ending),
            rect.center().y - GLYPH * 0.5,
        ),
        vec2(GLYPH, GLYPH),
    );
    ui.painter()
        .galley(pos2(left, rect.center().y - text.size().y * 0.5), text, ink);
    morphicons::draw(
        ui.painter(),
        glyph,
        &morphicons::ONWARD,
        &morphicons::DONE,
        ending,
        ink,
    );
    response
        .widget_info(|| egui::WidgetInfo::labeled(egui::accesskit::Role::Button, enabled, label));
    response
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
