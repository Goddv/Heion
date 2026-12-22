//! Settings › Appearance: theme, base, accent and motion.

use super::*;
use crate::rim;
use crate::widgets::Controls as _;

pub(crate) fn settings_appearance(
    ui: &mut Ui,
    chrome: &mut ChromeContext,
    palette: &Palette,
    actions: &mut Vec<UiAction>,
) {
    settings_section(ui, palette, tr("common-theme"), |ui| {
        if choose(
            ui,
            palette,
            &mut chrome.settings.theme,
            &ThemeMode::ALL,
            |mode| mode.label(),
        ) {
            actions.push(UiAction::SettingsChanged);
        }
        note(
            ui,
            palette,
            tr("settings-auto-follows-the-system-appearance-and-day"),
        );
        ui.add_space(12.0);
        subhead(ui, palette, tr("settings-base"));
        ui.add_space(4.0);
        let base = chrome.settings.appearance.base;
        let card = base_card_width(ui.available_width(), theme::BaseKind::ALL.len(), 10.0);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(10.0, 10.0);
            for kind in theme::BaseKind::ALL {
                let selected = base.kind == kind;
                let appearance = &chrome.settings.appearance;
                if base_card(ui, palette, appearance, kind, selected, card).clicked() && !selected {
                    chrome.settings.appearance.base.kind = kind;
                    actions.push(UiAction::SettingsChanged);
                }
            }
        });
        ui.add_space(10.0);
        if base_options(ui, palette, &mut chrome.settings.appearance.base) {
            actions.push(UiAction::SettingsChanged);
        }
        note(ui, palette, tr("settings-base-note"));
        #[cfg(target_os = "macos")]
        {
            ui.add_space(12.0);
            subhead(ui, palette, tr("common-liquid-glass"));
            note(ui, palette, tr("settings-liquid-glass-native"));
            ui.add_space(6.0);
            if ui.press(tr("settings-open-macos-appearance")).clicked() {
                actions.push(UiAction::OpenSystemAppearance);
            }
        }
    });

    settings_section(ui, palette, tr("settings-accent-colour"), |ui| {
        accent_swatches(ui, chrome, palette, actions);

        // The desktop's own accent, where the desktop has one: GNOME and
        // Plasma both publish it through the portal.
        if theme::system_accent().is_some() && !chrome.settings.appearance.workspace_accent {
            ui.add_space(10.0);
            let mut follow = chrome.settings.accent == AccentColor::System;
            if switch(ui, &mut follow, tr("theme-system-accent"), None, palette) {
                chrome.settings.accent = if follow {
                    AccentColor::System
                } else {
                    let [r, g, b] = AccentColor::System.rgb(palette.dark);
                    AccentColor::Custom(r, g, b)
                };
                actions.push(UiAction::SettingsChanged);
            }
        }

        ui.add_space(10.0);
        if switch(
            ui,
            &mut chrome.settings.appearance.workspace_accent,
            tr("settings-take-the-accent-from-the-active-workspace"),
            Some(tr("settings-the-workspace-s-own-colour-instead-of")),
            palette,
        ) {
            actions.push(UiAction::SettingsChanged);
        }

        ui.add_space(10.0);
        let candy = &mut chrome.settings.appearance.candy;
        if tuning(
            ui,
            palette,
            tr("settings-accent-strength-in-the-chrome"),
            candy,
            0.0..=MAX_ACCENT_STRENGTH,
            |value| format!("{:.0}%", value * 100.0),
        )
        .settled
        {
            actions.push(UiAction::SettingsChanged);
        }
        note(ui, palette, tr("settings-accent-strength-help"));
    });

    settings_section(ui, palette, tr("settings-motion"), |ui| {
        if tuning(
            ui,
            palette,
            tr("settings-settle-time"),
            &mut chrome.settings.appearance.motion,
            0.0..=0.4,
            |value| format!("{value:.2}s"),
        )
        .settled
        {
            actions.push(UiAction::SettingsChanged);
        }
        let motion = chrome.settings.appearance.motion;
        note(
            ui,
            palette,
            if motion <= 0.001 {
                tr("settings-off-nothing-animates-what-reduce-motion-should")
            } else if motion < 0.1 {
                tr("settings-under-a-tenth-of-a-second-reads")
            } else if motion > 0.3 {
                tr("settings-slow-enough-to-notice-you-are-waiting")
            } else {
                tr("settings-what-shipped-is-0-14-hovers-selections")
            },
        );
        if switch(
            ui,
            &mut chrome.settings.smooth_scrolling,
            tr("settings-smooth-scrolling"),
            Some(tr("settings-smooth-scrolling-help")),
            palette,
        ) {
            actions.push(UiAction::SettingsChanged);
        }
    });
}

