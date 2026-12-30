use egui::collapsing_header::CollapsingState;
use egui::text::LayoutJob;
use egui::{
    Align, Color32, CursorIcon, FontId, Frame, Layout, Margin, Rect, RichText, ScrollArea, Sense,
    Shape, Stroke, StrokeKind, TextFormat, Ui, UiBuilder, vec2,
};

use crate::glass;
use crate::icons::{self, Icon};
use crate::l10n::{message, text as tr};
use crate::theme::{self, Palette, Tier};
use crate::ui::{ChromeContext, UiAction, application_icon};
use crate::updates::Status;
use crate::widgets::action_button;

use super::frame::{builtin_card, builtin_page_rect, centre_builtin_column, paint_builtin_page};
use super::settings_page::{headline_row, icon_tile, update_icon, weighted};

const GITHUB_RELEASES: &str = "https://github.com/Goddv/Heion/releases";
/// Every release, from the full changelog developers read on GitHub.
const HISTORY: &str = include_str!("../../CHANGELOG.md");
/// The same releases told plainly, for the people using Heion. A release with
/// no notes here shows its changelog entry instead.
const NOTES: &str = include_str!("../../RELEASE_NOTES.md");

/// A release's plain notes, if it has any.
fn plain_notes(version: &str) -> Option<&'static str> {
    NOTES.split("\n## ").skip(1).find_map(|release| {
        let (heading, body) = release.split_once('\n')?;
        let heading_version = heading.split(" — ").next()?.trim();
        (heading_version == version && !body.trim().is_empty()).then_some(body)
    })
}

// On release day the next Unreleased section is still empty. Open the
// first entry with notes, so the installed version is immediately visible.
fn releases(history: &str) -> impl Iterator<Item = (&str, &str)> {
    history
        .split("\n## ")
        .skip(1)
        .filter_map(|release| release.split_once('\n'))
        .filter(|(_, body)| !body.trim().is_empty())
}

mod tour;
use tour::fjord_news;
#[cfg(test)]
use tour::fjord_preview;

pub(super) fn draw(
    root: &mut Ui,
    chrome: &ChromeContext,
    content: Rect,
    actions: &mut Vec<UiAction>,
) {
    let palette = &chrome.palette;
    paint_builtin_page(root, content, palette);
    let bounds = centre_builtin_column(builtin_page_rect(
        content,
        chrome.window_controls_room(content),
    ));
    let mut pane = root.new_child(
        UiBuilder::new()
            .max_rect(bounds)
            .layout(Layout::top_down(Align::Min)),
    );
    pane.shrink_clip_rect(super::builtin_clip(bounds));

    super::builtin_scroll(&mut pane, ScrollArea::vertical(), |ui| {
        fjord_news(ui, palette, actions);
        ui.add_space(16.0);
        let updates = chrome.updates;
        status_card(ui, palette, updates, actions);
        if !updates.version.is_empty() {
            ui.add_space(16.0);
            ui.label(
                RichText::new(message(
                    "updates-next-version",
                    [("version", updates.version.as_str().into())],
                ))
                .size(18.0)
                .strong()
                .color(palette.text),
            );
            if updates.bytes > 0 {
                let size_key = if updates.full_download {
                    "updates-full-download-size"
                } else {
                    "updates-download-size"
                };
                ui.label(
                    RichText::new(message(
                        size_key,
                        [("size", crate::downloads::format_bytes(updates.bytes).into())],
                    ))
                    .size(12.0)
                    .color(palette.text_muted),
                );
            }
            if !updates.notes.is_empty() {
                release_body(ui, palette, &updates.notes);
            }
        }
        ui.add_space(22.0);
        ui.label(weighted(tr("updates-history"), 18.0, 620.0, palette.text));
        ui.add_space(10.0);
        let installed = crate::updates::installed_version();
        for (index, (heading, body)) in releases(HISTORY).enumerate() {
            let (version, date) = heading
                .split_once(" — ")
                .map_or((heading.trim(), ""), |(version, date)| {
                    (version.trim(), date.trim())
                });
            release_card(
                ui,
                palette,
                version,
                date,
                body,
                version == installed,
                index == 0,
            );
            ui.add_space(10.0);
        }
        ui.add_space(16.0);
    });
}

