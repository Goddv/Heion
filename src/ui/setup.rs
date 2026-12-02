//! First run.
//!
//! First-run choices use the same settings as the browser chrome.
//!
use crate::l10n::text as tr;
use egui::{
    Align2, Color32, CornerRadius, CursorIcon, FontId, Frame, Id, Rect, RichText, Sense, TextEdit,
    Ui, pos2, vec2,
};

use crate::glass::{self, Glass};
use crate::icons::{self, Icon};
use crate::settings::Layout;
use crate::theme::{self, Palette, Preset, Surface, Tier};

use super::{ChromeContext, UiAction};

const NATIVE_MATERIAL: bool = cfg!(target_os = "macos");
/// The welcome screen, the questions, and the final screen.
const STEPS: u8 = if NATIVE_MATERIAL { 5 } else { 6 };
/// A full-window change is allowed to take longer than a hover. The chrome's
/// own settle time would be a cut at this size.
const SLIDE: f32 = 0.42;
/// How far a panel is offset when it is one step away.
const SHIFT: f32 = 60.0;

/// Where the setup has got to, and which way it is going.
fn step(ctx: &egui::Context, animation: f32) -> f32 {
    let duration = if animation > 0.0 { SLIDE } else { 0.0 };
    ctx.animate_value_with_time(Id::unique("heion_setup_at"), target(ctx) as f32, duration)
}

fn target(ctx: &egui::Context) -> u8 {
    ctx.data(|data| data.get_temp::<u8>(Id::unique("heion_setup_step")))
        .or_else(crate::shot::setup_step)
        .unwrap_or(0)
        .min(STEPS - 1)
}

/// Move to a step, once per frame.
///
/// egui can run a frame's layout pass twice with the same input when a
/// widget's size changes. Next and Back move relative to the current step,
/// so the repeat pass would answer the same click again and skip a step.
fn go(ctx: &egui::Context, to: u8) {
    let frame = ctx.cumulative_frame_nr();
    let moved = Id::unique("heion_setup_moved");
    if ctx.data(|data| data.get_temp::<u64>(moved)) == Some(frame) {
        return;
    }
    ctx.data_mut(|data| {
        data.insert_temp(moved, frame);
        data.insert_temp(Id::unique("heion_setup_step"), to.min(STEPS - 1));
    });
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
    let accent = palette.accent;
    root.painter()
        .rect_filled(window, CornerRadius::ZERO, palette.bg);

    let at = step(&ctx, palette.material.animation);
    let now = target(&ctx);
    // Only the neighbours are drawn. A panel two steps away is off screen and
    // has nothing to contribute but widget ids.
    for index in 0..STEPS {
        let offset = index as f32 - at;
        if offset.abs() >= 1.0 {
            continue;
        }
        let here = index == now;
        // Sixty points, not six hundred. A panel that crosses most of the
        // window on its way past reads as a slide *show*; the design moves
        // each one a short distance and lets the opacity do the rest, which
        // is why it can afford 0.42s without feeling slow.
        let body = Rect::from_min_max(
            pos2(window.min.x, window.min.y),
            pos2(window.max.x, window.max.y - 78.0),
        )
        .translate(vec2(-offset * SHIFT, 0.0));
        let mut ui = root.new_child(
            egui::UiBuilder::new()
                .max_rect(body)
                .layout(egui::Layout::top_down(egui::Align::Center)),
        );
        ui.multiply_opacity((1.0 - offset.abs()).clamp(0.0, 1.0));
        if !here {
            // Halfway past is not something to answer.
            ui.disable();
        }
        panel(&mut ui, chrome, actions, index, body, accent);
    }

    footer(root, chrome, actions, window, now, accent);
    true
}

