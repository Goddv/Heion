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

use super::frame::{
    builtin_card, builtin_page_rect, centre_builtin_column, eased_gradient, paint_builtin_page,
};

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

/// Keep the actions local to the bundled feature. Downloaded release notes
/// remain text, even when they contain links.
const FEATURE_LINKS: [(&str, &str); 2] = [
    (
        "updates-youtube-watch",
        "https://www.youtube.com/watch?v=aqz-KE-bpKQ",
    ),
    ("updates-youtube-menu", "https://www.youtube.com/"),
];

// Deepen the blue and amber labels in the save simulation on light surfaces.
fn feature_color(accent: theme::AccentColor, palette: &Palette) -> Color32 {
    let color = accent.color(palette.dark);
    if palette.dark {
        color
    } else {
        theme::mix(color, palette.text, 0.25)
    }
}

fn preview_tile(ui: &mut Ui, palette: &Palette, sky: Color32) -> (Rect, egui::Response) {
    let (rect, response) =
        ui.allocate_exact_size(vec2(ui.available_width(), 128.0), Sense::click());
    let response = response.on_hover_cursor(CursorIcon::PointingHand);
    let painter = ui.painter();
    let base = if palette.dark {
        theme::mix(Color32::BLACK, sky, 0.06)
    } else {
        Color32::WHITE
    };
    let top = theme::mix(base, sky, if response.hovered() { 0.24 } else { 0.14 });
    // Round the solid ends without clipping the gradient mesh.
    let radius = palette.rounding(Tier::Card, rect);
    let mut lower = rect;
    lower.min.y = rect.center().y;
    painter.rect_filled(rect, radius, top);
    painter.rect_filled(lower, radius, base);
    eased_gradient(painter, rect.shrink2(vec2(0.0, radius)), top, base);
    if response.has_focus() {
        icons::paint_focus(ui, palette, rect, Tier::Card);
    }
    (rect, response)
}

#[derive(Clone, Copy, Default)]
enum SampleSave {
    #[default]
    Original,
    Edited,
    Restored,
}

/// The example never writes preferences or touches the browser's site data.
fn save_preview(ui: &mut Ui, palette: &Palette, sky: Color32) {
    use SampleSave::*;
    let (rect, response) = preview_tile(ui, palette, sky);
    let clicked = response.clicked();
    let step = ui.ctx().data_mut(|data| {
        let step = data.get_temp_mut_or_default::<SampleSave>(response.id);
        if clicked {
            *step = match *step {
                Original | Restored => Edited,
                Edited => Restored,
            };
        }
        *step
    });
    let (status, action) = match step {
        Original => (tr("updates-save-original"), tr("updates-save-change")),
        Edited => (tr("updates-save-edited"), tr("updates-save-fail")),
        Restored => (tr("updates-save-restored"), tr("updates-save-retry")),
    };
    let (values, size, color) = match step {
        Edited => (
            tr("updates-save-amber"),
            20.0,
            feature_color(theme::AccentColor::Amber, palette),
        ),
        Original | Restored => (tr("updates-save-blue"), 16.0, sky),
    };
    let demo = tr("updates-save-demo");
    response.widget_info(|| {
        egui::WidgetInfo::labeled(
            egui::Role::Button,
            true,
            format!("{demo}. {values}. {status}. {action}"),
        )
    });
    for (offset, label, size, color) in [
        (-43.0, demo, 12.0, sky),
        (-14.0, values, size, color),
        (12.0, status, 13.0, palette.text),
        (41.0, action, 14.0, sky),
    ] {
        ui.painter().text(
            rect.center() + vec2(0.0, offset),
            egui::Align2::CENTER_CENTER,
            label,
            FontId::proportional(size),
            color,
        );
    }
}

