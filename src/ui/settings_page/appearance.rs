//! Settings › Appearance: the specimen, theme, ground, accent and material.

use super::*;

/// The specimen that sits pinned under the Appearance title.
///
/// Blur, fill, sheen and the edge are invisible on a page made of settings
/// rows — you need a card, a menu and something to type into, side by side, to
/// judge any of them. It is the real material rather than a picture of one:
/// every surface below goes through `glass::shapes` with the palette the
/// chrome itself is being drawn with, so it is wrong exactly when the chrome
/// is wrong.
pub(crate) fn appearance_specimen(ui: &Ui, palette: &Palette, rect: Rect) {
    let painter = ui.painter().with_clip_rect(rect);
    // The specimen is a picture of a *window*, so its outer corner is the
    // window's — the platform's, where the platform has one. It is therefore
    // the one corner on this page that does not move with the corner scale,
    // which is exactly true of the real window as well.
    //
    // It is drawn against the arrangement rather than the layout: a reader
    // looking at this while in full-page mode is being shown what the seam
    // setting does, not where their window happens to be.
    let framed = palette.filling_window(false);
    let palette = &framed;
    let radius = theme::window_radius(palette) as u8;
    // A stand-in for a wallpaper: the accent going one way and the chrome the
    // other, so there is something behind the glass worth seeing through it.
    //
    // Twenty-four vertical bands, and only the two on the ends have corners.
    // They used to be square to a band, painted over a rounded ground and
    // followed by `rect_filled(rect, corner, Color32::TRANSPARENT)` — which
    // draws nothing at all, transparent fill being no pixels. So the specimen
    // was a rectangle with rounded furniture inside it, and every inner
    // surface's corner had the ground's square one showing beside it.
    const BANDS: usize = 24;
    for step in 0..BANDS {
        // The band's own span, and separately how far through the gradient it
        // is. Running one number for both is what left the right-hand corners
        // square: at `t = step / (BANDS - 1)` the last band starts exactly at
        // the right edge and is drawn entirely outside the specimen, so the
        // band that actually paints that edge — the one before it — carried no
        // corners at all.
        let from = step as f32 / BANDS as f32;
        let to = (step + 1) as f32 / BANDS as f32;
        let band = Rect::from_min_max(
            pos2(rect.min.x + rect.width() * from, rect.min.y),
            pos2(rect.min.x + rect.width() * to, rect.max.y),
        );
        let last = step + 1 == BANDS;
        let ends = CornerRadius {
            nw: if step == 0 { radius } else { 0 },
            sw: if step == 0 { radius } else { 0 },
            ne: if last { radius } else { 0 },
            se: if last { radius } else { 0 },
        };
        let shade = step as f32 / (BANDS - 1) as f32;
        painter.rect_filled(
            band,
            ends,
            theme::mix(
                theme::mix(palette.bg, palette.accent, 0.55),
                theme::mix(palette.bg, theme::workspace_color(2), 0.45),
                shade,
            )
            .gamma_multiply(0.9),
        );
    }

    let seam = palette.appearance.seam;
    let gap = theme::content_margin(palette) * 0.6;
    let chrome_width = 104.0;
    let chrome = Rect::from_min_max(rect.min, pos2(rect.min.x + chrome_width, rect.max.y));
    // The chrome's own tint, laid on the same ground the page is on — which is
    // the whole of what the seam setting decides.
    painter.rect_filled(
        chrome,
        CornerRadius {
            nw: radius,
            sw: radius,
            ne: 0,
            se: 0,
        },
        palette.bg.gamma_multiply(if seam.chrome_floats() {
            palette.chrome_tint().max(0.42)
        } else {
            1.0
        }),
    );

    let page = Rect::from_min_max(
        pos2(
            chrome.max.x + if seam.closes_gap() { 0.0 } else { gap },
            rect.min.y + gap,
        ),
        pos2(rect.max.x - gap, rect.max.y - gap),
    );
    if seam.page_paints_base() {
        // The same rule `theme::content_corners` states for the real page: an
        // inset card rounds on all four at the panel's radius; one flush with
        // the window rounds only where it touches the window, and squares off
        // against the chrome beside it.
        let page_corner = if seam.closes_gap() {
            CornerRadius {
                nw: 0,
                sw: 0,
                ne: radius,
                se: radius,
            }
        } else {
            CornerRadius::same(palette.radius(Tier::Panel))
        };
        painter.rect_filled(page, page_corner, theme::page_base(palette));
    }

    // Left: the chrome. Mini traffic lights, a pill, a lit tab, two rows.
    let mut y = rect.min.y + 10.0;
    for (index, colour) in [
        Color32::from_rgb(255, 95, 87),
        Color32::from_rgb(254, 188, 46),
        Color32::from_rgb(40, 200, 64),
    ]
    .into_iter()
    .enumerate()
    {
        painter.circle_filled(
            pos2(chrome.min.x + 12.0 + index as f32 * 11.0, y + 3.5),
            3.5,
            colour,
        );
    }
    y += 18.0;
    let inset = |top: f32, height: f32| {
        Rect::from_min_max(
            pos2(chrome.min.x + 7.0, top),
            pos2(chrome.max.x - 7.0, top + height),
        )
    };
    glass::paint(
        &painter,
        inset(y, 19.0),
        palette,
        Glass::of(Surface::Input).no_shadow(),
    );
    painter.text(
        pos2(chrome.min.x + 13.0, y + 9.5),
        Align2::LEFT_CENTER,
        "heion://newtab",
        FontId::proportional(8.0),
        palette.text_muted,
    );
    y += 24.0;
    glass::paint(
        &painter,
        inset(y, 19.0),
        palette,
        Glass::tier(Tier::Row)
            .tint(palette.active)
            .glow(palette.appearance.glow)
            .no_shadow(),
    );
    painter.text(
        pos2(chrome.min.x + 13.0, y + 9.5),
        Align2::LEFT_CENTER,
        tr("settings-servo-aims-to"),
        FontId::proportional(8.0),
        palette.text,
    );
    for label in [tr("common-settings"), tr("common-new-tab")] {
        y += 21.0;
        painter.text(
            pos2(chrome.min.x + 13.0, y + 8.5),
            Align2::LEFT_CENTER,
            label,
            FontId::proportional(8.0),
            palette.text_muted,
        );
    }

    // Right: the page. A card and something to type into, which between them
    // show every value the sliders move.
    let ink = palette.over(page);
    let card = Rect::from_min_max(
        pos2(page.min.x + 16.0, page.center().y - 34.0),
        pos2(page.max.x - 16.0, page.center().y + 4.0),
    );
    glass::paint(&painter, card, &ink, Glass::of(Surface::Card));
    painter.text(
        pos2(card.min.x + 11.0, card.center().y),
        Align2::LEFT_CENTER,
        tr("common-most-visited"),
        FontId::proportional(9.0),
        ink.text_muted,
    );
    let field = Rect::from_min_max(
        pos2(page.min.x + 16.0, page.center().y + 14.0),
        pos2(page.max.x - 16.0, page.center().y + 40.0),
    );
    glass::paint(&painter, field, &ink, Glass::of(Surface::Input));
    painter.text(
        pos2(field.min.x + 11.0, field.center().y),
        Align2::LEFT_CENTER,
        tr("common-search-hint"),
        FontId::proportional(9.0),
        ink.text_muted,
    );

    painter.text(
        pos2(rect.max.x - 9.0, rect.max.y - 8.0),
        Align2::RIGHT_BOTTOM,
        palette.appearance.preset_label().to_uppercase(),
        FontId::monospace(9.0),
        ink.text_muted,
    );
}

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
        subhead(ui, palette, tr("settings-base-colour"));
        ui.add_space(4.0);
        let families = ground_families(palette, chrome.settings.appearance.ground);
        let card = ground_card_width(ui.available_width(), families.len(), 10.0);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(10.0, 10.0);
            for family in &families {
                let selected = family.holds(chrome.settings.appearance.ground);
                let response = ground_card(
                    ui,
                    palette,
                    &chrome.settings.appearance,
                    family.shown,
                    family.label,
                    selected,
                    card,
                );
                if response.clicked() && !selected {
                    chrome.settings.appearance.ground = family.shown;
                    actions.push(UiAction::SettingsChanged);
                }
            }
        });
        if let Some(ground) = ground_variants(
            ui,
            palette,
            &families,
            chrome.settings.appearance.ground,
            false,
        ) {
            chrome.settings.appearance.ground = ground;
            actions.push(UiAction::SettingsChanged);
        }
        note(ui, palette, tr("settings-base-colour-note"));
        #[cfg(target_os = "macos")]
        {
            ui.add_space(12.0);
            subhead(ui, palette, tr("common-liquid-glass"));
            note(ui, palette, tr("settings-liquid-glass-native"));
            ui.add_space(6.0);
            if ui.button(tr("settings-open-macos-appearance")).clicked() {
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

    #[cfg(windows)]
    settings_section(ui, palette, tr("settings-material"), |ui| {
        if choose(
            ui,
            palette,
            &mut chrome.settings.appearance.translucency,
            &theme::Translucency::ALL,
            heion_core::theme::Translucency::label,
        ) {
            actions.push(UiAction::SettingsChanged);
        }
        // On Windows every material is Heion's own, and the notes say so.
        let material_note = chrome.settings.appearance.translucency.note();
        note(ui, palette, material_note);
        if chrome.settings.appearance.frost_is_capped() {
            note(
                ui,
                palette,
                tr("settings-this-arrangement-s-fill-is-opaque-so"),
            );
        }

        ui.add_space(10.0);
        if tuning(
            ui,
            palette,
            tr("settings-blur"),
            &mut chrome.settings.appearance.blur,
            0.0..=30.0,
            |value| format!("{value:.1}px"),
        )
        .settled
        {
            actions.push(UiAction::SettingsChanged);
        }
        note(
            ui,
            palette,
            tr("settings-controls-the-blur-of-heion-s-frosted"),
        );

        ui.add_space(10.0);
        if tuning(
            ui,
            palette,
            tr("settings-fill"),
            &mut chrome.settings.appearance.fill,
            0.2..=1.0,
            |value| format!("{value:.2}"),
        )
        .settled
        {
            actions.push(UiAction::SettingsChanged);
        }
        note(ui, palette, tr("settings-a-card-s-own-alpha-a-menu"));

        ui.add_space(10.0);
        if tuning(
            ui,
            palette,
            tr("settings-sheen"),
            &mut chrome.settings.appearance.sheen,
            0.0..=60.0,
            |value| format!("{value:.0}/255"),
        )
        .settled
        {
            actions.push(UiAction::SettingsChanged);
        }
        note(ui, palette, tr("settings-white-laid-over-the-fill-out-of"));

        ui.add_space(12.0);
        subhead(ui, palette, tr("settings-edge"));
        if choose(
            ui,
            palette,
            &mut chrome.settings.appearance.edge,
            &theme::Edge::ALL,
            heion_core::theme::Edge::label,
        ) {
            actions.push(UiAction::SettingsChanged);
        }
        note(ui, palette, chrome.settings.appearance.edge.note());

        ui.add_space(10.0);
        if tuning(
            ui,
            palette,
            tr("settings-corner-scale"),
            &mut chrome.settings.appearance.corners,
            0.0..=2.0,
            |value| {
                if value <= 0.02 {
                    "square".to_owned()
                } else {
                    format!("×{value:.2}")
                }
            },
        )
        .settled
        {
            actions.push(UiAction::SettingsChanged);
        }
        note(
            ui,
            palette,
            tr("settings-multiplies-the-whole-ladder-at-once-2"),
        );

        ui.add_space(10.0);
        if tuning(
            ui,
            palette,
            tr("settings-glow-on-the-focused-surface"),
            &mut chrome.settings.appearance.glow,
            0.0..=1.0,
            |value| format!("{value:.2}"),
        )
        .settled
        {
            actions.push(UiAction::SettingsChanged);
        }
        note(ui, palette, tr("settings-the-accent-as-a-lamp-inside-the"));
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
    });
}

/// The row of accent swatches: the reader's own first, then the presets.
///
/// Lifted out of the section that used to hold it so the Accent section can
/// also carry the workspace switch and the strength slider without becoming a
/// hundred lines of closure.
/// Every ground on offer: one tinted with the accent in force, then the
/// named ones.
pub(in crate::ui) fn grounds(palette: &Palette) -> Vec<(theme::Ground, &'static str)> {
    std::iter::once((theme::Ground::tinted(palette.accent), tr("ground-tinted")))
        .chain(
            theme::Ground::NAMED
                .into_iter()
                .map(|(ground, message)| (ground, tr(message))),
        )
        .collect()
}

/// One of the five base colours on offer, with the shades it stands for.
pub(in crate::ui) struct GroundFamily {
    /// What its card shows: the chosen shade when it is one of these,
    /// otherwise the family's own.
    pub shown: theme::Ground,
    /// The name of what is shown.
    pub label: &'static str,
    /// Every shade in the family, its own first.
    pub variants: Vec<(theme::Ground, &'static str)>,
}

impl GroundFamily {
    pub fn holds(&self, ground: theme::Ground) -> bool {
        self.variants.iter().any(|(each, _)| *each == ground)
    }
}

/// The five base colours: tinted with the accent, then four named families
/// whose other shades are offered only once the family is chosen.
pub(in crate::ui) fn ground_families(
    palette: &Palette,
    current: theme::Ground,
) -> Vec<GroundFamily> {
    std::iter::once(vec![(
        theme::Ground::tinted(palette.accent),
        tr("ground-tinted"),
    )])
    .chain(theme::Ground::FAMILIES.iter().map(|family| {
        family
            .iter()
            .map(|(ground, message)| (*ground, tr(message)))
            .collect()
    }))
    .map(|variants: Vec<(theme::Ground, &'static str)>| {
        let (shown, label) = variants
            .iter()
            .copied()
            .find(|(ground, _)| *ground == current)
            .unwrap_or(variants[0]);
        GroundFamily {
            shown,
            label,
            variants,
        }
    })
    .collect()
}

/// The widest a base colour card is.
pub(super) const GROUND_CARD: f32 = 124.0;
/// The narrowest, below which a row of five wraps instead.
pub(super) const GROUND_CARD_MIN: f32 = 92.0;

/// How wide each of `count` base colour cards is to fit in `available`
/// points with `gap` between them.
pub(in crate::ui) fn ground_card_width(available: f32, count: usize, gap: f32) -> f32 {
    let count = count.max(1) as f32;
    ((available - gap * (count - 1.0)) / count).clamp(GROUND_CARD_MIN, GROUND_CARD)
}

/// The shades of the chosen family, as the same tab slider the theme uses,
/// under the cards. Nothing is drawn for a family of one. `centred` sizes the
/// slider to its options and centres it, for setup; otherwise it spans the
/// card. Returns the shade picked this frame.
pub(in crate::ui) fn ground_variants(
    ui: &mut Ui,
    palette: &Palette,
    families: &[GroundFamily],
    current: theme::Ground,
    centred: bool,
) -> Option<theme::Ground> {
    let family = families
        .iter()
        .find(|family| family.holds(current) && family.variants.len() > 1)?;
    let labels: Vec<&str> = family.variants.iter().map(|(_, label)| *label).collect();
    let selected = family
        .variants
        .iter()
        .position(|(ground, _)| *ground == current)
        .unwrap_or(0);
    ui.add_space(8.0);
    let width = if centred {
        (labels.len() as f32 * 120.0).min(ui.available_width())
    } else {
        ui.available_width()
    };
    let layout = if centred {
        egui::Layout::top_down(egui::Align::Center)
    } else {
        egui::Layout::top_down(egui::Align::Min)
    };
    let picked = ui
        .allocate_ui_with_layout(vec2(width, 0.0), layout, |ui| {
            ui.label(
                RichText::new(tr("settings-base-colour-shade"))
                    .size(12.0)
                    .color(palette.text_muted),
            );
            ui.add_space(4.0);
            widgets::segmented(ui, selected, &labels, palette)
        })
        .inner?;
    (picked != selected).then(|| family.variants[picked].0)
}

/// A base colour to choose, shown as a small window in it, light half and
/// dark half: the ground, a surface on it and the accent, each resolved the
/// way the browser would resolve them, then its name.
pub(in crate::ui) fn ground_card(
    ui: &mut Ui,
    palette: &Palette,
    appearance: &theme::Appearance,
    ground: theme::Ground,
    label: &str,
    selected: bool,
    width: f32,
) -> egui::Response {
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

    let accent = AccentColor::Custom(palette.accent.r(), palette.accent.g(), palette.accent.b());
    let with = theme::Appearance {
        ground,
        ..*appearance
    };
    let preview = Rect::from_min_size(rect.min + vec2(8.0, 8.0), vec2(size.x - 16.0, 56.0));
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
        // A surface on the ground, and the accent marking a row on it.
        let surface =
            Rect::from_min_size(side.min + vec2(6.0, 8.0), vec2(side.width() - 12.0, 40.0));
        clip.rect_filled(surface, CornerRadius::same(4), shown.surface);
        clip.rect_filled(
            Rect::from_min_size(
                surface.min + vec2(5.0, 7.0),
                vec2(surface.width() - 10.0, 7.0),
            ),
            CornerRadius::same(3),
            shown.active,
        );
        for row in 0..2 {
            clip.rect_filled(
                Rect::from_min_size(
                    surface.min + vec2(5.0, 19.0 + row as f32 * 9.0),
                    vec2((surface.width() - 10.0) * (0.8 - 0.25 * row as f32), 4.0),
                ),
                CornerRadius::same(2),
                shown.text_muted.gamma_multiply(0.5),
            );
        }
    }
    painter.rect_stroke(
        preview,
        CornerRadius::same(6),
        Stroke::new(1.0_f32, palette.border),
        StrokeKind::Inside,
    );
    painter.text(
        pos2(rect.center().x, rect.max.y - 16.0),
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
        true,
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
            if ui.button(tr("common-done")).clicked() {
                ui.close();
            }
        });
    });

    let Some(colour) = picked else {
        return;
    };
    let rgb = [colour.r(), colour.g(), colour.b()];
    // A ground tinted with the old accent keeps up with the new one.
    if chrome.settings.appearance.ground == theme::Ground::tinted(palette.accent) {
        chrome.settings.appearance.ground = theme::Ground::tinted(colour);
    }
    if chrome.settings.appearance.workspace_accent {
        let active = chrome.browser.active_workspace;
        actions.push(UiAction::SetSpaceColour(active, Some(rgb)));
    } else {
        chrome.settings.accent = AccentColor::Custom(rgb[0], rgb[1], rgb[2]);
    }
    actions.push(UiAction::SettingsChanged);
}
