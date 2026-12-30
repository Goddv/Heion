//! Interactive, offline tour. Only the explicit navigation buttons send app actions.
use super::*;
use crate::site_permissions::{Decision, Kind};
use crate::state::TabSound;
use crate::ui::permission::{Prompt, Retention};
use crate::ui::{afterglow, show_card, tab_volume};
use crate::widgets;

fn stage_size(ui: &Ui) -> egui::Vec2 {
    let width = ui.available_width();
    vec2(width, (width * 0.54).clamp(156.0, 192.0))
}

fn sidebar_width(rect: Rect) -> f32 {
    if rect.width() < 150.0 {
        0.0
    } else {
        (rect.width() * 0.26).clamp(72.0, 112.0)
    }
}

/// Sample the actual window wash over the landscape. The example uses the
/// current accent even when the picture is showing the other time of day.
fn preview_sidebar(painter: &egui::Painter, rect: Rect, width: f32, p: &Palette, wash: f32) {
    if width == 0.0 {
        return;
    }
    let panel = rect.shrink(12.0).with_max_x(rect.left() + width);
    let radius = p.radius(Tier::Control);
    painter.rect_filled(
        panel,
        radius,
        p.bg.gamma_multiply(if p.translucency.is_translucent() {
            0.72
        } else {
            1.0
        }),
    );
    afterglow::chrome(painter, p, panel, radius, wash);
    painter.rect_stroke(
        panel,
        radius,
        Stroke::new(1.0, p.hairline()),
        StrokeKind::Inside,
    );
    for (i, icon) in [Icon::Sidebar, Icon::Globe, Icon::Star, Icon::Clock]
        .into_iter()
        .enumerate()
    {
        let center = panel.left_top() + vec2(16.0, 17.0 + 23.0 * i as f32);
        if i == 1 {
            let row = Rect::from_center_size(
                egui::pos2(panel.center().x, center.y),
                vec2(panel.width() - 10.0, 20.0),
            );
            painter.rect_filled(row, p.corner(Tier::Row), p.active);
        }
        icons::draw_icon(
            painter,
            Rect::from_center_size(center, vec2(12.0, 12.0)),
            icon,
            p.text,
        );
        let width = (panel.width() - 38.0) * [0.0, 1.0, 0.72, 0.86][i];
        if width > 0.0 {
            painter.rect_filled(
                Rect::from_min_size(center + vec2(11.0, -1.5), vec2(width, 3.0)),
                2,
                p.text_muted.gamma_multiply(0.65),
            );
        }
    }
}

/// Draw the same sunrise as New Tab without starting a wallpaper clock.
fn horizon(ui: &Ui, rect: Rect, palette: &Palette, dark: bool, alpha: f32) {
    let mut look = crate::scene::Look::new(
        crate::scene::Scene::Horizon,
        dark,
        palette.accent,
        0.12,
        rect.height() * 0.62,
    );
    look.there = alpha;
    crate::scene::paint(
        ui.painter(),
        rect,
        palette.corner(Tier::Card),
        look,
        crate::scene::Moment::STILL,
    );
}

/// One focus stop, just like the window's splitter. Only the miniature's
/// width lives here, so a drag cannot change the real sidebar or its settings.
fn focus_preview(ui: &mut Ui, palette: &Palette) {
    use egui::accesskit::Action;
    let (rect, response) = ui.allocate_exact_size(stage_size(ui), Sense::click_and_drag());
    let id = response.id.with("preview-width");
    let mut width = ui
        .ctx()
        .data(|d| d.get_temp(id))
        .unwrap_or(rect.width() * 0.36);
    if response.is_pointer_button_down_on()
        && let Some(at) = response.interact_pointer_pos()
    {
        response.request_focus();
        width = at.x - rect.left();
    } else if response.has_focus() {
        width += crate::ui::resize_delta(ui);
    }
    width += ui.input(|input| {
        let steps = |action| input.num_accesskit_action_requests(response.id, action) as f32;
        (steps(Action::Increment) - steps(Action::Decrement)) * 8.
    });
    width = width
        .round()
        .clamp(60.0, (rect.width() * 0.68).round().max(60.0));
    ui.ctx().data_mut(|d| d.insert_temp(id, width));
    response.widget_info(|| egui::WidgetInfo::slider(true, f64::from(width), tr("common-sidebar")));
    if !ui.is_rect_visible(rect) {
        return;
    }
    horizon(ui, rect, palette, palette.dark, 1.);
    let painter = ui.painter().with_clip_rect(rect);
    preview_sidebar(&painter, rect, width, palette, 1.);
    let grip = rect.left_center() + vec2(width, 0.);
    if response.has_focus() || response.hovered() {
        let panel = rect.shrink(12.).with_max_x(grip.x);
        let ink = theme::contrasting_ink(palette.bg, palette.accent, 3.);
        painter.rect_stroke(
            panel,
            palette.corner(Tier::Control),
            Stroke::new(2., ink),
            StrokeKind::Inside,
        );
    }
    crate::ui::draw_grip(&painter, palette, grip);
    response.on_hover_cursor(CursorIcon::ResizeHorizontal);
}