fn panel(
    ui: &mut Ui,
    chrome: &mut ChromeContext,
    actions: &mut Vec<UiAction>,
    index: u8,
    body: Rect,
    accent: Color32,
) {
    let index = index + u8::from(NATIVE_MATERIAL && index > 0);
    match index {
        0 => welcome(ui, chrome, actions, body),
        1 => material(ui, chrome, actions, body),
        2 => space(ui, chrome, actions, body, accent),
        3 => layout(ui, chrome, actions, body),
        4 => limits(ui, chrome, body),
        _ => ready(ui, chrome, actions, body, accent),
    }
}

/// The kicker, title and subtitle every question shares.
fn heading(ui: &mut Ui, palette: &Palette, accent: Color32, kicker: &str, title: &str, sub: &str) {
    if !NATIVE_MATERIAL {
        ui.label(
            RichText::new(kicker.to_uppercase())
                .size(10.5)
                .strong()
                .color(accent),
        );
        ui.add_space(14.0);
    }
    ui.label(RichText::new(title).size(34.0).color(palette.text));
    ui.add_space(12.0);
    ui.allocate_ui_with_layout(
        vec2(520.0, 0.0),
        egui::Layout::top_down(egui::Align::Center),
        |ui| {
            ui.label(RichText::new(sub).size(13.5).color(palette.text_muted));
        },
    );
    ui.add_space(26.0);
}

fn welcome(ui: &mut Ui, chrome: &mut ChromeContext, actions: &mut Vec<UiAction>, body: Rect) {
    let palette = chrome.palette;
    ui.add_space((body.height() - 345.0).max(0.0) * 0.5);
    if let Some(icon) = super::application_icon(ui, palette.dark) {
        ui.image((icon.id(), vec2(112.0, 112.0)));
    }
    ui.add_space(30.0);
    ui.label(
        RichText::new(heion_core::APP_NAME)
            .size(52.0)
            .color(palette.text),
    );
    ui.add_space(16.0);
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
    ui.add_space(12.0);
    if chrome.native_glass.window_backdrop {
        ui.label(RichText::new(tr("setup-system-glass")).color(palette.text_muted));
        ui.add_space(12.0);
    }
    super::language_picker(ui, chrome.settings, actions);
}

