//! The examples run offline and keep their state on this page. Only the
//! explicit Settings button can leave it. The counter needs no extension.
use super::*;
use crate::scene::{Look, Scene};
use crate::ui::{afterglow, show_card};
use crate::widgets;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Step {
    #[default]
    Start,
    Waiting,
    Done,
}

impl Step {
    fn next(self) -> Self {
        match self {
            Self::Start => Self::Waiting,
            Self::Waiting => Self::Done,
            Self::Done => Self::Start,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Demo {
    Extensions,
    Streaming,
}

impl Demo {
    const ALL: [Self; 2] = [Self::Extensions, Self::Streaming];

    fn label(self) -> &'static str {
        tr(match self {
            Self::Extensions => "extensions-title",
            Self::Streaming => "updates-stream-title",
        })
    }

    fn preview(self, ui: &mut Ui, p: &Palette, keyboard: bool) {
        Frame::NONE
            .fill(p.surface)
            .stroke(Stroke::new(1., p.hairline()))
            .corner_radius(p.corner(Tier::Card))
            .inner_margin(12)
            .show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.spacing_mut().item_spacing = vec2(6., 8.);
                badge(ui, p, tr("updates-offline-demo"));
                if self == Self::Extensions {
                    counter(ui, p, keyboard);
                    return;
                }
                let id = ui.make_persistent_id("step");
                let step = ui.data(|d| d.get_temp::<Step>(id)).unwrap_or_default();
                let duration = p.material.animation.min(0.25);
                let done =
                    ui.ctx()
                        .animate_bool_with_time(id.with("done"), step == Step::Done, duration);
                let sought =
                    ui.ctx()
                        .animate_bool_with_time(id.with("seek"), step != Step::Start, duration);
                let (stage, _) =
                    ui.allocate_exact_size(vec2(ui.available_width(), 88.), Sense::hover());
                stream(ui, p, stage, step, sought, done);
                let (status, icon, action) = match step {
                    Step::Start => ("tabs-state-playing", Icon::SkipForward, "updates-try-seek"),
                    Step::Waiting => ("updates-stream-wait", Icon::Play, "updates-try-append"),
                    Step::Done => ("updates-stream-playing", Icon::Reset, "updates-try-again"),
                };
                let label = ui.label(weighted(tr(status), 13., 600., p.text));
                ui.ctx().accesskit_node_builder(label.id, |node| {
                    node.set_live(egui::accesskit::Live::Polite);
                });
                let button = action_button(ui, p, icon, tr(action), true);
                if keyboard {
                    button.request_focus();
                }
                if button.clicked() {
                    ui.data_mut(|d| d.insert_temp(id, step.next()));
                    ui.ctx().request_repaint();
                }
            });
    }