/// The picture has a private day/night switch. It never writes a setting
/// or changes the wallpaper in another tab.
pub(super) fn fjord_preview(ui: &mut Ui, palette: &Palette) {
    let (rect, response) = ui.allocate_exact_size(stage_size(ui), Sense::click());
    let id = response.id.with(palette.dark);
    // Pointer activation reads egui input. Finish that read before taking
    // the same context's data lock to change the preview.
    let clicked = response.clicked();
    let dark = ui.ctx().data_mut(|data| {
        let dark = data.get_temp_mut_or(id, palette.dark);
        if clicked {
            *dark = !*dark;
        }
        *dark
    });
    let label = if dark {
        tr("theme-light")
    } else {
        tr("theme-dark")
    };
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label));
    let painter = ui.painter();
    if ui.is_rect_visible(rect) {
        let night = ui
            .ctx()
            .animate_bool_with_time(response.id, dark, palette.material.animation);
        for (is_dark, alpha) in [(false, 1.0), (true, night)] {
            if alpha == 0.0 || (!is_dark && night == 1.0) {
                continue;
            }
            horizon(ui, rect, palette, is_dark, alpha);
        }
        let accent = palette.accent;
        let resolve = |dark| {
            theme::resolve(
                theme::ThemeMode::Auto,
                dark,
                theme::AccentColor::Custom(accent.r(), accent.g(), accent.b()),
                &palette.appearance,
            )
        };
        let p = theme::lerp(&resolve(false), &resolve(true), night);
        preview_sidebar(painter, rect, sidebar_width(rect), &p, 1.0);
        let center = rect.right_top() + vec2(-25.0, 25.0);
        painter.circle_filled(center, 15.0, Color32::from_black_alpha(158));
        icons::draw_icon(
            painter,
            Rect::from_center_size(center, vec2(16.0, 16.0)),
            if dark { Icon::Sun } else { Icon::Moon },
            Color32::WHITE,
        );
        if response.has_focus() || response.hovered() {
            icons::paint_focus(ui, palette, rect, Tier::Card);
        }
    }
    response
        .on_hover_cursor(CursorIcon::PointingHand)
        .on_hover_text(label);
}

fn base_preview(ui: &mut Ui, palette: &Palette) {
    use theme::Base;
    let (rect, response) = ui.allocate_exact_size(stage_size(ui), Sense::click());
    let id = response.id.with("base");
    let mut base = ui
        .ctx()
        .data(|d| d.get_temp(id))
        .unwrap_or(palette.appearance.base);
    let other = |b| {
        if b == Base::Basic {
            Base::Neutral
        } else {
            Base::Basic
        }
    };
    if response.clicked() {
        base = other(base);
        ui.ctx().data_mut(|d| d.insert_temp(id, base));
    }
    let label = format!("{} → {}", tr(base.name()), tr(other(base).name()));
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &label));
    let painter = ui.painter().with_clip_rect(rect);
    let radius = palette.corner(Tier::Card);
    let accent = palette.accent;
    let resolve = |base| {
        theme::resolve(
            theme::ThemeMode::Auto,
            palette.dark,
            theme::AccentColor::Custom(accent.r(), accent.g(), accent.b()),
            &theme::Appearance {
                base,
                ..palette.appearance
            },
        )
    };
    let mix = ui.ctx().animate_bool_with_time(
        id.with("neutral"),
        base == Base::Neutral,
        palette.material.animation,
    );
    let basic = resolve(Base::Basic);
    let neutral = resolve(Base::Neutral);
    let p = theme::lerp(&basic, &neutral, mix);
    // Fade in the wash separately since Basic turns it off completely.
    painter.rect_filled(rect, radius, theme::page_base(&p));
    afterglow::chrome(&painter, &neutral, rect, radius.nw, mix);
    preview_sidebar(&painter, rect, sidebar_width(rect), &p, mix);
    painter.rect_stroke(
        rect,
        radius,
        Stroke::new(1.0, p.hairline()),
        StrokeKind::Inside,
    );

    let sidebar = sidebar_width(rect);
    let switch = rect.right_top() + vec2(-25.0, 25.0);
    painter.circle_filled(switch, 15.0, p.surface);
    icons::draw_icon(
        &painter,
        Rect::from_center_size(switch, vec2(16.0, 16.0)),
        Icon::Sync,
        p.text,
    );
    let center = rect.center() + vec2(sidebar * 0.5, 0.0);
    let width = (rect.width() - sidebar - 28.0).clamp(20.0, 182.0);
    let text = painter.layout(
        tr(base.name()).to_owned(),
        FontId::proportional(17.0),
        p.text,
        width,
    );
    painter.galley(center - text.size() * 0.5 - vec2(0., 15.), text, p.text);
    let bar = Rect::from_center_size(center + vec2(0., 18.), vec2(width, 24.));
    painter.rect(
        bar,
        12,
        p.surface,
        Stroke::new(1.0, p.border),
        StrokeKind::Inside,
    );
    icons::draw_icon(
        &painter,
        Rect::from_center_size(bar.left_center() + vec2(14., 0.), vec2(12., 12.)),
        Icon::Search,
        p.text_muted,
    );
    if response.has_focus() || response.hovered() {
        icons::paint_focus(ui, palette, rect, Tier::Card);
    }
    response.on_hover_cursor(CursorIcon::PointingHand);
}