fn material(ui: &mut Ui, chrome: &mut ChromeContext, actions: &mut Vec<UiAction>, body: Rect) {
    let palette = chrome.palette;
    ui.add_space((body.height() - 340.0).max(0.0) * 0.5);
    heading(
        ui,
        &palette,
        theme::workspace_color_from(0, chrome.settings.space_colour),
        tr("setup-step-1-of-4"),
        tr("setup-pick-how-it-should-feel"),
        tr("setup-this-is-one-material-and-every-surface"),
    );
    ui.horizontal_wrapped(|ui| {
        // Centred by hand: `horizontal_wrapped` starts at the left edge, and a
        // row of five cards hugging one side of a window this wide reads as a
        // mistake rather than as a choice.
        let width = 150.0 * 5.0 + ui.spacing().item_spacing.x * 4.0;
        ui.add_space(((ui.available_width() - width) * 0.5).max(0.0));
        for preset in Preset::ALL {
            let chosen = chrome.settings.appearance.preset == Some(preset);
            if preset_card(ui, &palette, preset, chosen).clicked() && !chosen {
                chrome.settings.appearance = preset.appearance();
                actions.push(UiAction::SettingsChanged);
            }
        }
    });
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
    glass::paint(
        ui.painter(),
        rect.translate(vec2(0.0, -6.0 * lit)),
        palette,
        Glass::tier(Tier::Card)
            .strength(0.55 + 0.45 * lit)
            .glow(palette.appearance.glow * lit),
    );
    let rect = rect.translate(vec2(0.0, -6.0 * lit));

    let mine = theme::resolve(
        chrome_theme(palette),
        palette.dark,
        theme::AccentColor::Lavender,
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
    response.on_hover_cursor(CursorIcon::PointingHand)
}

/// What each preset is, in four words. The long form is its `note`, which the
/// Appearance page has room for and a 150pt card does not.
fn preset_blurb(preset: Preset) -> &'static str {
    match preset {
        Preset::Heion => tr("setup-quiet-settled-finished"),
        Preset::Candy => tr("setup-frosted-lit-colourful"),
        Preset::Flat => tr("setup-no-blur-no-sheen-square"),
        Preset::LiquidGlass => tr("setup-native-glass-on-supported-macs"),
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

fn space(
    ui: &mut Ui,
    chrome: &mut ChromeContext,
    actions: &mut Vec<UiAction>,
    body: Rect,
    accent: Color32,
) {
    let palette = chrome.palette;
    ui.add_space((body.height() - 300.0).max(0.0) * 0.5);
    heading(
        ui,
        &palette,
        accent,
        tr("setup-step-2-of-4"),
        tr("setup-name-your-first-space"),
        tr("setup-spaces-description"),
    );
    ui.allocate_ui_with_layout(
        vec2(320.0, 0.0),
        egui::Layout::top_down(egui::Align::Center),
        |ui| {
            let field = Rect::from_min_size(ui.cursor().min, vec2(320.0, 40.0));
            glass::paint(ui.painter(), field, &palette, Glass::of(Surface::Input));
            let mut editor = ui.new_child(
                egui::UiBuilder::new()
                    .max_rect(field.shrink2(vec2(14.0, 0.0)))
                    .layout(egui::Layout::left_to_right(egui::Align::Center)),
            );
            if editor
                .add(
                    TextEdit::singleline(&mut chrome.settings.first_space)
                        .frame(Frame::NONE)
                        .font(FontId::proportional(15.0))
                        .text_color(palette.text)
                        .hint_text(RichText::new(tr("common-home")).color(palette.text_muted))
                        .desired_width(f32::INFINITY),
                )
                .lost_focus()
            {
                actions.push(UiAction::SettingsChanged);
            }
            ui.advance_cursor_after_rect(field);
            ui.add_space(18.0);

            ui.horizontal(|ui| {
                ui.add_space(((ui.available_width() - 5.0 * 34.0) * 0.5).max(0.0));
                for index in 0..theme::WORKSPACE_COLORS.len() {
                    let chosen = chrome.settings.space_colour == index;
                    let (dot, response) = ui.allocate_exact_size(vec2(34.0, 34.0), Sense::click());
                    let lit = glass::ease_out(ui.ctx().animate_bool_with_time(
                        response.id,
                        chosen,
                        palette.material.animation,
                    ));
                    let colour = theme::workspace_color(index);
                    if lit > 0.0 {
                        ui.painter().add(glass::shadow(
                            Rect::from_center_size(dot.center(), vec2(22.0, 22.0)),
                            11.0,
                            colour.gamma_multiply(0.7 * lit),
                            10.0,
                            glass::Inner::Under,
                        ));
                    }
                    ui.painter()
                        .circle_filled(dot.center(), 9.0 + 2.0 * lit, colour);
                    // A clear ring, as macOS marks the chosen swatch, so the
                    // choice reads without relying on the glow alone.
                    if lit > 0.0 {
                        ui.painter().circle_stroke(
                            dot.center(),
                            14.5,
                            egui::Stroke::new(2.0, palette.text.gamma_multiply(0.85 * lit)),
                        );
                    }
                    if response.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                        chrome.settings.space_colour = index;
                        actions.push(UiAction::SettingsChanged);
                    }
                }
            });
            ui.add_space(14.0);
            ui.label(
                RichText::new(tr("setup-spaces-color-note"))
                    .size(11.5)
                    .color(palette.text_muted),
            );
        },
    );
}

fn layout(ui: &mut Ui, chrome: &mut ChromeContext, actions: &mut Vec<UiAction>, body: Rect) {
    let palette = chrome.palette;
    ui.add_space((body.height() - 300.0).max(0.0) * 0.5);
    heading(
        ui,
        &palette,
        theme::workspace_color_from(0, chrome.settings.space_colour),
        tr("setup-step-3-of-4"),
        tr("setup-choose-a-layout"),
        tr("setup-switch-between-layouts"),
    );
    const CARD: egui::Vec2 = vec2(200.0, 160.0);
    const INSET: f32 = 14.0;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 14.0;
        let width = CARD.x * Layout::ALL.len() as f32 + ui.spacing().item_spacing.x;
        ui.add_space(((ui.available_width() - width) * 0.5).max(0.0));
        for option in Layout::ALL {
            let chosen = chrome.settings.layout == option;
            let (rect, response) = ui.allocate_exact_size(CARD, Sense::click());
            let lit = glass::ease_out(ui.ctx().animate_bool_with_time(
                response.id,
                chosen,
                palette.material.animation,
            ));
            let hover = glass::ease_out(ui.ctx().animate_bool_with_time(
                response.id.with("hover"),
                response.hovered(),
                0.12,
            ));
            glass::paint(
                ui.painter(),
                rect,
                &palette,
                Glass::tier(Tier::Card)
                    .strength(0.55 + 0.3 * hover + 0.45 * lit)
                    .glow(palette.appearance.glow * lit),
            );
            // The chosen card carries the accent ring macOS uses for a
            // selected option, so the choice reads at a glance.
            if lit > 0.0 {
                ui.painter().rect_stroke(
                    rect.shrink(1.0),
                    palette.corner(Tier::Card),
                    egui::Stroke::new(2.0, palette.accent.gamma_multiply(lit)),
                    egui::StrokeKind::Inside,
                );
            }
            layout_sketch(
                ui,
                &palette,
                Rect::from_min_size(
                    rect.min + vec2(INSET, INSET),
                    vec2(CARD.x - 2.0 * INSET, 78.0),
                ),
                option,
            );
            ui.painter().text(
                pos2(rect.center().x, rect.min.y + 112.0),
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
                pos2(rect.center().x - note.size().x * 0.5, rect.min.y + 124.0),
                note,
                palette.text_muted,
            );
            if response.on_hover_cursor(CursorIcon::PointingHand).clicked() && !chosen {
                chrome.settings.layout = option;
                actions.push(UiAction::SettingsChanged);
            }
        }
    });
}