fn status_card(
    ui: &mut Ui,
    palette: &Palette,
    updates: &crate::updates::Snapshot,
    actions: &mut Vec<UiAction>,
) {
    let card = builtin_card(palette).inner_margin(Margin::symmetric(18, 10));
    super::show_card(ui, palette, card, |ui| {
        ui.set_min_width(ui.available_width());
        let size = vec2(40.0, 40.0);
        let picture = |ui: &mut Ui| {
            let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
            icon_tile(ui.painter(), rect, update_icon(updates.status), palette);
        };
        headline_row(
            ui,
            palette,
            (size, picture),
            tr("updates-title"),
            Some(updates.label()),
            |ui| {
                if updates.can_install
                    && action_button(ui, palette, Icon::Download, tr("updates-install-now"), true)
                        .clicked()
                {
                    actions.push(UiAction::InstallUpdate);
                }
                if updates.can_restart
                    && action_button(ui, palette, Icon::Reload, tr("updates-restart-now"), true)
                        .clicked()
                {
                    actions.push(UiAction::RestartToUpdate);
                }
                if matches!(
                    updates.status,
                    Status::Unavailable
                        | Status::InstallRequired
                        | Status::Manual
                        | Status::NoCompatible
                        | Status::Failed
                ) && action_button(ui, palette, Icon::ExternalLink, tr("updates-github"), false)
                    .clicked()
                {
                    actions.push(UiAction::OpenAddress(GITHUB_RELEASES.into()));
                }
            },
        );
        if matches!(
            updates.status,
            Status::Available | Status::Ready | Status::Manual
        ) {
            if updates.reminder_scheduled {
                ui.label(
                    RichText::new(tr("updates-reminder-scheduled"))
                        .size(12.0)
                        .color(palette.text_muted),
                );
            } else if action_button(
                ui,
                palette,
                Icon::Clock,
                tr("updates-remind-tomorrow"),
                false,
            )
            .clicked()
            {
                actions.push(UiAction::ConfigureUpdates(
                    crate::updates::Preference::RemindTomorrow,
                ));
            }
        }
    });
}

/// One release in the history: its version, date and whether it is the one
/// running, over notes that fold open. The newest starts open.
fn release_card(
    ui: &mut Ui,
    palette: &Palette,
    version: &str,
    date: &str,
    body: &str,
    installed: bool,
    open: bool,
) {
    let id = ui.make_persistent_id(("release", version));
    let mut state = CollapsingState::load_with_default_open(ui.ctx(), id, open);
    let card = builtin_card(palette).inner_margin(Margin::symmetric(18, 14));
    let mut hit = Rect::NOTHING;
    let mut focused = false;
    super::show_card(ui, palette, card, |ui| {
        // Above the card fill and below the header text.
        let highlight = ui.painter().add(Shape::Noop);
        ui.set_min_width(ui.available_width());
        let header = ui
            .horizontal(|ui| {
                ui.label(weighted(version, 17.0, 620.0, palette.text));
                if installed {
                    ui.add_space(4.0);
                    badge(ui, palette, tr("updates-installed-badge"));
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let (chevron, _) = ui.allocate_exact_size(vec2(16.0, 16.0), Sense::hover());
                    let openness = state.openness(ui.ctx());
                    icons::draw_icon_turned(
                        ui.painter(),
                        chevron.center(),
                        chevron.height(),
                        Icon::CaretRight,
                        palette.text_muted,
                        1.0,
                        openness * std::f32::consts::FRAC_PI_2,
                    );
                    if !date.is_empty() {
                        ui.add_space(6.0);
                        ui.label(RichText::new(date).size(12.0).color(palette.text_muted));
                    }
                });
            })
            .response;
        // The whole top of the card opens it, not just the line of text.
        hit = header.rect.expand2(vec2(18.0, 14.0));
        let header = ui
            .interact(hit, id.with("header"), Sense::click())
            .on_hover_cursor(CursorIcon::PointingHand);
        header.widget_info(|| {
            egui::WidgetInfo::selected(
                egui::Role::Button,
                true,
                state.is_open(),
                if date.is_empty() {
                    version.to_owned()
                } else {
                    format!("{version} · {date}")
                },
            )
        });
        let hover = glass::ease_out(ui.ctx().animate_bool_with_time(
            header.id.with("hover"),
            header.hovered(),
            palette.material.animation.min(0.12),
        ));
        if hover > 0.0 {
            ui.painter().set(
                highlight,
                Shape::rect_filled(
                    hit,
                    card.corner_radius,
                    palette.text.gamma_multiply(0.04 * hover),
                ),
            );
        }
        focused = header.has_focus();
        if header.clicked() {
            state.toggle(ui);
        }
        state.show_body_unindented(ui, |ui| {
            ui.add_space(10.0);
            let line = ui.available_rect_before_wrap();
            ui.painter().hline(
                line.x_range(),
                line.top(),
                Stroke::new(1.0, palette.border.gamma_multiply(0.6)),
            );
            ui.add_space(12.0);
            // Look up the plain notes only for releases the reader has opened.
            release_body(ui, palette, plain_notes(version).unwrap_or(body));
        });
    });
    if focused {
        icons::paint_focus(ui, palette, hit, Tier::Card);
    }
}

