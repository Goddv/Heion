use egui::collapsing_header::CollapsingState;
use egui::text::LayoutJob;
use egui::{
    Align, Color32, CursorIcon, FontId, Frame, Layout, Margin, Rect, RichText, ScrollArea, Sense,
    Stroke, TextFormat, Ui, UiBuilder, vec2,
};

use crate::icons::{self, Icon};
use crate::l10n::{message, text as tr};
use crate::theme::{self, Palette, Tier};
use crate::ui::{ChromeContext, UiAction, application_icon};
use crate::updates::Status;

use super::frame::{builtin_card, builtin_page_rect, centre_builtin_column, paint_builtin_page};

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
        (heading_version == version).then_some(body)
    })
}

pub(super) fn draw(
    root: &mut Ui,
    chrome: &ChromeContext,
    content: Rect,
    actions: &mut Vec<UiAction>,
) {
    let palette = &chrome.palette;
    paint_builtin_page(root, content, palette);
    let bounds = centre_builtin_column(builtin_page_rect(content, chrome.window_controls_room()));
    let mut pane = root.new_child(
        UiBuilder::new()
            .max_rect(bounds)
            .layout(Layout::top_down(Align::Min)),
    );
    pane.shrink_clip_rect(bounds);

    ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(&mut pane, |ui| {
            ui.label(
                RichText::new(tr("updates-title"))
                    .size(26.0)
                    .strong()
                    .color(palette.text),
            );
            ui.add_space(14.0);
            let updates = chrome.updates;
            let tint = if palette.dark { 0.12 } else { 0.07 };
            let base = if palette.dark {
                palette.bg
            } else {
                Color32::WHITE
            };
            builtin_card(palette)
                .fill(theme::mix(base, palette.accent, tint))
                .show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    ui.horizontal(|ui| {
                        if let Some(icon) = application_icon(ui, palette.dark) {
                            ui.image((icon.id(), egui::vec2(48.0, 48.0)));
                        }
                        ui.add_space(5.0);
                        ui.vertical(|ui| {
                            ui.label(
                                RichText::new(tr("updates-installed"))
                                    .size(12.0)
                                    .color(palette.text_muted),
                            );
                            ui.label(
                                RichText::new(format!(
                                    "{} {}",
                                    heion_core::APP_NAME,
                                    crate::updates::installed_version()
                                ))
                                .size(20.0)
                                .strong()
                                .color(palette.text),
                            );
                        });
                    });
                    ui.add_space(10.0);
                    ui.label(
                        RichText::new(updates.label())
                            .size(13.0)
                            .color(palette.text),
                    );
                    update_buttons(ui, updates, actions);
                    if matches!(
                        updates.status,
                        Status::Unavailable
                            | Status::InstallRequired
                            | Status::Manual
                            | Status::NoCompatible
                            | Status::Failed
                    ) && ui.link(tr("updates-github")).clicked()
                    {
                        actions.push(UiAction::OpenAddress(GITHUB_RELEASES.into()));
                    }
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
                        } else if ui.link(tr("updates-remind-tomorrow")).clicked() {
                            actions.push(UiAction::ConfigureUpdates(
                                crate::updates::Preference::RemindTomorrow,
                            ));
                        }
                    }
                });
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
            ui.label(
                RichText::new(tr("updates-history"))
                    .size(18.0)
                    .strong()
                    .color(palette.text),
            );
            ui.add_space(10.0);
            let installed = crate::updates::installed_version();
            for (index, release) in HISTORY.split("\n## ").skip(1).enumerate() {
                let Some((heading, body)) = release.split_once('\n') else {
                    continue;
                };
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
                    plain_notes(version).unwrap_or(body),
                    version == installed,
                    index == 0,
                );
                ui.add_space(10.0);
            }
            ui.add_space(16.0);
        });
}

/// Install or restart, where the updater leaves that to the window (Linux and
/// Windows).
pub(super) fn update_buttons(
    ui: &mut Ui,
    updates: &crate::updates::Snapshot,
    actions: &mut Vec<UiAction>,
) {
    if !updates.can_install && !updates.can_restart {
        return;
    }
    ui.add_space(8.0);
    ui.horizontal_wrapped(|ui| {
        if updates.can_install && ui.button(tr("updates-install-now")).clicked() {
            actions.push(UiAction::InstallUpdate);
        }
        if updates.can_restart && ui.button(tr("updates-restart-now")).clicked() {
            actions.push(UiAction::RestartToUpdate);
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
    builtin_card(palette)
        .inner_margin(Margin::symmetric(18, 14))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            let header = ui
                .horizontal(|ui| {
                    ui.label(
                        RichText::new(version)
                            .size(17.0)
                            .strong()
                            .color(palette.text),
                    );
                    if installed {
                        ui.add_space(4.0);
                        badge(ui, palette, tr("updates-installed-badge"));
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let (chevron, _) = ui.allocate_exact_size(vec2(16.0, 16.0), Sense::hover());
                        let openness = state.openness(ui.ctx());
                        let icon = if openness > 0.5 {
                            Icon::CaretDown
                        } else {
                            Icon::CaretRight
                        };
                        icons::draw_icon(ui.painter(), chevron, icon, palette.text_muted);
                        if !date.is_empty() {
                            ui.add_space(6.0);
                            ui.label(RichText::new(date).size(12.0).color(palette.text_muted));
                        }
                    });
                })
                .response;
            let header = ui
                .interact(header.rect, id.with("header"), Sense::click())
                .on_hover_cursor(CursorIcon::PointingHand);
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
                release_body(ui, palette, body);
            });
        });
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
                palette.accent,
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
    for item in items {
        if let Some(heading) = item.strip_prefix("### ") {
            ui.label(
                RichText::new(heading)
                    .size(12.0)
                    .strong()
                    .color(palette.text_muted),
            );
        } else if let Some(paragraph) = item.strip_prefix('\u{0}') {
            ui.label(rich_text(palette, paragraph));
        } else {
            ui.horizontal_top(|ui| {
                let (dot, _) = ui.allocate_exact_size(vec2(14.0, 18.0), Sense::hover());
                ui.painter().circle_filled(
                    egui::pos2(dot.left() + 4.0, dot.top() + 9.0),
                    2.5,
                    palette.accent,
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
