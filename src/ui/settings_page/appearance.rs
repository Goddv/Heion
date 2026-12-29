//! Settings › Appearance, Space colours, motion and the page frame.

use super::*;
use crate::rim;
use crate::widgets::Controls as _;

pub(super) fn settings_appearance(
    ui: &mut Ui,
    chrome: &mut ChromeContext,
    palette: &Palette,
    actions: &mut Vec<UiAction>,
) {
    settings_section(ui, palette, "common-theme", |ui| {
        themes(ui, chrome, palette, actions);
        note(
            ui,
            palette,
            tr("settings-auto-follows-the-system-appearance-and-day"),
        );
    });

    settings_section(ui, palette, "settings-base", |ui| {
        let bases = theme::Base::ALL;
        let card = base_card_width(ui.available_width(), bases.len(), 10.0);
        ui.add_space(4.0);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(10.0, 10.0);
            for base in bases {
                let appearance = &chrome.settings.appearance;
                let selected = appearance.base == base;
                if base_card(ui, palette, appearance, base, selected, card).clicked() && !selected {
                    chrome.settings.appearance.base = base;
                    actions.push(UiAction::SettingsChanged);
                }
            }
        });
        ui.add_space(4.0);
        note(ui, palette, tr("settings-base-note"));
        #[cfg(any(target_os = "macos", target_os = "windows"))]
        if chrome.native_glass.vibrancy_available {
            use crate::settings::SidebarMaterial;
            let liquid = chrome.native_glass.window_backdrop;
            let material = &mut chrome.settings.sidebar_material;
            ui.add_space(6.0);
            if choice_row(
                ui,
                palette,
                tr("settings-sidebar-material"),
                Some(material.note(liquid)),
                material,
                &SidebarMaterial::ALL,
                |choice| choice.label(liquid),
            ) {
                actions.push(UiAction::SettingsChanged);
            }
            #[cfg(target_os = "macos")]
            if liquid && material.is_glass() {
                ui.add_space(4.0);
                if widgets::action_button(
                    ui,
                    palette,
                    Icon::ExternalLink,
                    tr("settings-open-macos-appearance"),
                    false,
                )
                .on_hover_text(tr("settings-liquid-glass-native"))
                .clicked()
                {
                    actions.push(UiAction::OpenSystemAppearance);
                }
            }
        }
        // The backdrop picker owns the selection. Show its current value
        // here and keep navigation in both directions within reach.
        let (label, target) = match chrome.settings.new_tab_page {
            NewTabPage::HeionPage => (
                chrome.settings.new_tab_background.label(),
                "newtab-backdrop",
            ),
            NewTabPage::Homepage => (tr("settings-homepage"), "settings-new-tabs"),
        };
        setting_row(ui, palette, tr("common-new-tab"), None, |ui| {
            if widgets::action_button(ui, palette, Icon::Mountains, label, false).clicked() {
                actions.push(UiAction::OpenSetting(target));
            }
        });
    });

    settings_section(ui, palette, "settings-accent-colour", |ui| {
        if chrome.settings.appearance.workspace_accent
            && let Some(space) = chrome
                .browser
                .workspaces
                .get(chrome.browser.active_workspace)
        {
            ui.label(crate::l10n::message(
                "settings-space-scope",
                [("name", space.name.clone().into())],
            ));
            ui.add_space(6.0);
        }
        accent_swatches(ui, chrome, palette, actions);
        ui.add_space(4.0);

        // The desktop's own accent, where the desktop has one: GNOME and
        // Plasma both publish it through the portal.
        if theme::system_accent().is_some() && !chrome.settings.appearance.workspace_accent {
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

        if switch(
            ui,
            &mut chrome.settings.appearance.workspace_accent,
            tr("settings-take-the-accent-from-the-active-workspace"),
            Some(tr("settings-the-workspace-s-own-colour-instead-of")),
            palette,
        ) {
            actions.push(UiAction::SettingsChanged);
        }
    });

    space_colour_settings(ui, chrome, palette, actions);
    settings_section(ui, palette, "settings-motion", |ui| {
        let mut speed = speed_of(chrome.settings.appearance.motion);
        if choice_row(
            ui,
            palette,
            tr("settings-animation-speed"),
            Some(tr("settings-animation-speed-note")),
            &mut speed,
            &[0, 1, 2, 3],
            |speed| tr(SPEEDS[speed].1),
        ) {
            chrome.settings.appearance.motion = SPEEDS[speed].0;
            actions.push(UiAction::SettingsChanged);
        }
        if switch(
            ui,
            &mut chrome.settings.smooth_scrolling,
            tr("settings-smooth-scrolling"),
            Some(tr("settings-smooth-scrolling-help")),
            palette,
        ) {
            actions.push(UiAction::SettingsChanged);
        }
        let paused =
            chrome.settings.new_tab_animate_background && palette.material.animation <= 0.0;
        setting_row(
            ui,
            palette,
            tr("newtab-wallpaper-animate"),
            paused.then(|| tr("settings-wallpaper-paused")),
            |ui| {
                if widgets::action_button(
                    ui,
                    palette,
                    Icon::Mountains,
                    tr("newtab-backdrop"),
                    false,
                )
                .clicked()
                {
                    actions.push(UiAction::OpenSetting("newtab-wallpaper-animate"));
                }
            },
        );
    });
    page_frame_settings(ui, chrome, palette, actions);
}