/// A small accent-tinted label beside a heading.
fn badge(ui: &mut Ui, palette: &Palette, text: &str) {
    Frame::NONE
        .fill(theme::mix(
            palette.bg,
            palette.accent,
            if palette.dark { 0.28 } else { 0.16 },
        ))
        .corner_radius(palette.corner(Tier::Control))
        .inner_margin(Margin::symmetric(7, 2))
        .show(ui, |ui| {
            ui.label(RichText::new(text).size(11.0).strong().color(theme::mix(
                palette.accent_ink(),
                palette.text,
                if palette.dark { 0.35 } else { 0.25 },
            )));
        });
}

/// Release notes as a list: each item beside an accent dot, with **bold**
/// and `code` spans. Text only, which also keeps signed notes out of the
/// browser engine.
fn release_body(ui: &mut Ui, palette: &Palette, body: &str) {
    let mut items: Vec<String> = Vec::new();
    let mut fresh = true;
    for line in body.lines().map(str::trim) {
        if line.is_empty() {
            fresh = true;
        } else if let Some(item) = line.strip_prefix("- ").or_else(|| line.strip_prefix("* ")) {
            items.push(item.to_owned());
            fresh = false;
        } else if let Some(heading) = line.strip_prefix("### ") {
            items.push(format!("### {heading}"));
            fresh = true;
        } else if fresh || items.is_empty() {
            items.push(format!("\u{0}{line}"));
            fresh = false;
        } else if let Some(last) = items.last_mut() {
            last.push(' ');
            last.push_str(line);
        }
    }
    ui.spacing_mut().item_spacing.y = 8.0;
    for (index, item) in items.into_iter().enumerate() {
        if let Some(heading) = item.strip_prefix("### ") {
            if index > 0 {
                ui.add_space(6.0);
            }
            ui.label(weighted(heading, 15.0, 620.0, palette.text));
        } else if let Some(paragraph) = item.strip_prefix('\u{0}') {
            ui.label(rich_text(palette, paragraph));
        } else {
            ui.horizontal_top(|ui| {
                let (dot, _) = ui.allocate_exact_size(vec2(14.0, 18.0), Sense::hover());
                ui.painter().circle_filled(
                    egui::pos2(dot.left() + 4.0, dot.top() + 9.0),
                    2.5,
                    palette.accent_ink(),
                );
                ui.add(egui::Label::new(rich_text(palette, &item)).wrap());
            });
        }
    }
}

/// `text` laid out with its **bold** and `code` spans.
fn rich_text(palette: &Palette, text: &str) -> LayoutJob {
    let mut job = LayoutJob::default();
    job.wrap.max_width = f32::INFINITY;
    for (code_index, part) in text.split('`').enumerate() {
        if code_index % 2 == 1 {
            job.append(
                part,
                0.0,
                TextFormat {
                    font_id: FontId::monospace(12.0),
                    color: palette.text,
                    background: palette.surface_hover,
                    ..Default::default()
                },
            );
            continue;
        }
        for (bold_index, span) in part.split("**").enumerate() {
            let color = if bold_index % 2 == 1 {
                palette.text
            } else {
                theme::mix(palette.text, palette.text_muted, 0.25)
            };
            let font_id = FontId::proportional(13.5);
            let format = if bold_index % 2 == 1 {
                TextFormat {
                    font_id,
                    color,
                    extra_letter_spacing: 0.1,
                    ..Default::default()
                }
            } else {
                TextFormat::simple(font_id, color)
            };
            job.append(span, 0.0, format);
        }
    }
    job
}

#[cfg(test)]
mod tests {
    use super::{HISTORY, NOTES, plain_notes};