/// A self-contained preview of the play and pause icons. Opening YouTube is
/// a separate action so that viewing Updates never starts a network request.
fn player_preview(ui: &mut Ui, palette: &Palette, sky: Color32) {
    let (rect, response) = preview_tile(ui, palette, sky);
    let clicked = response.clicked();
    let playing = ui.ctx().data_mut(|data| {
        let playing = data.get_temp_mut_or_default::<bool>(response.id);
        if clicked {
            *playing = !*playing;
        }
        *playing
    });
    let (icon, label) = if playing {
        (Icon::Pause, tr("updates-preview-pause"))
    } else {
        (Icon::Play, tr("updates-preview-play"))
    };
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label));
    let painter = ui.painter();
    let center = rect.center() - vec2(0.0, 12.0);
    painter.circle_filled(center, 26.0, sky);
    icons::draw_icon(
        painter,
        Rect::from_center_size(center, vec2(28.0, 28.0)),
        icon,
        palette.ink_on(sky).0,
    );
    painter.text(
        center + vec2(0.0, 44.0),
        egui::Align2::CENTER_CENTER,
        label,
        FontId::proportional(13.0),
        sky,
    );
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

/// Sample the actual window wash over the landscape. The example uses the
/// current accent even when the picture is showing the other time of day.
fn preview_sidebar(painter: &egui::Painter, rect: Rect, palette: &Palette, night: f32) {
    if rect.width() < 150.0 {
        return;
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
    let panel = rect
        .shrink(12.0)
        .with_max_x(rect.left() + (rect.width() * 0.26).clamp(72.0, 112.0));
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
    super::afterglow::chrome(painter, &p, panel, radius, 1.0);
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

/// The picture has a private day/night switch. It never writes a setting
/// or changes the wallpaper in another tab.
fn fjord_preview(ui: &mut Ui, palette: &Palette) {
    let (rect, response) = ui.allocate_exact_size(
        vec2(
            ui.available_width(),
            (ui.available_width() * 0.54).clamp(156.0, 192.0),
        ),
        Sense::click(),
    );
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
    let radius = palette.corner(Tier::Card);
    if ui.is_rect_visible(rect) {
        let visible = crate::scene::fjord_preview_dark(ui.ctx(), dark);
        let night =
            ui.ctx()
                .animate_bool_with_time(response.id, visible, palette.material.animation);
        for (is_dark, alpha) in [(false, 1.0), (true, night)] {
            if alpha == 0.0 || (!is_dark && night == 1.0) {
                continue;
            }
            // The picker already decodes a small version off the UI thread.
            let mut look = crate::scene::Look::new(
                crate::scene::Scene::Fjord,
                is_dark,
                palette.accent,
                0.0,
                0.0,
            );
            look.there = alpha;
            crate::scene::picture(painter, rect, radius, look);
        }
        preview_sidebar(painter, rect, palette, night);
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

fn fjord_news(ui: &mut Ui, palette: &Palette, actions: &mut Vec<UiAction>) {
    super::show_card(ui, palette, builtin_card(palette), |ui| {
        ui.set_min_width(ui.available_width());
        ui.spacing_mut().item_spacing.x = 20.0;
        let roomy = ui.available_width() >= 700.0;
        feature_row(
            ui,
            |ui| fjord_preview(ui, palette),
            |ui| {
                if roomy {
                    ui.add_space(14.0);
                }
                ui.spacing_mut().item_spacing = vec2(8.0, 10.0);
                ui.horizontal_wrapped(|ui| {
                    if let Some(icon) = application_icon(ui, palette.dark) {
                        ui.image((icon.id(), vec2(36.0, 36.0)));
                    }
                    ui.label(super::settings_page::weighted(
                        "Heion Fjord",
                        24.0,
                        650.0,
                        palette.text,
                    ));
                    ui.label(
                        RichText::new(crate::updates::installed_version())
                            .size(13.0)
                            .color(palette.text_muted),
                    );
                });
                ui.label(
                    RichText::new(tr("updates-fjord-summary"))
                        .size(14.0)
                        .color(palette.text_muted),
                );
                ui.add_space(4.0);
                ui.horizontal_wrapped(|ui| {
                    use crate::state::SettingsSection;
                    for (icon, label, section, primary) in [
                        (
                            Icon::Mountains,
                            "newtab-backdrop",
                            SettingsSection::NewTab,
                            true,
                        ),
                        (
                            Icon::Palette,
                            "common-appearance",
                            SettingsSection::Appearance,
                            false,
                        ),
                    ] {
                        if action_button(ui, palette, icon, tr(label), primary).clicked() {
                            actions.push(UiAction::OpenSettingsSection(section));
                        }
                    }
                });
            },
        );
    });
}

fn whats_new(ui: &mut Ui, palette: &Palette, actions: &mut Vec<UiAction>) {
    let sky = feature_color(theme::AccentColor::Sky, palette);
    let surface = if palette.dark {
        theme::mix(Color32::BLACK, sky, 0.17)
    } else {
        theme::mix(Color32::WHITE, sky, 0.05)
    };
    let (text, muted) = palette.ink_on(surface);
    let card = builtin_card(palette).fill(surface);
    super::show_card(ui, palette, card, |ui| {
        ui.set_min_width(ui.available_width());
        ui.horizontal_wrapped(|ui| {
            if let Some(icon) = application_icon(ui, palette.dark) {
                ui.image((icon.id(), vec2(38.0, 38.0)));
            }
            ui.label(
                RichText::new(heion_core::APP_NAME)
                    .size(18.0)
                    .strong()
                    .color(text),
            );
            ui.label(
                RichText::new(format!(
                    "{} · {}",
                    tr("updates-installed"),
                    crate::updates::installed_version()
                ))
                .size(13.0)
                .color(muted),
            );
        });
        ui.add_space(10.0);
        ui.label(
            RichText::new(tr("updates-whats-new"))
                .size(28.0)
                .strong()
                .color(text),
        );
        ui.label(
            RichText::new(tr("updates-save-summary"))
                .size(14.0)
                .color(muted),
        );
        ui.add_space(16.0);
        feature_row(
            ui,
            |ui| save_preview(ui, palette, sky),
            |ui| {
                ui.label(
                    RichText::new(tr("site-data-title"))
                        .size(15.0)
                        .strong()
                        .color(text),
                );
                ui.label(
                    RichText::new(tr("updates-save-settings"))
                        .size(14.0)
                        .color(muted),
                );
                ui.add_space(6.0);
                if action_button(
                    ui,
                    palette,
                    Icon::ShieldCheck,
                    tr("settings-nav-privacy"),
                    true,
                )
                .clicked()
                {
                    actions.push(UiAction::OpenSettingsSection(
                        crate::state::SettingsSection::Privacy,
                    ));
                }
            },
        );
        ui.add_space(12.0);
        let youtube = ui.collapsing(
            RichText::new(tr("updates-youtube-heading")).color(sky),
            |ui| {
                ui.label(
                    RichText::new(tr("updates-youtube-summary"))
                        .size(14.0)
                        .color(muted),
                );
                ui.add_space(8.0);
                feature_row(
                    ui,
                    |ui| player_preview(ui, palette, sky),
                    |ui| {
                        ui.label(
                            RichText::new(tr("updates-try-youtube"))
                                .size(15.0)
                                .strong()
                                .color(text),
                        );
                        ui.add_space(6.0);
                        for (index, (key, address)) in FEATURE_LINKS.iter().copied().enumerate() {
                            let label = format!("{:02}   {}", index + 1, tr(key));
                            if action_button(ui, palette, Icon::ExternalLink, &label, index == 0)
                                .clicked()
                            {
                                actions.push(UiAction::OpenAddress(address.into()));
                            }
                        }
                    },
                );
            },
        );
        if youtube.header_response.has_focus() {
            icons::paint_focus(
                ui,
                palette,
                youtube.header_response.rect.expand(2.0),
                Tier::Field,
            );
        }
    });
}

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
    pane.shrink_clip_rect(bounds);

    ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(&mut pane, |ui| {
            fjord_news(ui, palette, actions);
            ui.add_space(12.0);
            ui.collapsing(tr("updates-whats-new"), |ui| {
                whats_new(ui, palette, actions);
            });
            ui.add_space(16.0);
            let updates = chrome.updates;
            super::show_card(ui, palette, builtin_card(palette), |ui| {
                ui.set_min_width(ui.available_width());
                ui.label(
                    RichText::new(tr("updates-title"))
                        .size(18.0)
                        .strong()
                        .color(palette.text),
                );
                ui.label(
                    RichText::new(updates.label())
                        .size(13.0)
                        .color(palette.text),
                );
                update_buttons(ui, palette, updates, actions);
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
fn update_buttons(
    ui: &mut Ui,
    palette: &Palette,
    updates: &crate::updates::Snapshot,
    actions: &mut Vec<UiAction>,
) {
    if !updates.can_install && !updates.can_restart {
        return;
    }
    ui.add_space(8.0);
    ui.horizontal_wrapped(|ui| {
        if updates.can_install
            && action_button(ui, palette, Icon::Download, tr("updates-install-now"), true).clicked()
        {
            actions.push(UiAction::InstallUpdate);
        }
        if updates.can_restart
            && action_button(ui, palette, Icon::Reload, tr("updates-restart-now"), true).clicked()
        {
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
    let card = builtin_card(palette).inner_margin(Margin::symmetric(18, 14));
    let mut hit = Rect::NOTHING;
    let mut focused = false;
    super::show_card(ui, palette, card, |ui| {
        // Above the card fill and below the header text.
        let highlight = ui.painter().add(Shape::Noop);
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
            release_body(ui, palette, body);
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
            let ink = palette.ink_on(fill).0;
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
                            "Privacy & Passwords",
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
            for (step, key) in [Tab, Enter, Tab, Enter, Tab, Enter].into_iter().enumerate() {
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
                    if step == 0 && pressed {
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
                if step <= 1 {
                    let preview = ctx.memory(egui::Memory::focused).unwrap();
                    let dark = ctx.data(|d| d.get_temp::<bool>(preview.with(palette.dark)));
                    assert_eq!(
                        dark,
                        Some(if step == 0 {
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
                    super::UiAction::OpenSettingsSection(crate::state::SettingsSection::NewTab),
                    super::UiAction::OpenSettingsSection(crate::state::SettingsSection::Appearance)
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
                super::whats_new(&mut pane, &palette, &mut actions);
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

    #[test]
    fn tab_and_enter_reach_the_simulation_settings_and_previous_links() {
        use crate::theme;
        use egui::Key::{Enter, Tab};

        let ctx = egui::Context::default();
        crate::redraw::install_fonts(&ctx);
        let palette = theme::resolve(
            theme::ThemeMode::Dark,
            true,
            theme::AccentColor::Sky,
            &theme::Appearance::default(),
        );
        let mut actions = Vec::new();
        ctx.global_style_mut(|style| style.animation_time = 0.0);
        // Change both values, fail the save, open privacy, expand YouTube,
        // try its icon preview and open each of the two links.
        let keys = [
            Tab, Enter, Enter, Tab, Enter, Tab, Enter, Tab, Enter, Tab, Enter, Tab, Enter,
        ];
        for (index, key) in keys.into_iter().enumerate() {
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
                    super::whats_new(ui, &palette, &mut actions);
                });
                output.textures_delta.clear();
            }
            if index < 3 {
                let id = ctx.memory(egui::Memory::focused).expect("demo focused");
                let step = ctx.data(|data| data.get_temp::<super::SampleSave>(id));
                use super::SampleSave::{Edited, Original, Restored};
                assert!(matches!(
                    (index, step),
                    (0, Some(Original)) | (1, Some(Edited)) | (2, Some(Restored))
                ));
                assert!(actions.is_empty());
            }
        }
        assert_eq!(actions.len(), super::FEATURE_LINKS.len() + 1);
        assert!(matches!(
            actions[0],
            super::UiAction::OpenSettingsSection(crate::state::SettingsSection::Privacy)
        ));
        for (action, (_, url)) in actions[1..].iter().zip(super::FEATURE_LINKS) {
            assert!(matches!(action, super::UiAction::OpenAddress(address) if address == url));
        }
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