/// The colour of the Space you are in, which marks it in the sidebar and
/// becomes the accent when the accent follows the active Space. Other Spaces
/// are coloured from their own menu, or when they are made.
fn space_colour_settings(
    ui: &mut Ui,
    chrome: &mut ChromeContext,
    palette: &Palette,
    actions: &mut Vec<UiAction>,
) {
    let index = chrome.browser.active_workspace;
    let Some(space) = chrome.browser.workspaces.get(index) else {
        return;
    };
    let name = space.name.clone();
    let chosen = space.colour;
    let follows_space = chrome.settings.appearance.workspace_accent;
    let shown = chrome
        .browser
        .space_colour(index, chrome.settings.space_colour);
    settings_section(ui, palette, "settings-spaces", |ui| {
        ui.push_id(("space_colour", index), |ui| {
            let size = Vec2::splat(32.0);
            let dot = |ui: &mut Ui| {
                let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
                let wash = shown.gamma_multiply(0.18);
                ui.painter().circle_filled(rect.center(), 16.0, wash);
                ui.painter().circle_filled(rect.center(), 8.0, shown);
            };
            let about = Some(tr("settings-spaces-note"));
            led_row(ui, palette, (size, dot), &name, about, |_| {});
            ui.add_space(4.0);
            // The full accent palette above already edits this Space when linked.
            if follows_space {
                let reset = ui.press_if(
                    chosen.is_some(),
                    egui::Button::selectable(chosen.is_none(), tr("space-colour-automatic")),
                );
                if reset.clicked() {
                    actions.push(UiAction::SetSpaceColour(index, None));
                }
            } else if let Some(colour) =
                super::spaces::space_colour_swatches(ui, palette, shown, chosen, true)
            {
                actions.push(UiAction::SetSpaceColour(index, colour));
            }
        });
    });
}