    #[test]
    fn empty_unreleased_notes_do_not_hide_the_newest_release() {
        let history = "# History\n\n## Unreleased\n\n## 1.0 — Today\n\n- A fix";
        assert_eq!(super::releases(history).next().unwrap().0, "1.0 — Today");
        let pending = "# History\n\n## Unreleased\n- A fix";
        assert_eq!(super::releases(pending).next().unwrap().0, "Unreleased");
    }

    #[test]
    fn feature_button_keeps_platform_corners_when_hovered_and_focused() {
        use crate::theme;
        use egui::{Event, Key, Shape};
        for dark in [true, false] {
            let ctx = egui::Context::default();
            crate::redraw::install_fonts(&ctx);
            let palette = theme::resolve(
                theme::ThemeMode::Auto,
                dark,
                theme::AccentColor::Sky,
                &theme::Appearance::default(),
            );
            theme::apply(&ctx, &palette);
            let fill = palette.accent;
            for (step, events) in [
                vec![],
                vec![Event::PointerMoved(egui::pos2(40.0, 18.0))],
                vec![Event::Key {
                    key: Key::Tab,
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers: egui::Modifiers::NONE,
                }],
            ]
            .into_iter()
            .enumerate()
            {
                let mut output = ctx.run_ui(
                    egui::RawInput {
                        events,
                        ..Default::default()
                    },
                    |ui| {
                        super::action_button(
                            ui,
                            &palette,
                            super::Icon::ShieldCheck,
                            "Site permissions",
                            true,
                        );
                    },
                );
                output.textures_delta.clear();
                let mut rects = output.shapes.iter().filter_map(|shape| match &shape.shape {
                    Shape::Rect(rect) => Some(rect),
                    _ => None,
                });
                // Shared actions lighten under the pointer. The fill and the
                // focus stroke must still describe exactly the same shape.
                let button = rects
                    .clone()
                    .find(|r| r.fill.is_opaque())
                    .expect("action surface");
                if step == 0 {
                    assert_eq!(button.fill, fill);
                } else {
                    assert!(button.fill.intensity() >= fill.intensity());
                }
                let radius = crate::widgets::control_radius(button.rect);
                assert_eq!(button.corner_radius, egui::CornerRadius::same(radius as u8));
                if step == 2 {
                    // Hover changes the surface, and may change which ink
                    // meets contrast on that precise colour.
                    let ink = palette.ink_on(button.fill).0;
                    let focus = rects.find(|r| r.stroke.color == ink).expect("focus ring");
                    assert_eq!(focus.rect, button.rect);
                    assert_eq!(focus.corner_radius, button.corner_radius);
                }
            }
        }
    }

    #[test]
    fn a_pointer_click_switches_the_fjord_picture_once() {
        use crate::theme::{self, ThemeMode};

        let ctx = egui::Context::default();
        crate::redraw::install_fonts(&ctx);
        let palette = theme::resolve(
            ThemeMode::Dark,
            true,
            theme::AccentColor::Sky,
            &theme::Appearance::default(),
        );
        let pos = egui::pos2(80.0, 60.0);
        let button = |pressed| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        for (events, expected) in [
            (vec![egui::Event::PointerMoved(pos)], true),
            (vec![button(true)], true),
            (vec![button(false)], false),
            (vec![], false),
            (vec![button(true)], false),
            (vec![button(false)], true),
        ] {
            let input = egui::RawInput {
                events,
                ..Default::default()
            };
            let mut output = ctx.run_ui(input, |ui| {
                let id = ui.next_auto_id().with(palette.dark);
                super::fjord_preview(ui, &palette);
                assert_eq!(ctx.data(|d| d.get_temp::<bool>(id)), Some(expected));
            });
            output.textures_delta.clear();
        }
    }

