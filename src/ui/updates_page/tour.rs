//! Interactive, offline tour. Only the explicit navigation buttons send app actions.
use super::*;
use crate::site_permissions::{Decision, Kind};
use crate::ui::permission::{Prompt, Retention};
use crate::ui::{afterglow, show_card};
use crate::widgets;

fn stage_size(ui: &Ui) -> egui::Vec2 {
    let width = ui.available_width();
    vec2(width, (width * 0.54).clamp(156.0, 192.0))
}

/// The sample sidebar uses the same surface and accent as the window.
fn preview_sidebar(painter: &egui::Painter, rect: Rect, width: f32, p: &Palette) {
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
    afterglow::chrome(painter, p, panel, radius, 1.);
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
fn preview_background(ui: &Ui, rect: Rect, palette: &Palette) {
    let look = crate::scene::Look::new(
        crate::scene::Scene::Horizon,
        palette.dark,
        palette.accent,
        0.12,
        rect.height() * 0.62,
    );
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
    widgets::reveal_focus(ui, &response);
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
    preview_background(ui, rect, palette);
    let painter = ui.painter().with_clip_rect(rect);
    preview_sidebar(&painter, rect, width, palette);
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

/// A miniature of Tab Management. Only the sample state lives here. There
/// are no web views, audio players or estimated memory values in the demo.
fn memory_preview(ui: &mut Ui, palette: &Palette) {
    use crate::overlay_glass::row_label;
    let (rect, response) = ui.allocate_exact_size(stage_size(ui), Sense::click());
    widgets::reveal_focus(ui, &response);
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
    let news = "news.example";
    let music = "music.example";
    let playing = tr("tabs-state-playing");
    let ready = format!("{} · {}", tr("tabs-sleep-ready"), usize::from(!asleep));
    response.widget_info(|| {
        egui::WidgetInfo::labeled(
            egui::Role::Button,
            true,
            format!(
                "{} · {news} · {state}. {music} · {playing}. {ready}. {action}",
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
        (news, Icon::Newspaper, state),
        (music, Icon::Music, playing),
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
    Memory,
    Permission,
    Protection,
}

impl Demo {
    const ALL: [Self; 4] = [
        Self::Focus,
        Self::Memory,
        Self::Permission,
        Self::Protection,
    ];
    fn label(self) -> &'static str {
        tr(match self {
            Self::Focus => "updates-focus-title",
            Self::Memory => "updates-memory-title",
            Self::Permission => "updates-permission-title",
            Self::Protection => "updates-protection-title",
        })
    }

    /// Stacked equivalent of the wide segmented control. Keep the entire
    /// row clickable even when a translated chapter name wraps.
    fn chapter(self, ui: &mut Ui, palette: &Palette, label: &str, selected: bool) -> bool {
        let icon = match self {
            Self::Focus => Icon::Sidebar,
            Self::Memory => Icon::Memory,
            Self::Permission => Icon::Camera,
            Self::Protection => Icon::ShieldCheck,
        };
        let width = ui.available_width().max(1.);
        let text = ui.painter().layout(
            label.to_owned(),
            FontId::proportional(13.),
            palette.text,
            (width - 66.).max(1.),
        );
        let size = vec2(width, (text.size().y + 10.).max(30.));
        let (row, response) = ui.allocate_exact_size(size, Sense::click());
        let response = response.on_hover_cursor(CursorIcon::PointingHand);
        response.widget_info(|| {
            egui::WidgetInfo::selected(egui::Role::RadioButton, response.enabled(), selected, label)
        });
        widgets::reveal_focus(ui, &response);
        let painter = ui.painter();
        let slot = |x| Rect::from_center_size(egui::pos2(x, row.center().y), vec2(15., 15.));
        if selected {
            afterglow::selection(ui, row, palette, 1.);
            icons::draw_icon(
                painter,
                slot(row.right() - 16.),
                Icon::Check,
                palette.accent_ink(),
            );
        } else if response.hovered() {
            painter.rect_filled(
                row,
                palette.rounding(Tier::Row, row),
                palette.accent.gamma_multiply(0.12),
            );
        }
        if response.has_focus() {
            icons::paint_focus(ui, palette, row, Tier::Row);
        }
        let ink = if selected {
            palette.accent_ink()
        } else {
            palette.text_muted
        };
        icons::draw_icon(painter, slot(row.left() + 18.), icon, ink);
        painter.galley(
            egui::pos2(row.left() + 35., row.center().y - text.size().y * 0.5),
            text,
            palette.text,
        );
        response.clicked()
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
        let (icon, label, action) = if self == Self::Permission {
            (
                Icon::ShieldCheck,
                tr("site-permissions-title"),
                UiAction::OpenSetting("site-permissions-title"),
            )
        } else {
            (Icon::Tabs, tr("tabs-title"), UiAction::OpenTabManager)
        };
        if action_button(ui, palette, icon, label, true).clicked() {
            actions.push(action);
        }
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

pub(super) fn release_tour(ui: &mut Ui, palette: &Palette, actions: &mut Vec<UiAction>) {
    let id = ui.make_persistent_id("updates-tour");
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
                        let first = ui.next_auto_id();
                        ui.memory_mut(|m| m.request_focus(first));
                    }
                    match demo {
                        Demo::Focus => focus_preview(ui, palette),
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
        if ui.available_width() >= 520. {
            next = widgets::segmented(
                ui,
                demo as usize,
                &labels.each_ref().map(String::as_str),
                palette,
            );
        } else {
            ui.spacing_mut().item_spacing.y = 3.;
            for (i, item) in Demo::ALL.into_iter().enumerate() {
                if item.chapter(ui, palette, &labels[i], item == demo) {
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

    fn press_key(ctx: &egui::Context, key: egui::Key, draw: impl FnMut(&mut Ui)) {
        press_modified(ctx, key, egui::Modifiers::NONE, draw);
    }

    fn press_modified(
        ctx: &egui::Context,
        key: egui::Key,
        modifiers: egui::Modifiers,
        mut draw: impl FnMut(&mut Ui),
    ) {
        for pressed in [true, false] {
            let event = egui::Event::Key {
                key,
                physical_key: None,
                pressed,
                repeat: false,
                modifiers,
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
    fn narrow_chapter_accepts_clicks_past_the_label() {
        let ctx = egui::Context::default();
        crate::redraw::install_fonts(&ctx);
        let palette = theme::resolve(
            theme::ThemeMode::Light,
            false,
            theme::AccentColor::Sky,
            &theme::Appearance::default(),
        );
        let pos = egui::pos2(265., 15.);
        let button = |pressed| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        for (events, clicked) in [
            (vec![egui::Event::PointerMoved(pos)], false),
            (vec![button(true)], false),
            (vec![button(false)], true),
        ] {
            let input = egui::RawInput {
                events,
                ..Default::default()
            };
            ctx.run_ui(input, |ui| {
                ui.set_width(280.);
                assert_eq!(
                    Demo::Memory.chapter(ui, &palette, "02  Tab memory", false),
                    clicked
                );
            })
            .textures_delta
            .clear();
        }
    }

    #[test]
    fn tab_and_shift_tab_follow_focus_from_the_grip_through_release_history() {
        for width in [320., 780.] {
            let ctx = egui::Context::default();
            crate::redraw::install_fonts(&ctx);
            let palette = theme::resolve(
                theme::ThemeMode::Dark,
                true,
                theme::AccentColor::Sky,
                &theme::Appearance::default(),
            );
            let long_notes = "- An example change.\n".repeat(24);
            let step = |modifiers| {
                let mut visible = None;
                let mut draw = |ui: &mut Ui| {
                    ui.set_width(width);
                    ScrollArea::vertical().max_height(280.).show(ui, |ui| {
                        let mut actions = Vec::new();
                        release_tour(ui, &palette, &mut actions);
                        status_card(
                            ui,
                            &palette,
                            &crate::updates::Snapshot::default(),
                            &mut actions,
                        );
                        // The open release is taller than the viewport.
                        release_card(ui, &palette, "current", "", &long_notes, true, true);
                        release_card(ui, &palette, "older", "", "- Older", false, false);
                        visible = ui
                            .memory(egui::Memory::focused)
                            .and_then(|id| ui.ctx().read_response(id))
                            .filter(|r| ui.clip_rect().contains_rect(r.rect))
                            .map(|r| r.id);
                    });
                };
                press_modified(&ctx, Tab, modifiers, &mut draw);
                // Shift+Tab gives focus to the previous widget on the next
                // pass. The scroll area then applies the new offset.
                for _ in 0..2 {
                    ctx.run_ui(Default::default(), &mut draw)
                        .textures_delta
                        .clear();
                }
                visible.expect("focus must stay in the viewport")
            };
            // Grip, action, four chapters, status link and two versions.
            let mut path = Vec::new();
            for _ in 0..Demo::ALL.len() + 5 {
                let id = step(egui::Modifiers::NONE);
                assert!(!path.contains(&id));
                path.push(id);
            }
            for expected in path.into_iter().rev().skip(1) {
                assert_eq!(step(egui::Modifiers::SHIFT), expected);
            }
        }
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
            // The preview grip, Tab Management, four chapters, then the
            // local build's releases link. No intervening disclosure.
            for key in std::iter::repeat_n(Tab, Demo::ALL.len() + 3).chain([Enter]) {
                press_key(&ctx, key, |ui| {
                    ui.set_width(width);
                    release_tour(ui, &palette, &mut actions);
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
                    let id = ui.make_persistent_id("updates-tour");
                    release_tour(ui, &palette, &mut actions);
                    assert!(ui.min_rect().width() <= width + 1.);
                    selected = ctx.data(|d| d.get_temp(id)).unwrap_or(Demo::Focus);
                });
                (selected, actions.len())
            };
            press(Tab);
            assert_eq!(press(ArrowRight), (Demo::Focus, 0));
            press(Tab);
            assert_eq!(press(Enter), (Demo::Focus, 1));
            press(Tab);
            press(Tab);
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
            for _ in 0..3 {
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
            for _ in 0..4 {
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
}
