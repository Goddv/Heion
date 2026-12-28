//! The Downloads page.

use super::*;
use crate::downloads::{Download, DownloadState, format_bytes};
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
                .any(|item| item.state != DownloadState::Running);
            settings_page::page_heading_icon(
                ui,
                &palette,
                Icon::Download,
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
            ui.add_space(12.0);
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
    let card = builtin_card(palette).inner_margin(Margin::symmetric(12, 9));
    super::show_card(ui, palette, card, |ui| {
        ui.set_width(ui.available_width());
        let path = |ui: &mut Ui| {
            let (rect, _) = ui.allocate_exact_size(vec2(30.0, 30.0), Sense::hover());
            ui.painter().rect_filled(
                rect,
                palette.corner(Tier::Row),
                palette.accent.gamma_multiply(0.13),
            );
            icons::draw_icon(
                ui.painter(),
                rect.shrink(6.0),
                Icon::FolderOpen,
                palette.accent_ink(),
            );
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
        if ui.available_width() < 540.0 {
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

#[derive(Clone, Copy, PartialEq, Default)]
enum DownloadFilter {
    #[default]
    All,
    Active,
    Finished,
    Stopped,
}

impl DownloadFilter {
    fn label(self) -> &'static str {
        tr(match self {
            Self::All => "downloads-filter-all",
            Self::Active => "downloads-filter-active",
            Self::Finished => "downloads-filter-finished",
            Self::Stopped => "downloads-filter-failed",
        })
    }
}

/// Keep the text out of the profile and local to this tab, including when
/// switching between the regular and private download lists.
fn download_view_id(chrome: &ChromeContext) -> Id {
    Id::unique(("download_view", chrome.browser.active_tab))
}

fn matches_download(filename: &str, url: &str, needle: &str) -> bool {
    use crate::library::contains_folded;
    contains_folded(filename, needle)
        || url::Url::parse(url).is_ok_and(|url| {
            url.host_str()
                .is_some_and(|host| contains_folded(host, needle))
        })
}

/// The same search field is available in the Downloads section of Settings.
pub(crate) fn downloads_overview(
    ui: &mut Ui,
    chrome: &mut ChromeContext,
    _actions: &mut Vec<UiAction>,
) {
    let id = download_view_id(chrome);
    if chrome.downloads.items.is_empty() {
        ui.ctx().data_mut(|data| {
            data.remove::<String>(id);
            data.remove::<DownloadFilter>(id);
        });
        return;
    }
    let mut query = ui
        .ctx()
        .data(|data| data.get_temp::<String>(id))
        .unwrap_or_default();
    ui.push_id(id, |ui| {
        builtin_search(
            ui,
            &chrome.palette,
            "downloads_search",
            &mut query,
            tr("common-search-hint"),
        );
    });
    ui.ctx().data_mut(|data| data.insert_temp(id, query));
    ui.add_space(10.0);
}

/// Where a row's filename and the line under it go, clear of its buttons.
fn download_labels(row: Rect) -> (Rect, Rect) {
    let left = row.left() + 52.0;
    let text = row
        .with_min_x(left)
        .with_max_x((row.right() - 86.0).max(left));
    (
        text.translate(vec2(0.0, -9.0)),
        text.translate(vec2(0.0, 9.0)),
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

/// Keep active transfers in sight. Within each group the newest comes first.
/// Counts describe the search before applying the selected state.
pub(crate) fn downloads_list(ui: &mut Ui, chrome: &mut ChromeContext, actions: &mut Vec<UiAction>) {
    let palette = &chrome.palette;
    if chrome.downloads.items.is_empty() {
        ui.vertical_centered(|ui| {
            activity_empty(
                ui,
                palette,
                Icon::FileArrowDown,
                tr("chrome-no-downloads-yet"),
            );
            ui.label(
                RichText::new(tr("chrome-files-you-download-will-appear-here"))
                    .size(12.5)
                    .color(palette.text_muted),
            );
        });
        return;
    }

    let id = download_view_id(chrome);
    let (query, mut selected) = ui.ctx().data(|data| {
        (
            data.get_temp::<String>(id).unwrap_or_default(),
            data.get_temp::<DownloadFilter>(id).unwrap_or_default(),
        )
    });
    let needle = query.trim().to_lowercase();
    let mut active = Vec::new();
    let mut stopped = Vec::new();
    let mut finished = Vec::new();
    let mut bytes = 0u64;
    for item in chrome.downloads.items.iter().rev() {
        if !matches_download(&item.filename, &item.url, &needle) {
            continue;
        }
        match item.state {
            DownloadState::Running => active.push(item),
            DownloadState::Failed(_) | DownloadState::Cancelled => stopped.push(item),
            DownloadState::Complete => {
                bytes = bytes.saturating_add(item.received);
                finished.push(item);
            },
        }
    }
    let count = active.len() + stopped.len() + finished.len();
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
        for (filter, count) in [
            (DownloadFilter::All, count),
            (DownloadFilter::Active, active.len()),
            (DownloadFilter::Finished, finished.len()),
            (DownloadFilter::Stopped, stopped.len()),
        ] {
            if activity_filter(ui, palette, filter.label(), count, selected == filter).clicked() {
                selected = filter;
                ui.ctx().data_mut(|data| data.insert_temp(id, selected));
                ui.ctx().request_repaint();
            }
        }
        if !finished.is_empty() {
            let total = format!("{} · {}", tr("downloads-total-size"), format_bytes(bytes));
            ui.label(RichText::new(total).size(12.0).color(palette.text_muted));
        }
    });
    ui.add_space(14.0);
    let groups = [
        (DownloadFilter::Active, active),
        (DownloadFilter::Stopped, stopped),
        (DownloadFilter::Finished, finished),
    ];
    let groups = groups.iter().filter(|(filter, items)| {
        !items.is_empty() && (selected == DownloadFilter::All || selected == *filter)
    });
    let list = id.with("rows");
    let visible: std::collections::HashSet<_> = groups
        .clone()
        .flat_map(|(_, items)| items.iter().map(|item| item.id))
        .collect();
    if visible.is_empty() {
        ui.vertical_centered(|ui| {
            activity_empty(ui, palette, Icon::Search, tr("downloads-filter-empty"));
            ui.add_space(6.0);
            if ui.press(tr("menu-show-all")).clicked() {
                ui.ctx().data_mut(|data| {
                    data.remove::<String>(id);
                    data.remove::<DownloadFilter>(id);
                });
                ui.ctx().request_repaint();
            }
        });
        return;
    }

    motion::note_items(ui.ctx(), list, visible);
    let origin = ui.max_rect().top();
    for (filter, items) in groups {
        activity_heading(ui, palette, filter.label(), items.len());
        for item in items {
            download_row(ui, palette, item, list, origin, actions);
        }
        ui.add_space(12.0);
    }
}

fn download_row(
    ui: &mut Ui,
    palette: &Palette,
    item: &Download,
    list: Id,
    origin: f32,
    actions: &mut Vec<UiAction>,
) {
    let duration = palette.material.animation;
    let running = item.state == DownloadState::Running;
    let height = if running { 70.0 } else { 54.0 };
    let intro = motion::intro(ui.ctx(), motion::intro_id(list, item.id), duration * 1.2);
    let (slot, _) =
        ui.allocate_exact_size(vec2(ui.available_width(), height * intro), Sense::hover());
    let place = list.with(("place", item.id));
    let rect = Rect::from_min_size(slot.min, vec2(slot.width(), height)).translate(vec2(
        0.0,
        motion::slide(ui.ctx(), place, slot.min.y - origin, duration).clamp(-12.0, 12.0),
    ));
    // Its place above is kept up to date, so it does not slide in when it
    // comes into sight.
    if !ui.is_rect_visible(slot.union(rect).expand2(vec2(0.0, height + 12.0))) {
        return;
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
    // Drag a finished file to Finder or Mail. Its buttons take precedence.
    if item.state == DownloadState::Complete
        && ui
            .interact(rect, list.with(("drag", item.id)), Sense::drag())
            .drag_started()
    {
        actions.push(UiAction::DragDownloadOut(item.id));
    }
    let hover = crate::glass::ease_out(ui.ctx().animate_bool_with_time(
        list.with(("hover", item.id)),
        ui.rect_contains_pointer(rect),
        duration.min(0.12),
    ));
    if hover > 0.0 {
        ui.painter().rect_filled(
            rect,
            palette.corner(Tier::Row),
            palette.surface_hover.gamma_multiply(hover),
        );
    }

    let icon_rect =
        Rect::from_center_size(pos2(rect.min.x + 24.0, rect.center().y), vec2(32.0, 32.0));
    let (icon, tint) = match &item.state {
        DownloadState::Running => (Icon::Download, palette.accent_ink()),
        DownloadState::Complete => (Icon::CheckCircle, palette.success),
        DownloadState::Cancelled => (Icon::XCircle, palette.text_muted),
        DownloadState::Failed(_) => (Icon::Warning, palette.warning),
    };
    ui.painter().rect_filled(
        icon_rect,
        palette.corner(Tier::Row),
        tint.gamma_multiply(0.11),
    );
    icons::draw_icon(ui.painter(), icon_rect.shrink(7.0), icon, tint);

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
    let text_area = if running {
        rect.with_max_y(rect.bottom() - 12.0)
    } else {
        rect
    };
    let (title, detail) = download_labels(text_area);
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
        FontId::proportional(14.0),
        palette.text,
    );
    crate::overlay_glass::row_label(
        ui,
        detail,
        &about,
        FontId::proportional(12.0),
        palette.text_muted,
    );

    // Progress bar for running transfers.
    if running && title.width() > 0.0 {
        let track = Rect::from_min_size(
            pos2(title.left(), rect.max.y - 12.0),
            vec2(title.width(), 4.0),
        );
        progress_bar(
            ui,
            palette,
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
                palette,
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
                palette,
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
                palette,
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
                    palette,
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
                palette,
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn search_matches_the_filename_or_site_but_not_private_url_fields() {
        let url = "https://user:pass@files.example/path?id=secret";
        let matches = |needle| matches_download("Été.pdf", url, needle);
        assert!(matches(""));
        assert!(matches("été"));
        assert!(matches("files.example"));
        assert!(!matches("pass"));
        assert!(!matches("secret"));
        assert!(matches_download("report.txt", "invalid URL", "report"));
    }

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