/// How the page sits in the window: the card or edge-to-edge frame, the gap,
/// and the outline and shadow around it.
fn page_frame_settings(
    ui: &mut Ui,
    chrome: &mut ChromeContext,
    palette: &Palette,
    actions: &mut Vec<UiAction>,
) {
    use theme::Seam;

    let sidebar = chrome.settings.layout.is_sidebar();
    settings_section(ui, palette, "settings-page-frame", |ui| {
        let mut changed = false;
        if sidebar {
            let seam = &mut chrome.settings.appearance.seam;
            let about = match seam {
                Seam::Card => tr("settings-page-frame-card"),
                Seam::EdgeToEdge => tr("settings-page-frame-edge-to-edge"),
                _ => seam.note(),
            };
            changed |= choice_row(
                ui,
                palette,
                tr("settings-style"),
                Some(about),
                seam,
                // The Mac's two frames, on every platform, so Heion looks the
                // same everywhere.
                &[Seam::Card, Seam::EdgeToEdge],
                Seam::label,
            );
            // Windows sets the card's gap itself: Windows' spacing at the
            // sides, the caption buttons' height at the top.
            if !seam.closes_gap() && !cfg!(target_os = "windows") {
                changed |= slider_row(
                    ui,
                    palette,
                    tr("settings-gap-around-the-content"),
                    &mut chrome.settings.appearance.gap,
                    0.0..=20.0,
                    |value| format!("{value:.0} pt"),
                );
            }
        }
        changed |= switch(
            ui,
            &mut chrome.settings.content_border,
            tr("settings-outline-around-content"),
            Some(tr("settings-accent-tinted-edge-framing-the-web-page")),
            palette,
        );
        changed |= switch(
            ui,
            &mut chrome.settings.content_shadow,
            tr("settings-shadow-around-content"),
            Some(tr("settings-depth-under-the-card-on-a-window")),
            palette,
        );
        if chrome.settings.content_shadow {
            changed |= slider_row(
                ui,
                palette,
                tr("settings-shadow-strength"),
                &mut chrome.settings.content_shadow_amount,
                0.2..=2.0,
                // A reading here, not a sentence.
                |value| spread_note(value).trim_end_matches(['.', '。']).to_owned(),
            );
        }
        if changed {
            actions.push(UiAction::SettingsChanged);
        }
    });
}

/// How long things take to settle, in seconds, and what that is called.
const SPEEDS: [(f32, &str); 4] = [
    (0.0, "settings-animation-off"),
    (0.08, "settings-animation-quick"),
    (0.14, "settings-animation-standard"),
    (0.25, "settings-animation-relaxed"),
];

/// Which of [`SPEEDS`] is closest to `motion`, which a settings file can put
/// anywhere between them. Only what does not move at all is off.
fn speed_of(motion: f32) -> usize {
    if motion <= 0.001 {
        return 0;
    }
    let far = |speed: &usize| (SPEEDS[*speed].0 - motion).abs();
    (1..SPEEDS.len())
        .min_by(|a, b| far(a).total_cmp(&far(b)))
        .unwrap_or(0)
}

/// Automatic, light and dark, each as the window looks in it: with the
/// colours, the layout and the backdrop there are now. Automatic is one half
/// of each.
fn themes(ui: &mut Ui, chrome: &mut ChromeContext, palette: &Palette, actions: &mut Vec<UiAction>) {
    const GAP: f32 = 16.0;
    let accent = chosen_accent(chrome, palette);
    let accent = AccentColor::Custom(accent.r(), accent.g(), accent.b());
    let [light, dark] = [(ThemeMode::Light, false), (ThemeMode::Dark, true)]
        .map(|(mode, dark)| theme::resolve(mode, dark, accent, &chrome.settings.appearance));
    let width = picture_width(ui, ThemeMode::ALL.len(), GAP, 260.0);
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = GAP;
        for mode in ThemeMode::ALL {
            let selected = chrome.settings.theme == mode;
            let layout = chrome.settings.layout;
            let shown = &*chrome;
            let paint = |painter: &egui::Painter, at: Rect, acting: f32| {
                let sketch = |painter: &egui::Painter, palette: &Palette| {
                    window_sketch(painter, shown, palette, at, layout, acting);
                };
                match mode {
                    ThemeMode::Light => sketch(painter, &light),
                    ThemeMode::Dark => sketch(painter, &dark),
                    ThemeMode::Auto => {
                        let (left, right) = at.expand(1.0).split_left_right_at_fraction(0.5);
                        sketch(&painter.with_clip_rect(left), &light);
                        sketch(&painter.with_clip_rect(right), &dark);
                    },
                }
            };
            if picture_choice(ui, palette, width, selected, mode.label(), paint) {
                chrome.settings.theme = mode;
                actions.push(UiAction::SettingsChanged);
            }
        }
    });
}

/// The narrowest the card of a base is, below which a row of them wraps
/// instead. Otherwise they fill the row, like the control above them.
const BASE_CARD_MIN: f32 = 92.0;

