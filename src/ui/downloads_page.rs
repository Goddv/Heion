//! The Downloads page.

use super::*;

/// A soft radial light blob: a triangle-fan mesh fading from `color` at the
/// center to transparent at the edge — the ambient light of the aurora page.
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
        chrome.window_controls_room(),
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
            let has_items = !chrome.downloads.items.is_empty();
            settings_page::page_heading(
                ui,
                &palette,
                tr("common-downloads"),
                Some(tr("downloads-description")),
                |ui| {
                    if has_items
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
    builtin_card(palette).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.allocate_ui_with_layout(
            vec2(ui.available_width(), 30.0),
            egui::Layout::right_to_left(egui::Align::Center),
            |ui| {
                if ui.button(tr("settings-download-folder-change")).clicked() {
                    actions.push(UiAction::ChooseDownloadsFolder);
                }
                if ui.button(tr("downloads-open-folder")).clicked() {
                    actions.push(UiAction::OpenDownloadsFolder);
                }
                ui.add_space(8.0);
                ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    let (rect, _) = ui.allocate_exact_size(vec2(22.0, 22.0), Sense::hover());
                    icons::draw_icon(ui.painter(), rect, Icon::Folder, palette.accent);
                    ui.add(
                        egui::Label::new(
                            RichText::new(settings_page::home_relative(&folder))
                                .size(13.0)
                                .color(palette.text),
                        )
                        .truncate(),
                    )
                    .on_hover_text(folder.display().to_string());
                });
            },
        );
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
    if let Some(index) = crate::widgets::segmented(ui, selected, &labels, &palette) {
        filter = DownloadFilter::ALL[index];
        ui.ctx()
            .data_mut(|data| data.insert_temp(download_filter_id(), filter));
    }
    ui.add_space(14.0);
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
    motion::note_items(
        ui.ctx(),
        list,
        chrome
            .downloads
            .items
            .iter()
            .filter(|item| filter.shows(&item.state))
            .map(|item| item.id)
            .collect(),
    );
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
        let mut row_ui = ui.new_child(egui::UiBuilder::new().max_rect(rect));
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
        let card = builtin_card(&palette);
        ui.painter().rect(
            rect,
            card.corner_radius,
            card.fill,
            card.stroke,
            StrokeKind::Inside,
        );

        let icon_rect =
            Rect::from_center_size(pos2(rect.min.x + 26.0, rect.center().y), vec2(20.0, 20.0));
        let (icon, tint) = match &item.state {
            DownloadState::Running => (Icon::Download, palette.accent),
            DownloadState::Complete => (Icon::CheckCircle, palette.success),
            DownloadState::Cancelled => (Icon::XCircle, palette.text_muted),
            DownloadState::Failed(_) => (Icon::Warning, palette.warning),
        };
        icons::draw_icon(ui.painter(), icon_rect, icon, tint);

        ui.painter().text(
            pos2(rect.min.x + 48.0, rect.min.y + 20.0),
            Align2::LEFT_CENTER,
            truncate(&item.filename, 42),
            FontId::proportional(13.5),
            palette.text,
        );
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
        ui.painter().text(
            pos2(rect.min.x + 48.0, rect.min.y + 40.0),
            Align2::LEFT_CENTER,
            truncate(&status, 52),
            FontId::proportional(11.5),
            palette.text_muted,
        );
        ui.painter().text(
            pos2(rect.max.x - 86.0, rect.min.y + 20.0),
            Align2::RIGHT_CENTER,
            truncate(
                url::Url::parse(&item.url)
                    .ok()
                    .and_then(|parsed| parsed.host_str().map(str::to_owned))
                    .unwrap_or_default()
                    .as_str(),
                24,
            ),
            FontId::proportional(11.0),
            palette.text_muted,
        );

        // Progress bar for running transfers.
        if item.state == DownloadState::Running {
            let track = Rect::from_min_size(
                pos2(rect.min.x + 48.0, rect.max.y - 12.0),
                vec2(rect.width() - 110.0, 4.0),
            );
            ui.painter()
                .rect_filled(track, palette.corner(Tier::Hairline), palette.surface_hover);
            if let Some(fraction) = item.fraction() {
                let filled =
                    Rect::from_min_size(track.min, vec2(track.width() * fraction, track.height()));
                ui.painter()
                    .rect_filled(filled, palette.corner(Tier::Hairline), palette.accent);
            }
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(33));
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
                    tr("chrome-reveal-in-finder"),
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