    /// Stacked equivalent of the wide segmented control. Keep the entire
    /// row clickable even when a translated chapter name wraps.
    fn chapter(self, ui: &mut Ui, palette: &Palette, label: &str, selected: bool) -> bool {
        let icon = match self {
            Self::Extensions => Icon::Extensions,
            Self::Streaming => Icon::Film,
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
        ui.horizontal_wrapped(|ui| {
            if let Some(icon) = application_icon(ui, palette.dark) {
                ui.image((icon.id(), vec2(28., 28.)));
            }
            ui.label(weighted(heion_core::APP_NAME, 17., 650., palette.text));
            ui.label(
                RichText::new(format!(
                    "{} v{}",
                    tr("updates-installed-badge"),
                    crate::updates::installed_version()
                ))
                .size(12.)
                .color(palette.text_muted),
            );
        });
        if releases(HISTORY)
            .next()
            .is_some_and(|(version, _)| version.trim() == "Unreleased")
        {
            ui.label(weighted(
                tr("updates-preview"),
                12.,
                600.,
                palette.accent_ink(),
            ));
        }
        let (title, summary) = match self {
            Self::Extensions => ("updates-store-title", "updates-store-summary"),
            Self::Streaming => ("updates-stream-title", "updates-stream-summary"),
        };
        ui.label(weighted(tr(title), 25., 650., palette.text));
        ui.label(
            RichText::new(tr(summary))
                .size(14.)
                .color(palette.text_muted),
        );
        if self == Self::Extensions
            && action_button(ui, palette, Icon::Extensions, tr("extensions-title"), false).clicked()
        {
            actions.push(UiAction::OpenSetting("extensions-title"));
        }
    }
}

/// A local stand-in for a toolbar popup. Keep the two buttons in the same
/// place as the value changes, including when a translation wraps to two rows.
fn counter(ui: &mut Ui, p: &Palette, keyboard: bool) {
    let id = ui.make_persistent_id("counter");
    let count = ui.data(|d| d.get_temp::<u32>(id)).unwrap_or_default();
    let (stage, display) = ui.allocate_exact_size(vec2(ui.available_width(), 112.), Sense::hover());
    let title = tr("updates-counter");
    display.widget_info(|| {
        egui::WidgetInfo::labeled(egui::Role::Label, true, format!("{title} {count}"))
    });
    ui.ctx().accesskit_node_builder(display.id, |node| {
        node.set_live(egui::accesskit::Live::Polite);
    });
    if ui.is_rect_visible(stage) {
        let painter = ui.painter_at(stage);
        let ink = p.accent_ink();
        painter.add(afterglow::wash(
            stage,
            p.rounding(Tier::Control, stage),
            theme::mix(p.bg, p.accent, 0.13),
            p.bg,
        ));
        let label = painter.layout_job(weighted(title, 13., 600., p.text));
        let at = stage.center_top() + vec2(10., 19.);
        icons::draw_icon(
            &painter,
            Rect::from_center_size(at - vec2(label.size().x * 0.5 + 13., 0.), vec2(15., 15.)),
            Icon::Extensions,
            ink,
        );
        painter.galley(at - label.size() * 0.5, label, p.text);
        let digits = count.to_string();
        let size = (stage.width() / digits.len() as f32).min(44.);
        let number = painter.layout_job(weighted(&digits, size, 620., p.text));
        painter.galley(stage.center() - number.size() * 0.5, number, p.text);

        // A ruler moves one tick under the centre mark on each press.
        // The number updates immediately, even during a burst of clicks.
        let position = ui.ctx().animate_value_with_time(
            id.with("ruler"),
            count as f32,
            p.material.animation.min(0.16),
        );
        let spacing = (stage.width() / 22.).min(12.);
        let centre = stage.center_bottom() - vec2(0., 14.);
        for tick in -10..=10 {
            let offset = tick as f32 - position.fract();
            let major = (tick as f32 + position.floor()).rem_euclid(5.) == 0.;
            let alpha = (1. - offset.abs() / 11.) * 0.5;
            let rect = Rect::from_center_size(
                centre + vec2(offset * spacing, 0.),
                vec2(2., if major { 12. } else { 6. }),
            );
            painter.rect_filled(rect, 1., ink.gamma_multiply(alpha));
        }
        painter.rect_filled(Rect::from_center_size(centre, vec2(3., 16.)), 2., ink);
    }

    ui.horizontal_wrapped(|ui| {
        let add = action_button(ui, p, Icon::Plus, tr("updates-counter-add"), true);
        if keyboard {
            add.request_focus();
        }
        let reset = action_button(ui, p, Icon::Reset, tr("updates-counter-reset"), false);
        if add.clicked() || reset.clicked() {
            let next = if reset.clicked() {
                0
            } else {
                count.saturating_add(1)
            };
            ui.data_mut(|d| d.insert_temp(id, next));
            ui.ctx().request_repaint();
        }
    });
}

// Keep the last frame on screen while the playhead points into a gap.
// A new segment fills the gap and extends the end, then the picture changes.
fn stream(ui: &Ui, p: &Palette, stage: Rect, step: Step, sought: f32, done: f32) {
    if !ui.is_rect_visible(stage) {
        return;
    }
    let painter = ui.painter_at(stage);
    let frame = stage.with_max_y(stage.bottom() - 13.);
    let look = Look::new(
        Scene::Fjord,
        p.dark != (step == Step::Done),
        p.accent,
        0.25,
        frame.height() * 0.6,
    );
    crate::scene::picture(&painter, frame, p.corner(Tier::Control), look);
    let stamp = match step {
        Step::Start => "0:08 / 0:45",
        Step::Waiting => "0:35 / 0:45",
        Step::Done => "0:36 / 1:00",
    };
    let clock = Rect::from_min_size(frame.left_bottom() + vec2(8., -28.), vec2(94., 21.));
    painter.rect_filled(clock, 7., Color32::from_black_alpha(192));
    painter.text(
        clock.center(),
        egui::Align2::CENTER_CENTER,
        stamp,
        FontId::monospace(11.5),
        Color32::WHITE,
    );
    let track = stage.with_min_y(stage.bottom() - 6.).shrink2(vec2(4., 1.));
    let segment = |from: f32, to: f32, color| {
        let rect = track
            .with_min_x(track.left() + track.width() * from)
            .with_max_x(track.left() + track.width() * to);
        painter.rect_filled(rect, 2., color);
    };
    segment(0., 1., p.text_muted.gamma_multiply(0.2));
    segment(0., 0.4 + done * 0.6, p.accent_ink());
    segment(0.88, 1., p.accent_ink());
    let position = (8. + sought * 27. + done) / (45. + done * 15.);
    let head = egui::pos2(track.left() + track.width() * position, track.center().y);
    painter.circle_filled(head, 5., p.text);
    painter.circle_filled(head, 2., p.surface);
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
    let demo = ui
        .ctx()
        .data(|d| d.get_temp(id))
        .unwrap_or(Demo::Extensions);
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
                    demo.preview(ui, palette, keyboard);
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
        let labels = Demo::ALL.map(|item| format!("0{}  {}", item as usize + 1, item.label()));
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
    use egui::Key::{Enter, Tab};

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
                    Demo::Streaming.chapter(ui, &palette, "02  Streaming", false),
                    clicked
                );
            })
            .textures_delta
            .clear();
        }
    }

    #[test]
    fn tab_and_shift_tab_follow_focus_from_the_preview_through_release_history() {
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
            // Add one, reset, settings, chapters, status link and two versions.
            let mut path = Vec::new();
            for _ in 0..Demo::ALL.len() + 6 {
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
            // Add one, reset, Extensions, both chapters, then the
            // local build's releases link. No intervening disclosure.
            for key in std::iter::repeat_n(Tab, Demo::ALL.len() + 4).chain([Enter]) {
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
    fn tour_keys_reach_both_examples_and_only_settings_leaves_the_card() {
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
            let mut press = |key, expected: &'static str| {
                let mut draw = |ui: &mut Ui| {
                    ui.set_width(width);
                    release_tour(ui, &palette, &mut actions);
                    assert!(ui.min_rect().width() <= width + 1.);
                };
                press_key(&ctx, key, &mut draw);
                let mut output = ctx.run_ui(Default::default(), draw);
                output.textures_delta.clear();
                assert!(
                    output.shapes.iter().any(|s| matches!(&s.shape,
                    Shape::Text(t) if t.galley.text() == expected)),
                    "missing {expected}"
                );
            };
            press(Tab, tr("updates-counter-add"));
            press(Enter, "1");
            press(egui::Key::Space, "2");
            press(Tab, tr("updates-counter-reset"));
            press(Enter, "0");
            press(Tab, tr("extensions-title"));
            press(Enter, tr("extensions-title"));
            press(Tab, tr("extensions-title"));
            press(Tab, tr("extensions-title"));
            press(Enter, tr("updates-try-seek"));
            press(Enter, tr("updates-stream-wait"));
            press(Enter, tr("updates-stream-playing"));
            press(Enter, tr("updates-try-seek"));
            assert!(matches!(
                actions.as_slice(),
                [UiAction::OpenSetting("extensions-title")]
            ));
        }
    }

    #[test]
    fn pointer_cycles_the_local_examples() {
        let ctx = egui::Context::default();
        crate::redraw::install_fonts(&ctx);
        let palette = theme::resolve(
            theme::ThemeMode::Light,
            false,
            theme::AccentColor::Sky,
            &theme::Appearance::default(),
        );
        for demo in Demo::ALL {
            let frame = |events| {
                let input = egui::RawInput {
                    events,
                    ..Default::default()
                };
                let mut output = ctx.run_ui(input, |ui| {
                    ui.set_width(230.);
                    ui.push_id(demo as usize, |ui| demo.preview(ui, &palette, false));
                });
                output.textures_delta.clear();
                output.shapes
            };
            let steps = match demo {
                Demo::Extensions => [
                    ("updates-counter-add", "1"),
                    ("updates-counter-add", "2"),
                    ("updates-counter-reset", "0"),
                ],
                Demo::Streaming => [
                    ("updates-try-seek", tr("updates-stream-wait")),
                    ("updates-try-append", tr("updates-stream-playing")),
                    ("updates-try-again", tr("updates-try-seek")),
                ],
            };
            for (key, expected) in steps {
                let pos = frame(vec![])
                    .into_iter()
                    .find_map(|s| match s.shape {
                        Shape::Text(t) if t.galley.text() == tr(key) => {
                            Some(t.pos + t.galley.size() * 0.5)
                        },
                        _ => None,
                    })
                    .expect("visible preview action");
                let click = |pressed| egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed,
                    modifiers: egui::Modifiers::NONE,
                };
                frame(vec![egui::Event::PointerMoved(pos), click(true)]);
                frame(vec![click(false)]);
                assert!(
                    frame(vec![]).iter().any(|s| matches!(&s.shape,
                    Shape::Text(t) if t.galley.text() == expected)),
                    "missing {expected} after {key}"
                );
            }
        }
    }
}