/// How wide each of `count` cards is to fit in `available` points with `gap`
/// between them.
fn base_card_width(available: f32, count: usize, gap: f32) -> f32 {
    let count = count.max(1) as f32;
    ((available - gap * (count - 1.0)) / count).max(BASE_CARD_MIN)
}

/// A base to choose, shown as a small window made of it, half in light and
/// half in dark: the base, a surface on it and the accent, each resolved the
/// way the browser would resolve them, then its name.
pub(in crate::ui) fn base_card(
    ui: &mut Ui,
    palette: &Palette,
    appearance: &theme::Appearance,
    base: theme::Base,
    selected: bool,
    width: f32,
) -> egui::Response {
    let label = tr(base.name());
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
    let rect = rect.translate(vec2(0.0, -3.0 * hover));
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
    if response.has_focus() {
        // Outside the card, whose own edge already says whether it is chosen.
        painter.rect_stroke(
            rect.expand(2.0),
            corner + CornerRadius::same(2),
            Stroke::new(1.5, palette.accent_ink()),
            StrokeKind::Outside,
        );
    }

    let accent = AccentColor::Custom(palette.accent.r(), palette.accent.g(), palette.accent.b());
    let with = theme::Appearance {
        base,
        ..*appearance
    };
    let preview = Rect::from_min_size(rect.min + vec2(8.0, 8.0), vec2(size.x - 16.0, 58.0));
    let clip = painter.with_clip_rect(preview);
    let round = palette.radius(Tier::Control);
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
            nw: if dark { 0 } else { round },
            sw: if dark { 0 } else { round },
            ne: if dark { round } else { 0 },
            se: if dark { round } else { 0 },
        };
        clip.rect_filled(side, radius, shown.bg);
        // Preview the same window wash as the actual sidebar, clipped to
        // this half. Its inner edge meets the other theme without a seam.
        crate::ui::afterglow::chrome(&clip.with_clip_rect(side), &shown, preview, round, 1.0);
        // A surface on the base, and the accent marking a row on it.
        let surface = Rect::from_min_max(side.min + vec2(7.0, 27.0), side.max - vec2(7.0, 6.0));
        clip.rect_filled(surface, CornerRadius::same(round / 2), shown.surface);
        clip.rect_filled(
            Rect::from_min_size(
                surface.min + vec2(4.0, 5.0),
                vec2(surface.width() - 8.0, 6.0),
            ),
            palette.corner(Tier::Hairline),
            shown.active,
        );
        clip.rect_filled(
            Rect::from_min_size(
                surface.min + vec2(4.0, 16.0),
                vec2((surface.width() - 8.0) * 0.7, 4.0),
            ),
            palette.corner(Tier::Hairline),
            shown.text_muted.gamma_multiply(0.5),
        );
    }
    painter.rect_stroke(
        preview,
        CornerRadius::same(round),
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

/// The accent as it was chosen, not as the palette adjusts it for light or
/// dark: the colour of the active Space while the accent follows that.
fn chosen_accent(chrome: &ChromeContext, palette: &Palette) -> egui::Color32 {
    if chrome.settings.appearance.workspace_accent {
        let active = chrome.browser.active_workspace;
        chrome
            .browser
            .space_colour(active, chrome.settings.space_colour)
    } else {
        let [r, g, b] = chrome.settings.accent.rgb(palette.dark);
        egui::Color32::from_rgb(r, g, b)
    }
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
    let current = chosen_accent(chrome, palette);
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
        let hover = ui.ctx().animate_bool_with_time(
            response.id.with("hover"),
            response.hovered(),
            palette.material.animation.min(0.12),
        );
        ui.painter()
            .circle_filled(centre, 11.0 + 1.5 * hover, current);
        if response.has_focus() {
            icons::paint_focus(ui, palette, rect.expand(2.0), Tier::Control);
        }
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
                .size(12.5)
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_speed_is_told_by_the_one_nearest_to_it() {
        for (index, (motion, _)) in SPEEDS.into_iter().enumerate() {
            assert_eq!(speed_of(motion), index);
        }
        // Barely there is still not off.
        assert_eq!(speed_of(0.02), 1);
        assert_eq!(speed_of(0.12), 2);
        assert_eq!(speed_of(0.4), 3);
    }
}