    #[test]
    fn fjord_preview_switches_locally_and_opens_new_tab_settings_and_appearance() {
        use crate::theme::{self, ThemeMode};
        use egui::Key::{Enter, Tab};

        for (mode, width) in [(ThemeMode::Light, 320.0), (ThemeMode::Dark, 720.0)] {
            let ctx = egui::Context::default();
            crate::redraw::install_fonts(&ctx);
            let mut palette = theme::resolve(
                mode,
                true,
                theme::AccentColor::Custom(63, 182, 135),
                &theme::Appearance::default(),
            );
            palette.material.animation = 0.0;
            let mut actions = Vec::new();
            // Grip, Tab Management, the first two chapters. Choosing Horizon
            // transfers focus to its picture so Return can switch day/night.
            let keys = [Tab, Tab, Tab, Tab, Enter, Enter, Tab, Enter, Tab, Enter];
            for (step, key) in keys.into_iter().enumerate() {
                for pressed in [true, false] {
                    let input = egui::RawInput {
                        events: vec![egui::Event::Key {
                            key,
                            physical_key: None,
                            pressed,
                            repeat: false,
                            modifiers: egui::Modifiers::NONE,
                        }],
                        ..Default::default()
                    };
                    let mut output = ctx.run_ui(input, |ui| {
                        let area =
                            egui::Rect::from_min_size(ui.cursor().min, egui::vec2(width, 800.0));
                        let mut pane = ui.new_child(egui::UiBuilder::new().max_rect(area));
                        super::fjord_news(&mut pane, &palette, &mut actions);
                        assert!(pane.min_rect().width() <= width + 1.0);
                    });
                    if step == 4 && !pressed {
                        assert!(
                            output.shapes.iter().any(|shape| matches!(
                                &shape.shape, egui::Shape::Rect(r)
                                    if r.fill == palette.accent && r.rect.width() > 64.0
                                        && (28.0..=44.0).contains(&r.rect.height())
                            )),
                            "Backdrop should use the current accent"
                        );
                    }
                    output.textures_delta.clear();
                }
                if matches!(step, 4 | 5) {
                    let preview = ctx.memory(egui::Memory::focused).unwrap();
                    let dark = ctx.data(|d| d.get_temp::<bool>(preview.with(palette.dark)));
                    assert_eq!(
                        dark,
                        Some(if step == 4 {
                            palette.dark
                        } else {
                            !palette.dark
                        })
                    );
                    assert!(actions.is_empty());
                }
            }
            assert!(matches!(
                actions.as_slice(),
                [
                    super::UiAction::OpenSetting("newtab-backdrop"),
                    super::UiAction::OpenSetting("settings-base")
                ]
            ));
        }
    }

    #[test]
    fn update_preview_fits_both_widths_without_opening_a_site() {
        use crate::theme;
        let ctx = egui::Context::default();
        crate::redraw::install_fonts(&ctx);
        let palette = theme::resolve(
            theme::ThemeMode::Dark,
            true,
            theme::AccentColor::Sky,
            &theme::Appearance::default(),
        );
        let mut actions = Vec::new();
        let mut heights = Vec::new();
        for width in [320.0, 720.0] {
            let mut height = 0.0;
            let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
                let area = egui::Rect::from_min_size(ui.cursor().min, egui::vec2(width, 800.0));
                let mut pane = ui.new_child(egui::UiBuilder::new().max_rect(area));
                super::fjord_news(&mut pane, &palette, &mut actions);
                assert!(pane.min_rect().width() <= width + 1.0);
                height = pane.min_rect().height();
            });
            output.textures_delta.clear();
            heights.push(height);
        }
        assert!(
            heights[0] > heights[1],
            "the narrow layout stacks its controls"
        );
        assert!(actions.is_empty());
    }

    fn versions(file: &str) -> Vec<&str> {
        file.split("\n## ")
            .skip(1)
            .filter_map(|release| release.split([' ', '\n']).next())
            .collect()
    }

    #[test]
    fn plain_notes_name_only_changelog_releases() {
        let changelog = versions(HISTORY);
        for version in versions(NOTES) {
            assert!(
                changelog.contains(&version),
                "{version} is not in CHANGELOG.md"
            );
        }
    }

    /// Software centres list releases from the Linux metadata, so it names
    /// the newest one too.
    #[test]
    fn linux_metadata_lists_the_newest_release() {
        const METAINFO: &str =
            include_str!("../../assets/linux/io.github.Goddv.Heion.metainfo.xml");
        let newest = versions(HISTORY)
            .into_iter()
            .find(|version| *version != "Unreleased")
            .expect("a released version");
        let first = METAINFO
            .split("<release version=\"")
            .nth(1)
            .and_then(|rest| rest.split('"').next());
        assert_eq!(
            first,
            Some(newest),
            "list {newest} first in the metainfo releases"
        );
    }

    #[test]
    fn the_newest_release_has_plain_notes() {
        let newest = versions(HISTORY)
            .into_iter()
            .find(|version| *version != "Unreleased")
            .expect("a released version");
        assert!(
            plain_notes(newest).is_some(),
            "add {newest} to RELEASE_NOTES.md"
        );
    }
}