/// The row of accent swatches: the reader's own first, then the presets.
///
/// Lifted out of the section that used to hold it so the Accent section can
/// also carry the workspace switch and the strength slider without becoming a
/// hundred lines of closure.
/// The widest the card of a base is, and the narrowest, below which a row of
/// them wraps instead.
const BASE_CARD: f32 = 132.0;
const BASE_CARD_MIN: f32 = 92.0;

/// How wide each of `count` cards is to fit in `available` points with `gap`
/// between them.
fn base_card_width(available: f32, count: usize, gap: f32) -> f32 {
    let count = count.max(1) as f32;
    ((available - gap * (count - 1.0)) / count).clamp(BASE_CARD_MIN, BASE_CARD)
}

/// What there is to choose about the base in use: which grey, which sheet,
/// how big the grains are, and how strongly a texture shows. `centred` keeps
/// it narrow and in the middle, for setup; otherwise it spans the card.
/// Whether anything was changed for good.
pub(in crate::ui) fn base_options(ui: &mut Ui, palette: &Palette, base: &mut theme::Base) -> bool {
    let mut changed = base_choice(ui, palette, base, true);
    if base.texture().is_none() {
        return changed;
    }
    ui.add_space(10.0);
    changed |= tuning(
        ui,
        palette,
        tr("base-texture"),
        &mut base.texture,
        0.0..=1.0,
        |value| format!("{:.0}%", value * 100.0),
    )
    .settled;
    changed |= widgets::toggle(ui, &mut base.tinted, tr("base-tint-switch"), palette);
    if base.tinted {
        // The strength is the tinted base's own, and the same for both.
        let mut tint = theme::Base {
            kind: theme::BaseKind::Tinted,
            ..*base
        };
        ui.add_space(2.0);
        if base_choice(ui, palette, &mut tint, false) {
            base.tint = tint.tint;
            changed = true;
        }
    }
    changed
}

/// The one choice a kind of base has: its shade, its finish, its sheet, its
/// grain or its tint. `named` puts what it is over it.
pub(in crate::ui) fn base_choice(
    ui: &mut Ui,
    palette: &Palette,
    base: &mut theme::Base,
    named: bool,
) -> bool {
    let options = base.options();
    let labels: Vec<&str> = options.names.iter().map(|name| tr(name)).collect();
    if named {
        ui.label(
            RichText::new(tr(options.label))
                .size(12.0)
                .color(palette.text_muted),
        );
        ui.add_space(4.0);
    }
    let picked = widgets::segmented(ui, options.chosen, &labels, palette)
        .filter(|&picked| picked != options.chosen);
    if let Some(picked) = picked {
        *base = base.choosing(picked);
    }
    picked.is_some()
}

/// A base to choose, shown as a small window made of it, half in light and
/// half in dark: the base with its texture, a surface on it and the accent,
/// each resolved the way the browser would resolve them, then its name.
pub(in crate::ui) fn base_card(
    ui: &mut Ui,
    palette: &Palette,
    appearance: &theme::Appearance,
    kind: theme::BaseKind,
    selected: bool,
    width: f32,
) -> egui::Response {
    let label = tr(kind.name());
    let size = vec2(width, 96.0);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    let animation = palette.material.animation;
    let lit = glass::ease_out(ui.ctx().animate_bool_with_time(
        response.id.with("selected"),
        selected,
        animation,
    ));
    let hover = glass::ease_out(ui.ctx().animate_bool_with_time(
        response.id.with("hover"),
        response.hovered(),
        animation.min(0.14),
    ));
    let rect = rect.translate(vec2(0.0, -3.0 * hover.max(lit)));
    let corner = palette.corner(Tier::Card);
    let painter = ui.painter();
    painter.rect_filled(
        rect,
        corner,
        palette.surface_hover.gamma_multiply(0.35 + 0.5 * hover),
    );
    painter.rect_stroke(
        rect,
        corner,
        Stroke::new(1.0 + lit, theme::mix(palette.border, palette.accent, lit)),
        StrokeKind::Inside,
    );
    rim::touch(painter, rect, f32::from(corner.nw), palette.dark);

    let accent = AccentColor::Custom(palette.accent.r(), palette.accent.g(), palette.accent.b());
    let base = theme::Base {
        kind,
        ..appearance.base
    };
    let with = theme::Appearance {
        base,
        ..*appearance
    };
    let preview = Rect::from_min_size(rect.min + vec2(8.0, 8.0), vec2(size.x - 16.0, 58.0));
    let clip = painter.with_clip_rect(preview);
    for (half, dark) in [(0.0, false), (1.0, true)] {
        let mode = if dark {
            ThemeMode::Dark
        } else {
            ThemeMode::Light
        };
        let shown = theme::resolve(mode, dark, accent, &with);
        let side = Rect::from_min_size(
            pos2(preview.min.x + half * preview.width() * 0.5, preview.min.y),
            vec2(preview.width() * 0.5, preview.height()),
        );
        let radius = CornerRadius {
            nw: if dark { 0 } else { 6 },
            sw: if dark { 0 } else { 6 },
            ne: if dark { 6 } else { 0 },
            se: if dark { 6 } else { 0 },
        };
        clip.rect_filled(side, radius, shown.bg);
        if let Some(texture) = base.texture() {
            crate::grain::lay(
                &clip,
                side,
                radius,
                texture,
                dark,
                base.dye(palette.accent),
                base.texture,
            );
        }
        // A surface on the base, and the accent marking a row on it. The
        // base has the upper half to itself, where its texture shows.
        let surface = Rect::from_min_max(side.min + vec2(7.0, 27.0), side.max - vec2(7.0, 6.0));
        clip.rect_filled(surface, CornerRadius::same(4), shown.surface);
        clip.rect_filled(
            Rect::from_min_size(
                surface.min + vec2(4.0, 5.0),
                vec2(surface.width() - 8.0, 6.0),
            ),
            CornerRadius::same(3),
            shown.active,
        );
        clip.rect_filled(
            Rect::from_min_size(
                surface.min + vec2(4.0, 16.0),
                vec2((surface.width() - 8.0) * 0.7, 4.0),
            ),
            CornerRadius::same(2),
            shown.text_muted.gamma_multiply(0.5),
        );
    }
    painter.rect_stroke(
        preview,
        CornerRadius::same(6),
        Stroke::new(1.0_f32, palette.border),
        StrokeKind::Inside,
    );
    painter.text(
        pos2(rect.center().x, rect.max.y - 15.0),
        Align2::CENTER_CENTER,
        label,
        FontId::proportional(12.0),
        palette.text,
    );
    let response = response.on_hover_cursor(CursorIcon::PointingHand);
    response
        .widget_info(|| egui::WidgetInfo::selected(egui::Role::RadioButton, true, selected, label));
    response
}