fn sound_preview(ui: &mut Ui, palette: &Palette) {
    let (rect, _) = ui.allocate_exact_size(stage_size(ui), Sense::hover());
    let radius = palette.corner(Tier::Card);
    ui.painter().rect(
        rect,
        radius,
        theme::page_base(palette),
        Stroke::new(1.0, palette.hairline()),
        StrokeKind::Inside,
    );
    let inside = rect.shrink(16.0);
    for (i, (name, level)) in [("updates-rain", 0.65), ("updates-chimes", 0.35)]
        .into_iter()
        .enumerate()
    {
        let title = tr(name);
        let id = ui.make_persistent_id(name);
        let mut sound = ui.ctx().data(|d| d.get_temp(id)).unwrap_or(TabSound {
            level,
            muted: false,
        });
        let y = inside.center().y + (i as f32 - 0.5) * inside.height() * 0.5;
        let center = egui::pos2(inside.left() + 14., y + 12.);
        let button = ui.interact(
            Rect::from_center_size(center, vec2(28., 28.)),
            id.with("mute"),
            Sense::click(),
        );
        if button.clicked() {
            sound.muted = !sound.muted;
        }
        let track = Rect::from_min_max(
            center + vec2(24., -14.),
            egui::pos2(inside.right(), center.y + 14.),
        );
        let groove =
            Rect::from_center_size(track.center(), vec2((track.width() - 16.).max(1.), 4.));
        let slider = ui.interact(track, id.with("slider"), Sense::click_and_drag());
        tab_volume::adjust(ui, &slider, groove, &mut sound, title);
        ui.ctx().data_mut(|d| d.insert_temp(id, sound));
        let label = format!(
            "{} · {title}",
            tr(if sound.muted {
                "sidebar-unmute-tab"
            } else {
                "sidebar-mute-tab"
            })
        );
        button.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &label));
        icons::paint_icon_button(ui, &button, tab_volume::speaker_icon(sound), 16., palette);
        button
            .on_hover_cursor(CursorIcon::PointingHand)
            .on_hover_text(label);

        let shown = tab_volume::shown_level(sound);
        let focused = slider.has_focus();
        let hover = f32::from(focused || slider.hovered() || slider.dragged());
        widgets::paint_slider(
            ui.painter(),
            groove,
            palette.text_muted.gamma_multiply(0.24),
            shown,
            6.,
            palette,
            hover,
        );
        if focused {
            icons::paint_focus(ui, palette, track, Tier::Pill);
        }
        let font = FontId::proportional(13.);
        let caption = ui.painter().text(
            egui::pos2(inside.left() + 4., y - 14.),
            egui::Align2::LEFT_CENTER,
            title,
            font.clone(),
            palette.text,
        );
        let percent = ui.painter().text(
            egui::pos2(inside.right() - 6., y - 14.),
            egui::Align2::RIGHT_CENTER,
            format!("{:.0}%", shown * 100.),
            font,
            palette.text_muted,
        );
        // A quiet visual meter. It only animates in response to a level change.
        let amplitude =
            ui.ctx()
                .animate_value_with_time(id.with("meter"), shown, palette.material.animation);
        let x = caption.right() + 16.;
        let bars = ((percent.left() - 12. - x) / 4.) as usize;
        for bar in 0..bars {
            let phase = bar as f32 * (0.27 + i as f32 * 0.16);
            let peak = (phase.sin() * (phase * 2.73).cos()).abs();
            let height = 2. + (5. + 16. * peak) * amplitude;
            let at = egui::pos2(x + bar as f32 * 4., caption.center().y);
            ui.painter().rect_filled(
                Rect::from_center_size(at, vec2(2., height)),
                1,
                palette.accent_ink().gamma_multiply(0.55),
            );
        }
    }
}