/// Sketch the layout at the size of an onboarding card.
fn layout_sketch(ui: &Ui, palette: &Palette, rect: Rect, option: Layout) {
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
            for row in 0..4 {
                let tab = Rect::from_min_size(
                    pos2(column.min.x, column.min.y + row as f32 * 11.0),
                    vec2(column.width(), 8.0),
                );
                let color = if row == 0 {
                    palette.accent.gamma_multiply(0.7)
                } else {
                    ink
                };
                bar(tab, color);
            }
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
}

fn limits(ui: &mut Ui, chrome: &ChromeContext, body: Rect) {
    let palette = chrome.palette;
    ui.add_space((body.height() - 330.0).max(0.0) * 0.5);
    heading(
        ui,
        &palette,
        theme::workspace_color_from(0, chrome.settings.space_colour),
        tr("setup-step-4-of-4"),
        tr("setup-before-you-start"),
        tr("setup-platform-compatibility"),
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
    ui.allocate_ui_with_layout(
        vec2(560.0, 0.0),
        egui::Layout::top_down(egui::Align::Min),
        |ui| {
            for (icon, title, body) in rows {
                let (rect, _) = ui.allocate_exact_size(vec2(560.0, 54.0), Sense::hover());
                glass::paint(
                    ui.painter(),
                    rect,
                    &palette,
                    Glass::tier(Tier::Card).strength(0.5).no_shadow(),
                );
                icons::draw_icon(
                    ui.painter(),
                    Rect::from_center_size(
                        pos2(rect.min.x + 22.0, rect.center().y),
                        vec2(15.0, 15.0),
                    ),
                    icon,
                    palette.text_muted,
                );
                ui.painter().text(
                    pos2(rect.min.x + 42.0, rect.center().y - 9.0),
                    Align2::LEFT_CENTER,
                    title,
                    FontId::proportional(13.0),
                    palette.text,
                );
                ui.painter().text(
                    pos2(rect.min.x + 42.0, rect.center().y + 9.0),
                    Align2::LEFT_CENTER,
                    body,
                    FontId::proportional(11.5),
                    palette.text_muted,
                );
                ui.add_space(8.0);
            }
            ui.add_space(6.0);
            ui.label(
                RichText::new(tr("setup-open-page-elsewhere"))
                    .size(11.5)
                    .color(palette.text_muted),
            );
        },
    );
}

fn ready(
    ui: &mut Ui,
    chrome: &mut ChromeContext,
    actions: &mut Vec<UiAction>,
    body: Rect,
    accent: Color32,
) {
    let palette = chrome.palette;
    let name = if chrome.settings.first_space.trim().is_empty() {
        tr("common-home").to_owned()
    } else {
        chrome.settings.first_space.trim().to_owned()
    };
    ui.add_space((body.height() - 260.0).max(0.0) * 0.5);
    let (mark, _) = ui.allocate_exact_size(vec2(60.0, 60.0), Sense::hover());
    ui.painter().rect_filled(
        mark,
        CornerRadius::same(palette.radius(Tier::Window)),
        theme::mix(palette.bg, accent, 0.45),
    );
    icons::draw_icon(
        ui.painter(),
        Rect::from_center_size(mark.center(), vec2(26.0, 26.0)),
        Icon::Check,
        palette.text,
    );
    ui.add_space(24.0);
    ui.label(
        RichText::new(crate::l10n::message(
            "setup-space-ready",
            [("name", name.as_str().into())],
        ))
        .size(34.0)
        .color(palette.text),
    );
    ui.add_space(12.0);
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
    ui.add_space(28.0);
    ui.horizontal(|ui| {
        // Centred by measuring both labels the way the pills size themselves,
        // so translations of any length stay in the middle.
        let gap = 10.0;
        ui.spacing_mut().item_spacing.x = 0.0;
        let width = pill_width(ui, tr("setup-start-over"), 46.0, 0.0)
            + gap
            + pill_width(ui, tr("setup-start-browsing"), 46.0, 96.0);
        ui.add_space(((ui.available_width() - width) * 0.5).max(0.0));
        if pill(ui, &palette, tr("setup-start-over")).clicked() {
            go(ui.ctx(), 0);
        }
        ui.add_space(gap);
        if primary_pill(ui, &palette, tr("setup-start-browsing")).clicked() {
            finish(chrome, actions);
        }
    });
}

/// How wide a pill with `label` comes out, with `padding` around the text and
/// at least `min` across.
fn pill_width(ui: &Ui, label: &str, padding: f32, min: f32) -> f32 {
    let text = ui.painter().layout_no_wrap(
        label.to_owned(),
        egui::FontId::proportional(13.0),
        Color32::PLACEHOLDER,
    );
    (text.size().x + padding).max(min)
}

fn pill(ui: &mut Ui, palette: &Palette, label: &str) -> egui::Response {
    crate::widgets::label_button(ui, palette, label, 42.0, 46.0, false)
}

/// The way forward, in the accent colour, like a default button in AppKit.
fn primary_pill(ui: &mut Ui, palette: &Palette, label: &str) -> egui::Response {
    let font = egui::FontId::proportional(13.0);
    let text = ui
        .painter()
        .layout_no_wrap(label.to_owned(), font, Color32::PLACEHOLDER);
    let (rect, response) = ui.allocate_exact_size(
        vec2((text.size().x + 46.0).max(96.0), 42.0),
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
    ui.painter()
        .galley(rect.center() - text.size() * 0.5, text, ink);
    response
        .widget_info(|| egui::WidgetInfo::labeled(egui::accesskit::Role::Button, enabled, label));
    response
}

/// Back, the dots, and forward.
fn footer(
    root: &mut Ui,
    chrome: &mut ChromeContext,
    actions: &mut Vec<UiAction>,
    window: Rect,
    now: u8,
    accent: Color32,
) {
    let palette = chrome.palette;
    let bar = Rect::from_min_max(pos2(window.min.x, window.max.y - 78.0), window.max);
    let mut ui = root.new_child(egui::UiBuilder::new().max_rect(bar));

    // The dots, always — they say how long this is, which is most of what
    // makes a reader willing to start it.
    // Lay the markers out by their real widths, so the stretched current one
    // pushes its neighbours aside instead of running into them.
    const DOT: f32 = 6.0;
    const CURRENT: f32 = 18.0;
    const GAP: f32 = 6.0;
    let widths: Vec<f32> = (0..STEPS)
        .map(|index| {
            ui.ctx().animate_value_with_time(
                Id::unique("heion_setup_dot_width").with(index),
                if index == now { CURRENT } else { DOT },
                0.2,
            )
        })
        .collect();
    let total = widths.iter().sum::<f32>() + GAP * (STEPS as f32 - 1.0);
    let mut x = bar.center().x - total / 2.0;
    for (index, &width) in widths.iter().enumerate() {
        let index = index as u8;
        let on = index == now;
        let dot = Rect::from_min_size(pos2(x, bar.center().y - DOT / 2.0), vec2(width, DOT));
        x += width + GAP;
        let response = ui.interact(
            dot,
            Id::unique("heion_setup_dot").with(index),
            Sense::click(),
        );
        ui.painter().rect_filled(
            dot,
            // Half the dot's own height. A step marker is a capsule that
            // stretches when it is the current one; the ladder has nothing to
            // say about it.
            CornerRadius::same((dot.height() * 0.5) as u8),
            if on {
                accent
            } else {
                palette.text_muted.gamma_multiply(0.35)
            },
        );
        if response.on_hover_cursor(CursorIcon::PointingHand).clicked() {
            go(&ui.ctx().clone(), index);
        }
    }

    // The welcome screen has one button and it is in the middle of the panel;
    // a Back and a Next under it would be two ways to do the same nothing.
    if now == 0 {
        let mut middle = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(Rect::from_center_size(
                    pos2(bar.center().x, bar.min.y - 46.0),
                    vec2(bar.width(), 44.0),
                ))
                .layout(egui::Layout::top_down(egui::Align::Center)),
        );
        if primary_pill(&mut middle, &palette, tr("setup-set-it-up")).clicked() {
            go(&ui.ctx().clone(), 1);
        }
        if !NATIVE_MATERIAL {
            middle.label(
                RichText::new(tr("setup-four-questions-about-a-minute"))
                    .size(11.5)
                    .color(palette.text_muted),
            );
        }
        return;
    }

    let mut left = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(Rect::from_min_size(
                pos2(bar.min.x + 26.0, bar.center().y - 21.0),
                vec2(200.0, 42.0),
            ))
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
    );
    if pill(&mut left, &palette, tr("common-back")).clicked() {
        go(&ui.ctx().clone(), now.saturating_sub(1));
    }

    if now + 1 < STEPS {
        let mut right = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(Rect::from_min_size(
                    pos2(bar.max.x - 226.0, bar.center().y - 21.0),
                    vec2(200.0, 42.0),
                ))
                .layout(egui::Layout::right_to_left(egui::Align::Center)),
        );
        let last = now + 2 == STEPS;
        if primary_pill(
            &mut right,
            &palette,
            if last {
                tr("setup-finish")
            } else {
                tr("setup-next")
            },
        )
        .clicked()
        {
            go(&ui.ctx().clone(), now + 1);
        }
    }
    let _ = actions;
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