/// The accent in force, chosen the way setup chooses it: an intensity —
/// deep, classic or soft — then ten hues in it, with a mixer for anything
/// else.
///
/// While the accent follows the active Space, this is that Space's colour,
/// so what is picked here is what the window turns; otherwise it is the one
/// accent every Space shares.
pub(super) fn accent_swatches(
    ui: &mut Ui,
    chrome: &mut ChromeContext,
    palette: &Palette,
    actions: &mut Vec<UiAction>,
) {
    // The colour as chosen, not as the palette adjusts it for light or dark,
    // so the picker finds it among its own.
    let current = if chrome.settings.appearance.workspace_accent {
        let active = chrome.browser.active_workspace;
        chrome
            .browser
            .space_colour(active, chrome.settings.space_colour)
    } else {
        let [r, g, b] = chrome.settings.accent.rgb(palette.dark);
        egui::Color32::from_rgb(r, g, b)
    };
    let width = ui.available_width();
    let mut picked = super::setup::tone_picker(
        ui,
        palette,
        current,
        width,
        Id::unique("heion_settings_tone"),
    );

    ui.add_space(8.0);
    ui.horizontal(|ui| {
        let (rect, response) = ui.allocate_exact_size(vec2(26.0, 26.0), Sense::click());
        let centre = rect.center();
        ui.painter().circle_filled(centre, 11.0, current);
        ui.painter()
            .circle_stroke(centre, 11.0, Stroke::new(1.5_f32, palette.bg));
        icons::draw_icon(
            ui.painter(),
            Rect::from_center_size(centre, vec2(11.0, 11.0)),
            Icon::Pencil,
            if color_is_light(current) {
                egui::Color32::from_black_alpha(150)
            } else {
                egui::Color32::from_white_alpha(200)
            },
        );
        let response = response
            .on_hover_cursor(CursorIcon::PointingHand)
            .on_hover_text(tr("settings-mix-your-own"));
        response.widget_info(|| {
            egui::WidgetInfo::labeled(egui::Role::Button, true, tr("settings-mix-your-own"))
        });
        ui.label(
            RichText::new(tr("settings-mix-your-own"))
                .size(12.0)
                .color(palette.text_muted),
        );
        let popup = egui::Popup::from_toggle_button_response(&response)
            .gap(6.0)
            .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside);
        crate::overlay_glass::popup(popup, ui.ctx(), |ui| {
            ui.spacing_mut().slider_width = 232.0;
            let mut colour = current;
            if egui::color_picker::color_picker_color32(
                ui,
                &mut colour,
                egui::color_picker::Alpha::Opaque,
            ) {
                picked = Some(colour);
            }
            if ui.press(tr("common-done")).clicked() {
                ui.close();
            }
        });
    });

    let Some(colour) = picked else {
        return;
    };
    let rgb = [colour.r(), colour.g(), colour.b()];
    if chrome.settings.appearance.workspace_accent {
        let active = chrome.browser.active_workspace;
        actions.push(UiAction::SetSpaceColour(active, Some(rgb)));
    } else {
        chrome.settings.accent = AccentColor::Custom(rgb[0], rgb[1], rgb[2]);
    }
    actions.push(UiAction::SettingsChanged);
}