/// A miniature of Tab Management. Only the sample state lives here. There
/// are no web views, audio players or estimated memory values in the demo.
fn memory_preview(ui: &mut Ui, palette: &Palette) {
    use crate::overlay_glass::row_label;
    let (rect, response) = ui.allocate_exact_size(stage_size(ui), Sense::click());
    let id = response.id.with("sample-asleep");
    let mut asleep = ui
        .ctx()
        .data(|d| d.get_temp::<bool>(id))
        .unwrap_or_default();
    if response.clicked() {
        asleep = !asleep;
        ui.ctx().data_mut(|d| d.insert_temp(id, asleep));
    }
    let (state, icon, action) = if asleep {
        (tr("tabs-state-asleep"), Icon::Sun, tr("tabs-wake"))
    } else {
        (tr("tabs-state-awake"), Icon::Moon, tr("tabs-suspend"))
    };
    let horizon = tr("newtab-wallpaper-horizon");
    let rain = tr("updates-rain");
    let playing = tr("tabs-state-playing");
    let ready = format!("{} · {}", tr("tabs-sleep-ready"), usize::from(!asleep));
    response.widget_info(|| {
        egui::WidgetInfo::labeled(
            egui::Role::Button,
            true,
            format!(
                "{} · {horizon} · {state}. {rain} · {playing}. {ready}. {action}",
                tr("updates-offline-demo")
            ),
        )
    });
    ui.ctx().accesskit_node_builder(response.id, |node| {
        node.set_live(egui::accesskit::Live::Polite);
    });
    if !ui.is_rect_visible(rect) {
        return;
    }
    let painter = ui.painter();
    painter.rect(
        rect,
        palette.corner(Tier::Card),
        theme::page_base(palette),
        Stroke::new(1., palette.hairline()),
        StrokeKind::Inside,
    );
    let inside = rect.shrink(12.);
    let header = inside.with_max_y(inside.top() + 20.);
    let caption = FontId::proportional(12.5);
    icons::draw_icon(
        painter,
        Rect::from_center_size(header.left_center() + vec2(12., 0.), vec2(16., 16.)),
        Icon::Memory,
        palette.accent_ink(),
    );
    row_label(
        ui,
        header.with_min_x(header.left() + 26.),
        &ready,
        caption.clone(),
        palette.text,
    );

    let live =
        ui.ctx()
            .animate_bool_with_time(id.with("light"), !asleep, palette.material.animation);
    let button = inside.with_min_y(inside.bottom() - 30.);
    let height = (button.top() - header.bottom() - 12.) * 0.5;
    for (i, (name, mark, status)) in [
        (horizon, Icon::Mountains, state),
        (rain, Icon::Music, playing),
    ]
    .into_iter()
    .enumerate()
    {
        let row = Rect::from_min_size(
            header.left_bottom() + vec2(0., 4. + i as f32 * (height + 4.)),
            vec2(inside.width(), height),
        );
        if i == 0 {
            afterglow::selection(ui, row, palette, live);
        }
        let ink = if i == 0 && asleep {
            palette.text_muted
        } else {
            palette.accent_ink()
        };
        icons::draw_icon(
            painter,
            Rect::from_center_size(row.left_center() + vec2(16., 0.), vec2(15., 15.)),
            mark,
            ink,
        );
        let status_width = painter
            .layout_no_wrap(status.to_owned(), caption.clone(), ink)
            .size()
            .x;
        let edge = (row.right() - 10. - status_width).max(row.center().x);
        row_label(
            ui,
            row.with_min_x(row.left() + 31.).with_max_x(edge - 5.),
            name,
            caption.clone(),
            palette.text,
        );
        row_label(
            ui,
            row.with_min_x(edge).with_max_x(row.right() - 6.),
            status,
            caption.clone(),
            ink,
        );
    }
    let ink = widgets::button_ink(ui, &response, button, palette, false);
    let width = painter
        .layout_no_wrap(action.to_owned(), caption.clone(), ink)
        .size()
        .x;
    let left = (button.center().x - (width + 22.) * 0.5).max(button.left() + 6.);
    icons::draw_icon(
        painter,
        Rect::from_center_size(egui::pos2(left + 8., button.center().y), vec2(15., 15.)),
        icon,
        ink,
    );
    row_label(
        ui,
        button
            .with_min_x(left + 22.)
            .with_max_x(button.right() - 6.),
        action,
        caption,
        ink,
    );
    response.on_hover_cursor(CursorIcon::PointingHand);
}

/// Cycle through two separate device requests. The example stores only
/// local UI state and cannot submit the answer to a site.
fn permission_preview(ui: &mut Ui, palette: &Palette, focus_block: bool) {
    let id = ui.make_persistent_id("permission-demo");
    let last = ui.ctx().data(|d| d.get_temp::<(Kind, Decision)>(id));
    let (kind, feature) = if matches!(last, Some((Kind::Camera, _))) {
        (Kind::Microphone, servo::PermissionFeature::Microphone)
    } else {
        (Kind::Camera, servo::PermissionFeature::Camera)
    };
    let prompt = Prompt::new(feature, "https://meet.example", None, Retention::Site);
    Frame::NONE
        .fill(palette.surface)
        .stroke(Stroke::new(1., palette.hairline()))
        .corner_radius(palette.corner(Tier::Card))
        .inner_margin(14)
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 8.;
            badge(ui, palette, tr("updates-offline-demo"));
            if let Some(decision) = prompt.show(ui, palette, focus_block) {
                ui.ctx().data_mut(|d| d.insert_temp(id, (kind, decision)));
                ui.ctx().request_repaint();
            }
            if let Some((device, decision)) = last {
                let label = match decision {
                    Decision::Ask => tr("updates-permission-once"),
                    _ => decision.label(),
                };
                ui.label(
                    RichText::new(format!("{} · {}", device.label(), label))
                        .size(13.)
                        .strong()
                        .color(palette.text),
                );
            }
        });
}

