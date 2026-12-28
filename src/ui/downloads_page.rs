//! The Downloads page.

use super::*;
use crate::widgets::Controls as _;

/// heion://downloads — the download manager.
pub(super) fn draw_downloads_page(
    root: &mut Ui,
    chrome: &mut ChromeContext,
    content_rect: Rect,
    actions: &mut Vec<UiAction>,
) {
    let palette = chrome.palette;
    paint_builtin_page(root, content_rect, &palette);
    let page = centre_builtin_column(builtin_page_rect(
        content_rect,
        chrome.window_controls_room(content_rect),
    ));
    let mut pane = root.new_child(
        egui::UiBuilder::new()
            .max_rect(page)
            .layout(egui::Layout::top_down(egui::Align::Min)),
    );
    pane.shrink_clip_rect(page);
    let ui = &mut pane;

    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            let can_clear = chrome
                .downloads
                .items
                .iter()
                .any(|item| item.state != crate::downloads::DownloadState::Running);
            settings_page::page_heading(
                ui,
                &palette,
                tr("common-downloads"),
                Some(tr("downloads-description")),
                |ui| {
                    if can_clear
                        && icons::labelled_button(
                            ui,
                            Icon::Trash,
                            15.0,
                            &palette,
                            true,
                            tr("chrome-clear-finished"),
                        )
                        .clicked()
                    {
                        actions.push(UiAction::ClearDownloads);
                    }
                },
            );
            downloads_folder_row(ui, &palette, actions);
            ui.add_space(16.0);
            if !cfg!(feature = "engine-downloads") {
                limitation(
                    ui,
                    &palette,
                    Icon::Info,
                    tr("chrome-built-without-engine-downloads-responses-the-engine"),
                );
                ui.add_space(14.0);
            }
            downloads_overview(ui, chrome, actions);
            downloads_list(ui, chrome, actions);
        });
}

/// Where downloads go, with a way to look in the folder and to change it.
pub(super) fn downloads_folder_row(ui: &mut Ui, palette: &Palette, actions: &mut Vec<UiAction>) {
    let folder = crate::downloads::downloads_dir();
    super::show_card(ui, palette, builtin_card(palette), |ui| {
        ui.set_width(ui.available_width());
        let path = |ui: &mut Ui| {
            let (rect, _) = ui.allocate_exact_size(vec2(22.0, 22.0), Sense::hover());
            icons::draw_icon(ui.painter(), rect, Icon::Folder, palette.accent_ink());
            ui.add(
                egui::Label::new(
                    RichText::new(settings_page::home_relative(&folder))
                        .size(13.0)
                        .color(palette.text),
                )
                .truncate(),
            )
            .on_hover_text(folder.display().to_string());
        };
        let mut buttons = |ui: &mut Ui| {
            if ui.press(tr("settings-download-folder-change")).clicked() {
                actions.push(UiAction::ChooseDownloadsFolder);
            }
            if ui.press(tr("downloads-open-folder")).clicked() {
                actions.push(UiAction::OpenDownloadsFolder);
            }
        };
        if ui.available_width() < 440.0 {
            ui.horizontal(path);
            ui.add_space(6.0);
            ui.horizontal_wrapped(buttons);
        } else {
            ui.allocate_ui_with_layout(
                vec2(ui.available_width(), 30.0),
                egui::Layout::right_to_left(egui::Align::Center),
                |ui| {
                    buttons(ui);
                    ui.add_space(8.0);
                    ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), path);
                },
            );
        }
    });
}

/// Which downloads the list shows.
#[derive(Clone, Copy, Default, PartialEq)]
pub(super) enum DownloadFilter {
    #[default]
    All,
    Active,
    Finished,
    Failed,
}

impl DownloadFilter {
    const ALL: [Self; 4] = [Self::All, Self::Active, Self::Finished, Self::Failed];

    fn label(self) -> &'static str {
        tr(match self {
            Self::All => "downloads-filter-all",
            Self::Active => "downloads-filter-active",
            Self::Finished => "downloads-filter-finished",
            Self::Failed => "downloads-filter-failed",
        })
    }

    fn shows(self, state: &crate::downloads::DownloadState) -> bool {
        use crate::downloads::DownloadState;
        match self {
            Self::All => true,
            Self::Active => *state == DownloadState::Running,
            Self::Finished => *state == DownloadState::Complete,
            Self::Failed => matches!(state, DownloadState::Failed(_) | DownloadState::Cancelled),
        }
    }
}

pub(super) fn download_filter_id() -> Id {
    Id::unique("heion_download_filter")
}