/// A made-up article with three ad slots and a local reading style.
/// Both toggles stay in this example, independent of the profile.
fn protection_preview(ui: &mut Ui, palette: &Palette, keyboard: bool) {
    let id = ui.make_persistent_id("protection-demo");
    let (mut blocking, mut reading) = ui.ctx().data(|d| d.get_temp(id)).unwrap_or((true, false));
    let time = palette.material.animation.min(0.18);
    let clean = ui
        .ctx()
        .animate_bool_with_time(id.with("ads"), blocking, time);
    let reader = ui
        .ctx()
        .animate_bool_with_time(id.with("reading"), reading, time);
    let (page, _) = ui.allocate_exact_size(vec2(ui.available_width(), 116.), Sense::hover());
    let painter = ui.painter_at(page);
    let fill = theme::mix(palette.surface, palette.accent, reader * 0.1);
    painter.rect(
        page,
        palette.corner(Tier::Card),
        fill,
        Stroke::new(1., palette.hairline()),
        StrokeKind::Inside,
    );
    let page = page.shrink(12.);
    let center = page.left_top() + vec2(9., 9.);
    icons::draw_icon(
        &painter,
        Rect::from_center_size(center, vec2(17., 17.)),
        if blocking {
            Icon::ShieldCheck
        } else {
            Icon::ShieldWarning
        },
        palette.accent_ink(),
    );
    painter.text(
        center + vec2(16., 0.),
        egui::Align2::LEFT_CENTER,
        "news.example",
        FontId::proportional(13.),
        palette.text,
    );
    let ads = (page.width() * 0.26).min(76.) * (1. - clean);
    if ads > 1. {
        for row in 0..3 {
            let slot = Rect::from_min_size(
                page.right_top() + vec2(-ads, 28. + row as f32 * 23.),
                vec2(ads, 18.),
            );
            painter.rect_filled(slot, 4., palette.warning.gamma_multiply(0.5 * (1. - clean)));
        }
    }
    let width = page.width() - ads - (1. - clean) * 12.;
    for (row, fraction) in [0.64, 0.97, 0.92, 0.75].into_iter().enumerate() {
        let y = if row == 0 {
            30.
        } else {
            40. + row as f32 * (10. + 4. * reader)
        };
        let height = if row == 0 { 10. } else { 4. + reader * 2. };
        let column = Rect::from_min_size(
            page.left_top() + vec2(0., y),
            vec2(width * fraction, height),
        );
        let ink = if row == 0 {
            palette.text
        } else {
            palette.text_muted
        };
        painter.rect_filled(
            column,
            height / 2.,
            ink.gamma_multiply(0.38 + reader * 0.35),
        );
    }
    ui.add_space(6.);
    if keyboard {
        ui.memory_mut(|m| m.request_focus(ui.next_auto_id()));
    }
    let count = message(
        "blocking-count",
        [("count", (if blocking { 3u64 } else { 0 }).into())],
    );
    let changed = widgets::toggle_row(
        ui,
        &mut blocking,
        tr("blocking-for-site"),
        Some(&count),
        palette,
    );
    if widgets::toggle(ui, &mut reading, tr("updates-protection-reading"), palette) || changed {
        ui.ctx()
            .data_mut(|d| d.insert_temp(id, (blocking, reading)));
        ui.ctx().request_repaint();
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Demo {
    Focus,
    Horizon,
    Window,
    Volume,
    Memory,
    Permission,
    Protection,
}

impl Demo {
    const ALL: [Self; 7] = [
        Self::Focus,
        Self::Horizon,
        Self::Window,
        Self::Volume,
        Self::Memory,
        Self::Permission,
        Self::Protection,
    ];
    fn label(self) -> &'static str {
        tr(match self {
            Self::Focus => "updates-focus-title",
            Self::Horizon => "newtab-wallpaper-horizon",
            Self::Window => "newtab-match-window",
            Self::Volume => "sidebar-tab-volume",
            Self::Memory => "updates-memory-title",
            Self::Permission => "updates-permission-title",
            Self::Protection => "updates-protection-title",
        })
    }

    fn details(self, ui: &mut Ui, palette: &Palette, actions: &mut Vec<UiAction>) {
        ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
        ui.horizontal(|ui| {
            if let Some(icon) = application_icon(ui, palette.dark) {
                ui.image((icon.id(), vec2(28., 28.)));
            }
            ui.label(weighted(heion_core::APP_NAME, 17., 650., palette.text));
            ui.label(
                RichText::new(format!("v{} · Fjord", crate::updates::installed_version()))
                    .size(13.)
                    .color(palette.text_muted),
            );
        });
        ui.label(weighted(self.label(), 26., 650., palette.text));
        let summary = match self {
            Self::Focus => "updates-focus-summary",
            Self::Horizon => "updates-fjord-summary",
            Self::Window => "updates-base-summary",
            Self::Volume => "updates-sound-summary",
            Self::Memory => "updates-memory-summary",
            Self::Permission => "updates-permission-summary",
            Self::Protection => "updates-protection-summary",
        };
        ui.label(
            RichText::new(tr(summary))
                .size(14.)
                .color(palette.text_muted),
        );
        ui.add_space(4.);
        if self == Self::Protection {
            for (icon, target, primary) in [
                (Icon::ShieldCheck, "blocking-title", true),
                (Icon::Extensions, "extensions-title", false),
            ] {
                if action_button(ui, palette, icon, tr(target), primary).clicked() {
                    actions.push(UiAction::OpenSetting(target));
                }
            }
            return;
        }
        ui.horizontal_wrapped(|ui| {
            if matches!(self, Self::Focus | Self::Volume | Self::Memory) {
                if action_button(ui, palette, Icon::Tabs, tr("tabs-title"), true).clicked() {
                    actions.push(UiAction::OpenTabManager);
                }
            } else if self == Self::Permission {
                if action_button(
                    ui,
                    palette,
                    Icon::ShieldCheck,
                    tr("site-permissions-title"),
                    true,
                )
                .clicked()
                {
                    actions.push(UiAction::OpenSetting("site-permissions-title"));
                }
            } else {
                for (icon, label, target, primary) in [
                    (
                        Icon::Mountains,
                        "newtab-backdrop",
                        "newtab-backdrop",
                        self == Self::Horizon,
                    ),
                    (
                        Icon::Palette,
                        "common-appearance",
                        "settings-base",
                        self == Self::Window,
                    ),
                ] {
                    if action_button(ui, palette, icon, tr(label), primary).clicked() {
                        actions.push(UiAction::OpenSetting(target));
                    }
                }
            }
        });
    }
}

fn feature_row(ui: &mut Ui, preview: impl FnOnce(&mut Ui), details: impl FnOnce(&mut Ui)) {
    if ui.available_width() < 520.0 {
        preview(ui);
        ui.add_space(12.0);
        details(ui);
    } else {
        ui.columns_const(|[left, right]| {
            preview(left);
            details(right);
        });
    }
}

pub(super) fn fjord_news(ui: &mut Ui, palette: &Palette, actions: &mut Vec<UiAction>) {
    let id = ui.make_persistent_id("fjord-tour");
    let demo = ui.ctx().data(|d| d.get_temp(id)).unwrap_or(Demo::Focus);
    let card = builtin_card(palette);
    let shown = show_card(ui, palette, card, |ui| {
        let wash = ui.painter().add(Shape::Noop);
        ui.set_min_width(ui.available_width());
        ui.spacing_mut().item_spacing.x = 20.;
        let roomy = ui.available_width() >= 700.;
        feature_row(
            ui,
            |ui| {
                ui.push_id(demo as usize, |ui| {
                    // Give keyboard users the first control in the new example.
                    let keyboard =
                        ui.ctx().data_mut(|d| d.remove_temp::<bool>(id.with("try"))) == Some(true);
                    if keyboard && !matches!(demo, Demo::Permission | Demo::Protection) {
                        let first = if demo == Demo::Volume {
                            ui.make_persistent_id("updates-rain").with("mute")
                        } else {
                            ui.next_auto_id()
                        };
                        ui.memory_mut(|m| m.request_focus(first));
                    }
                    match demo {
                        Demo::Focus => focus_preview(ui, palette),
                        Demo::Horizon => fjord_preview(ui, palette),
                        Demo::Window => base_preview(ui, palette),
                        Demo::Volume => sound_preview(ui, palette),
                        Demo::Memory => memory_preview(ui, palette),
                        Demo::Permission => permission_preview(ui, palette, keyboard),
                        Demo::Protection => protection_preview(ui, palette, keyboard),
                    }
                });
            },
            |ui| {
                if roomy {
                    ui.add_space(10.);
                }
                ui.with_layout(Layout::top_down(Align::Min), |ui| {
                    demo.details(ui, palette, actions);
                });
            },
        );
        ui.add_space(14.);
        let labels = Demo::ALL.map(|item| {
            let label = if item == Demo::Focus {
                tr("updates-focus-short")
            } else {
                item.label()
            };
            format!("0{}  {}", item as usize + 1, label)
        });
        let mut next = None;
        if ui.available_width() >= 620. {
            next = widgets::segmented(
                ui,
                demo as usize,
                &labels.each_ref().map(String::as_str),
                palette,
            );
        } else {
            for (i, label) in labels.iter().enumerate() {
                let icon = [
                    Icon::Sidebar,
                    Icon::Mountains,
                    Icon::Palette,
                    Icon::Speaker,
                    Icon::Memory,
                    Icon::Camera,
                    Icon::ShieldCheck,
                ][i];
                if action_button(ui, palette, icon, label, i == demo as usize).clicked() {
                    next = Some(i);
                }
            }
        }
        if let Some(next) = next {
            let keyboard =
                ui.input(|i| i.key_pressed(egui::Key::Enter) || i.key_pressed(egui::Key::Space));
            ui.ctx().data_mut(|d| {
                d.insert_temp(id, Demo::ALL[next]);
                d.insert_temp(id.with("try"), keyboard);
            });
            ui.ctx().request_repaint();
        }
        wash
    });
    let tint = palette
        .accent
        .gamma_multiply(if palette.dark { 0.13 } else { 0.085 });
    ui.painter().set(
        shown.inner,
        afterglow::wash(
            shown.response.rect.shrink(1.),
            f32::from(card.corner_radius.nw),
            tint,
            Color32::TRANSPARENT,
        ),
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::Key::{ArrowRight, Enter, Tab};

    fn press_key(ctx: &egui::Context, key: egui::Key, mut draw: impl FnMut(&mut Ui)) {
        for pressed in [true, false] {
            let event = egui::Event::Key {
                key,
                physical_key: None,
                pressed,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            };
            let input = egui::RawInput {
                events: vec![event],
                ..Default::default()
            };
            ctx.run_ui(input, &mut draw).textures_delta.clear();
        }
    }

    #[test]
    fn preview_grip_moves_with_the_keyboard_and_a_pointer_drag() {
        use egui::{Event, Key, Modifiers, PointerButton};
        let ctx = egui::Context::default();
        crate::redraw::install_fonts(&ctx);
        let palette = theme::resolve(
            theme::ThemeMode::Dark,
            true,
            theme::AccentColor::Sky,
            &theme::Appearance::default(),
        );
        let draw = |ui: &mut Ui| {
            ui.set_width(240.);
            focus_preview(ui, &palette);
        };
        let grip = |events| {
            let mut output = ctx.run_ui(
                egui::RawInput {
                    events,
                    ..Default::default()
                },
                draw,
            );
            output.textures_delta.clear();
            output
                .shapes
                .iter()
                .find_map(|s| match &s.shape {
                    Shape::Rect(r) if r.fill == palette.text && r.rect.size() == vec2(4., 40.) => {
                        Some(r.rect.center())
                    },
                    _ => None,
                })
                .expect("visible sidebar grip")
        };
        let start = grip(vec![]);
        press_key(&ctx, Tab, draw);
        press_key(&ctx, ArrowRight, draw);
        assert!(grip(vec![]).x > start.x);
        press_key(&ctx, Key::ArrowLeft, draw);
        assert_eq!(grip(vec![]), start);
        let pointer = |pos, pressed| Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        grip(vec![Event::PointerMoved(start), pointer(start, true)]);
        let end = start + vec2(40., 0.);
        grip(vec![Event::PointerMoved(end)]);
        assert_eq!(grip(vec![pointer(end, false)]), end);
    }

    #[test]
    fn tab_from_the_last_demo_reaches_the_update_action() {
        for width in [320.0, 780.0] {
            let ctx = egui::Context::default();
            crate::redraw::install_fonts(&ctx);
            let palette = theme::resolve(
                theme::ThemeMode::Dark,
                true,
                theme::AccentColor::Sky,
                &theme::Appearance::default(),
            );
            let mut actions = Vec::new();
            let updates = crate::updates::Snapshot::default();
            // The preview grip, Tab Management, seven chapters, then the
            // local build's releases link. No intervening disclosure.
            for key in std::iter::repeat_n(Tab, Demo::ALL.len() + 3).chain([Enter]) {
                press_key(&ctx, key, |ui| {
                    ui.set_width(width);
                    fjord_news(ui, &palette, &mut actions);
                    status_card(ui, &palette, &updates, &mut actions);
                    assert!(ui.min_rect().width() <= width + 1.0);
                });
            }
            assert!(
                matches!(actions.as_slice(), [UiAction::OpenAddress(url)] if url == GITHUB_RELEASES)
            );
        }
    }

    #[test]
    fn tour_keys_reach_each_example_and_only_navigation_leaves_the_card() {
        for (width, dark) in [(320., false), (740., true)] {
            let ctx = egui::Context::default();
            crate::redraw::install_fonts(&ctx);
            let mut palette = theme::resolve(
                theme::ThemeMode::Auto,
                dark,
                theme::AccentColor::Sky,
                &theme::Appearance::default(),
            );
            palette.material.animation = 0.;
            let mut actions = Vec::new();
            let mut press = |key| {
                let mut selected = Demo::Focus;
                press_key(&ctx, key, |ui| {
                    ui.set_width(width);
                    let id = ui.make_persistent_id("fjord-tour");
                    fjord_news(ui, &palette, &mut actions);
                    assert!(ui.min_rect().width() <= width + 1.);
                    selected = ctx.data(|d| d.get_temp(id)).unwrap_or(Demo::Focus);
                });
                (selected, actions.len())
            };
            for _ in 0..5 {
                press(Tab);
            }
            assert_eq!(press(Enter), (Demo::Window, 0));
            let window = ctx.memory(egui::Memory::focused).unwrap();
            press(Enter);
            let base = ctx.data(|d| d.get_temp::<theme::Base>(window.with("base")));
            assert_eq!(base, Some(theme::Base::Basic));
            for _ in 0..6 {
                press(Tab);
            }
            assert_eq!(press(Enter), (Demo::Volume, 0));
            // Mute the first sample, then adjust the other tab with the keyboard.
            assert_eq!(press(Enter), (Demo::Volume, 0));
            for _ in 0..3 {
                press(Tab);
            }
            assert_eq!(press(ArrowRight), (Demo::Volume, 0));
            press(Tab);
            assert_eq!(press(Enter), (Demo::Volume, 1));
            for _ in 0..5 {
                press(Tab);
            }
            assert_eq!(press(Enter), (Demo::Memory, 1));
            let sample = ctx
                .memory(egui::Memory::focused)
                .unwrap()
                .with("sample-asleep");
            for asleep in [true, false] {
                assert_eq!(press(Enter), (Demo::Memory, 1));
                assert_eq!(ctx.data(|d| d.get_temp::<bool>(sample)), Some(asleep));
            }
            press(Tab);
            assert_eq!(press(Enter), (Demo::Memory, 2));
            for _ in 0..6 {
                press(Tab);
            }
            assert_eq!(press(Enter), (Demo::Permission, 2));
            // Focus starts on Block. The next request is for the microphone.
            assert_eq!(press(Enter), (Demo::Permission, 2));
            press(Tab);
            assert_eq!(press(Enter), (Demo::Permission, 2));
            press(Tab);
            assert_eq!(press(Enter), (Demo::Permission, 2));
            press(Tab);
            assert_eq!(press(Enter), (Demo::Permission, 3));
            for _ in 0..7 {
                press(Tab);
            }
            assert_eq!(press(Enter), (Demo::Protection, 3));
            assert_eq!(press(Enter), (Demo::Protection, 3));
            press(Tab);
            assert_eq!(press(Enter), (Demo::Protection, 3));
            press(Tab);
            assert_eq!(press(Enter), (Demo::Protection, 4));
            press(Tab);
            assert_eq!(press(Enter), (Demo::Protection, 5));
            assert!(matches!(
                actions.as_slice(),
                [
                    UiAction::OpenTabManager,
                    UiAction::OpenTabManager,
                    UiAction::OpenSetting("site-permissions-title"),
                    UiAction::OpenSetting("blocking-title"),
                    UiAction::OpenSetting("extensions-title")
                ]
            ));
        }
    }

    #[test]
    fn memory_sample_changes_the_ready_count_and_keeps_music_active() {
        use egui::{Event, Modifiers, PointerButton};
        let ctx = egui::Context::default();
        crate::redraw::install_fonts(&ctx);
        let palette = theme::resolve(
            theme::ThemeMode::Light,
            false,
            theme::AccentColor::Sky,
            &theme::Appearance::default(),
        );
        let pos = egui::pos2(116., 125.);
        let click = |pressed| Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        for (events, asleep) in [
            (vec![Event::PointerMoved(pos)], false),
            (vec![click(true)], false),
            (vec![click(false)], true),
            (vec![click(true)], true),
            (vec![click(false)], false),
        ] {
            let input = egui::RawInput {
                events,
                ..Default::default()
            };
            let mut output = ctx.run_ui(input, |ui| {
                ui.set_width(232.);
                memory_preview(ui, &palette);
            });
            output.textures_delta.clear();
            let has = |label: &str| {
                output
                    .shapes
                    .iter()
                    .any(|s| matches!(&s.shape, Shape::Text(t) if t.galley.text() == label))
            };
            assert!(has(tr("tabs-state-playing")));
            assert!(has(tr(if asleep {
                "tabs-state-asleep"
            } else {
                "tabs-state-awake"
            })));
            assert!(has(&format!(
                "{} · {}",
                tr("tabs-sleep-ready"),
                usize::from(!asleep)
            )));
        }
    }

    #[test]
    fn sample_speakers_and_volume_levels_are_independent() {
        let ctx = egui::Context::default();
        crate::redraw::install_fonts(&ctx);
        let palette = theme::resolve(
            theme::ThemeMode::Light,
            false,
            theme::AccentColor::Sky,
            &theme::Appearance::default(),
        );
        let mut levels = [TabSound::default(); 2];
        for key in [Tab, Enter, Tab, Tab, Tab, ArrowRight] {
            press_key(&ctx, key, |ui| {
                ui.set_width(280.);
                sound_preview(ui, &palette);
                levels = ["updates-rain", "updates-chimes"].map(|name| {
                    let id = ui.make_persistent_id(name);
                    ctx.data(|d| d.get_temp(id)).unwrap()
                });
            });
        }
        assert_eq!(
            levels,
            [
                TabSound {
                    level: 0.65,
                    muted: true
                },
                TabSound {
                    level: 0.40,
                    muted: false
                }
            ]
        );
    }
}