/// Figures over the downloads, and the choice of which to list.
pub(crate) fn downloads_overview(
    ui: &mut Ui,
    chrome: &mut ChromeContext,
    _actions: &mut Vec<UiAction>,
) {
    use crate::downloads::DownloadState;
    let palette = chrome.palette;
    let items = &chrome.downloads.items;
    if items.is_empty() {
        return;
    }
    let running = items
        .iter()
        .filter(|item| item.state == DownloadState::Running)
        .count();
    let finished = items
        .iter()
        .filter(|item| item.state == DownloadState::Complete)
        .count();
    let bytes: u64 = items
        .iter()
        .filter(|item| item.state == DownloadState::Complete)
        .map(|item| item.received)
        .sum();
    stat_tiles(
        ui,
        &palette,
        &[
            (
                Icon::Download,
                running.to_string(),
                tr("downloads-in-progress"),
            ),
            (
                Icon::CheckCircle,
                finished.to_string(),
                tr("downloads-finished"),
            ),
            (
                Icon::FileArrowDown,
                crate::downloads::format_bytes(bytes),
                tr("downloads-total-size"),
            ),
        ],
    );
    ui.add_space(12.0);
    let mut filter = ui
        .ctx()
        .data(|data| data.get_temp::<DownloadFilter>(download_filter_id()))
        .unwrap_or_default();
    let labels: Vec<&str> = DownloadFilter::ALL
        .iter()
        .map(|filter| filter.label())
        .collect();
    let selected = DownloadFilter::ALL
        .iter()
        .position(|option| *option == filter)
        .unwrap_or(0);
    // The four segments have equal widths. In a narrow Settings column a
    // longer translation can run through the next label, so let it wrap
    // onto another row as a whole button instead.
    let slot = ui.available_width() / labels.len() as f32;
    let fits = labels.iter().all(|label| {
        ui.painter()
            .layout_no_wrap(
                (*label).to_owned(),
                FontId::proportional(12.5),
                palette.text,
            )
            .size()
            .x
            + 16.0
            <= slot
    });
    let changed = if fits {
        crate::widgets::segmented(ui, selected, &labels, &palette)
    } else {
        let mut changed = None;
        ui.horizontal_wrapped(|ui| {
            for (index, label) in labels.iter().enumerate() {
                if ui
                    .press_if(true, egui::Button::new(*label).selected(index == selected))
                    .clicked()
                {
                    changed = Some(index);
                }
            }
        });
        changed
    };
    if let Some(index) = changed {
        filter = DownloadFilter::ALL[index];
        ui.ctx()
            .data_mut(|data| data.insert_temp(download_filter_id(), filter));
    }
    ui.add_space(14.0);
}

/// Where a row's filename and the line under it go, clear of its buttons.
fn download_labels(row: Rect) -> (Rect, Rect) {
    let left = row.left() + 48.0;
    let text = row
        .with_min_x(left)
        .with_max_x((row.right() - 86.0).max(left));
    (
        text.translate(vec2(0.0, -11.0)),
        text.translate(vec2(0.0, 8.0)),
    )
}

/// How much of a transfer has arrived. Data comes in bursts, so the bar runs
/// to each new amount. A site that does not say how large the file is gets a
/// short bar going back and forth instead, standing still under Reduce Motion.
fn progress_bar(ui: &Ui, palette: &Palette, track: Rect, id: Id, fraction: Option<f32>) {
    let radius = track.height() * 0.5;
    ui.painter()
        .rect_filled(track, radius, palette.surface_hover);
    let duration = palette.material.animation;
    let (from, to) = match fraction {
        Some(fraction) => (
            0.0,
            ui.ctx()
                .animate_value_with_time(id, fraction, duration * 1.5),
        ),
        None => {
            const LENGTH: f32 = 0.3;
            let along = if duration > 0.0 {
                ui.ctx()
                    .request_repaint_after(std::time::Duration::from_millis(33));
                let turn = ui.input(|input| input.time) as f32 * 1.6;
                0.5 - 0.5 * turn.cos()
            } else {
                0.5
            };
            let from = along * (1.0 - LENGTH);
            (from, from + LENGTH)
        },
    };
    if to <= from {
        return;
    }
    // Never shorter than its own round ends.
    let left = track.left() + track.width() * from;
    let right = (track.left() + track.width() * to).max(left + track.height());
    ui.painter().rect_filled(
        track.with_min_x(left).with_max_x(right.min(track.right())),
        radius,
        palette.accent,
    );
}

/// The downloads, newest first, as chosen by the filter.
pub(crate) fn downloads_list(ui: &mut Ui, chrome: &mut ChromeContext, actions: &mut Vec<UiAction>) {
    use crate::downloads::{DownloadState, format_bytes};
    let palette = chrome.palette;
    let filter = ui
        .ctx()
        .data(|data| data.get_temp::<DownloadFilter>(download_filter_id()))
        .unwrap_or_default();
    if chrome.downloads.items.is_empty() {
        ui.add_space(40.0);
        ui.vertical_centered(|ui| {
            let (rect, _) = ui.allocate_exact_size(vec2(40.0, 40.0), Sense::hover());
            icons::draw_icon(
                ui.painter(),
                rect,
                Icon::FileArrowDown,
                palette.text_muted.gamma_multiply(0.6),
            );
            ui.label(
                RichText::new(tr("chrome-no-downloads-yet"))
                    .size(14.0)
                    .color(palette.text_muted),
            );
            ui.label(
                RichText::new(tr("chrome-files-you-download-will-appear-here"))
                    .size(11.5)
                    .color(palette.text_muted),
            );
        });
        return;
    }

    // A new download grows in at the top and pushes the others down.
    let list = Id::unique("downloads_list");
    let duration = palette.material.animation;
    let visible: std::collections::HashSet<_> = chrome
        .downloads
        .items
        .iter()
        .filter(|item| filter.shows(&item.state))
        .map(|item| item.id)
        .collect();
    if visible.is_empty() {
        ui.add_space(12.0);
        ui.vertical_centered(|ui| {
            ui.label(
                RichText::new(tr("downloads-filter-empty"))
                    .size(13.5)
                    .color(palette.text_muted),
            );
            ui.add_space(6.0);
            if ui.press(tr("menu-show-all")).clicked() {
                ui.ctx()
                    .data_mut(|data| data.remove::<DownloadFilter>(download_filter_id()));
                ui.ctx().request_repaint();
            }
        });
        return;
    }
    motion::note_items(ui.ctx(), list, visible);
    let origin = ui.max_rect().top();
    for item in chrome
        .downloads
        .items
        .iter()
        .rev()
        .filter(|item| filter.shows(&item.state))
    {
        let height = 62.0;
        let intro = motion::intro(ui.ctx(), motion::intro_id(list, item.id), duration * 1.2);
        // The gap below each card is part of what grows in.
        let (slot, _) = ui.allocate_exact_size(
            vec2(ui.available_width(), (height + 8.0) * intro),
            Sense::hover(),
        );
        let place = list.with(("place", item.id));
        let rect = Rect::from_min_size(slot.min, vec2(slot.width(), height)).translate(vec2(
            0.0,
            motion::slide(ui.ctx(), place, slot.min.y - origin, duration),
        ));
        // Its place above is kept up to date, so it does not slide in when it
        // comes into sight.
        if !ui.is_rect_visible(slot.union(rect)) {
            continue;
        }
        // Keep focus on the same file when rows above it scroll out of view.
        let mut row_ui = ui.new_child(
            egui::UiBuilder::new()
                .scope_id(list.with(("row", item.id)))
                .max_rect(rect),
        );
        if intro < 1.0 {
            row_ui.set_clip_rect(ui.clip_rect().intersect(slot.expand2(vec2(0.0, 1.0))));
            row_ui.multiply_opacity(intro);
        }
        let ui = &mut row_ui;
        // A finished file can be dragged out of the card to Finder or Mail.
        // Sensed before the card's buttons, which sit over it and win.
        if item.state == DownloadState::Complete
            && ui
                .interact(rect, list.with(("drag", item.id)), Sense::drag())
                .drag_started()
        {
            actions.push(UiAction::DragDownloadOut(item.id));
        }
        super::paint_card(ui, rect, palette.corner(Tier::Panel), &palette);
        let hover = crate::glass::ease_out(ui.ctx().animate_bool_with_time(
            list.with(("hover", item.id)),
            ui.rect_contains_pointer(rect),
            duration.min(0.12),
        ));
        if hover > 0.0 {
            ui.painter().rect_filled(
                rect,
                palette.corner(Tier::Panel),
                palette.text.gamma_multiply(0.04 * hover),
            );
        }

        let icon_rect =
            Rect::from_center_size(pos2(rect.min.x + 26.0, rect.center().y), vec2(20.0, 20.0));
        let (icon, tint) = match &item.state {
            DownloadState::Running => (Icon::Download, palette.accent_ink()),
            DownloadState::Complete => (Icon::CheckCircle, palette.success),
            DownloadState::Cancelled => (Icon::XCircle, palette.text_muted),
            DownloadState::Failed(_) => (Icon::Warning, palette.warning),
        };
        icons::draw_icon(ui.painter(), icon_rect, icon, tint);

        let status = match &item.state {
            DownloadState::Running => match item.total {
                Some(total) => crate::downloads::format_progress(item.received, total),
                None => format_bytes(item.received),
            },
            DownloadState::Complete => format_bytes(item.received),
            DownloadState::Cancelled => tr("chrome-cancelled").to_owned(),
            DownloadState::Failed(error) => {
                crate::l10n::message("chrome-download-failed", [("error", error.as_str().into())])
            },
        };
        let source = url::Url::parse(&item.url)
            .ok()
            .and_then(|url| url.host_str().map(str::to_owned))
            .unwrap_or_default();
        let (title, detail) = download_labels(rect);
        let about = if source.is_empty() {
            status
        } else {
            format!("{status} · {source}")
        };
        let label = ui.interact(
            rect.with_max_x(title.right()),
            list.with(("label", item.id)),
            Sense::hover(),
        );
        label.widget_info(|| {
            egui::WidgetInfo::labeled(
                egui::Role::Label,
                true,
                format!("{} · {about}", item.filename),
            )
        });
        label.on_hover_ui(|ui| {
            ui.label(&item.filename);
            ui.label(&about);
        });
        crate::overlay_glass::row_label(
            ui,
            title,
            &item.filename,
            FontId::proportional(13.5),
            palette.text,
        );
        crate::overlay_glass::row_label(
            ui,
            detail,
            &about,
            FontId::proportional(11.5),
            palette.text_muted,
        );

        // Progress bar for running transfers.
        if item.state == DownloadState::Running {
            let track = Rect::from_min_size(
                pos2(rect.min.x + 48.0, rect.max.y - 12.0),
                vec2(title.width(), 4.0),
            );
            progress_bar(
                ui,
                &palette,
                track,
                list.with(("progress", item.id)),
                item.fraction(),
            );
        }

        // Row actions.
        let mut controls = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(Rect::from_min_size(
                    pos2(rect.max.x - 78.0, rect.center().y - 14.0),
                    vec2(70.0, 28.0),
                ))
                .layout(egui::Layout::left_to_right(egui::Align::Center)),
        );
        match item.state {
            DownloadState::Running => {
                if icons::labelled_button(
                    &mut controls,
                    Icon::XCircle,
                    15.0,
                    &palette,
                    true,
                    tr("common-cancel"),
                )
                .clicked()
                {
                    actions.push(UiAction::CancelDownload(item.id));
                }
            },
            DownloadState::Complete => {
                if icons::labelled_button(
                    &mut controls,
                    Icon::FolderOpen,
                    15.0,
                    &palette,
                    true,
                    if cfg!(target_os = "macos") {
                        tr("chrome-reveal-in-finder")
                    } else {
                        tr("chrome-show-in-folder")
                    },
                )
                .clicked()
                {
                    actions.push(UiAction::RevealDownload(item.id));
                }
                if icons::labelled_button(
                    &mut controls,
                    Icon::ExternalLink,
                    15.0,
                    &palette,
                    true,
                    tr("common-open"),
                )
                .clicked()
                {
                    actions.push(UiAction::OpenDownload(item.id));
                }
            },
            _ => {
                if cfg!(feature = "engine-downloads")
                    && item.can_retry
                    && icons::labelled_button(
                        &mut controls,
                        Icon::Reload,
                        15.0,
                        &palette,
                        true,
                        tr("chrome-start-again"),
                    )
                    .clicked()
                {
                    actions.push(UiAction::RestartDownload(item.id));
                }
                if icons::labelled_button(
                    &mut controls,
                    Icon::Trash,
                    15.0,
                    &palette,
                    true,
                    tr("common-remove"),
                )
                .clicked()
                {
                    actions.push(UiAction::RemoveDownload(item.id));
                }
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn download_labels_leave_the_actions_clear() {
        for width in [60.0, 220.0, 400.0, 860.0] {
            let row = Rect::from_min_size(pos2(40.0, 80.0), vec2(width, 62.0));
            let (title, detail) = download_labels(row);
            assert!(title.width() >= 0.0);
            assert!(title.right() < row.right() - 78.0 || title.width() == 0.0);
            assert_eq!(title.x_range(), detail.x_range());
            assert!(row.contains_rect(title.shrink2(vec2(0.0, 11.0))));
        }
    }
}
