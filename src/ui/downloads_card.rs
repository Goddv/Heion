//! The downloads card in the sidebar.

use super::*;
use crate::downloads::DownloadId;

/// Hovering the downloads button opens the list, with the controls that
/// actually do something on each row.
///
/// Pause is shown but disabled. Servo streams a download's bytes
/// to the embedder as they arrive and offers no way to ask it to stop and pick
/// up again, so there is nothing to hang them on — a button that quietly did
/// nothing would be worse than one that says why.
pub(super) fn draw_downloads_card(
    root: &mut Ui,
    chrome: &mut ChromeContext,
    actions: &mut Vec<UiAction>,
    anchor: Rect,
) {
    use crate::downloads::{DownloadState, format_bytes};
    const ROW: f32 = 46.0;

    let palette = chrome.palette;
    let rows = chrome.downloads.items.len().clamp(1, 8) as f32;
    let size = vec2(360.0, rows * ROW + 52.0);
    let id = Id::unique("heion_downloads_card");
    let menu_id = Id::unique("heion_download_menu");

    hover_card(
        root,
        &palette,
        "heion_downloads_card",
        anchor,
        size,
        |ui, card, palette| {
            let ctx = ui.ctx().clone();
            let items: Vec<_> = chrome
                .downloads
                .items
                .iter()
                .rev()
                .take(8)
                .map(crate::downloads::Download::row_view)
                .collect();
            let pointer = ctx.input(|input| input.pointer.latest_pos());

            let header =
                Rect::from_min_size(card.min + vec2(12.0, 8.0), vec2(card.width() - 24.0, 20.0));
            ui.painter().text(
                header.left_center(),
                Align2::LEFT_CENTER,
                tr("common-downloads"),
                FontId::proportional(11.5),
                palette.text_muted,
            );
            if chrome
                .downloads
                .items
                .iter()
                .any(|entry| entry.state != DownloadState::Running)
            {
                let clear = Rect::from_center_size(
                    pos2(header.max.x - 9.0, header.center().y),
                    vec2(18.0, 18.0),
                );
                let clear = ui.interact(clear, id.with("clear"), Sense::click());
                let tip = tr("chrome-clear-finished");
                clear.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, tip));
                icons::paint_icon_button(ui, &clear, Icon::Trash, 12.0, &palette);
                if crate::overlay_glass::tooltip(clear, &palette, tip).clicked() {
                    actions.push(UiAction::ClearDownloads);
                }
            }

            let body = Rect::from_min_max(
                pos2(card.min.x + 10.0, card.min.y + 34.0),
                card.max - vec2(10.0, 8.0),
            );
            if items.is_empty() {
                ui.painter().text(
                    body.left_top() + vec2(4.0, 12.0),
                    Align2::LEFT_TOP,
                    tr("common-no-downloads"),
                    FontId::proportional(12.0),
                    palette.text_muted,
                );
                return;
            }

            crate::overlay_glass::scroll_body(ui, body, |ui| {
                let body = ui.max_rect();
                for (index, entry) in items.iter().enumerate() {
                    let crate::downloads::RowView {
                        id: download,
                        filename,
                        url: _,
                        fraction,
                        received,
                        total,
                        state,
                        can_retry,
                    } = entry;
                    let row = Rect::from_min_size(
                        pos2(body.min.x, body.min.y + index as f32 * ROW),
                        vec2(body.width(), ROW - 4.0),
                    );
                    ui.advance_cursor_after_rect(row);
                    if !ui.is_rect_visible(row) {
                        continue;
                    }
                    let over = pointer.is_some_and(|pos| row.contains(pos));
                    let response =
                        ui.interact(row, id.with(("row", download)), Sense::click_and_drag());
                    if over {
                        ui.painter().rect_filled(
                            row,
                            palette.corner(Tier::Row),
                            palette.surface_hover,
                        );
                    }

                    let running = *state == DownloadState::Running;
                    let glyph = Rect::from_center_size(
                        pos2(row.min.x + 16.0, row.center().y),
                        vec2(15.0, 15.0),
                    );
                    match state {
                        // The one state change in this row somebody is waiting
                        // for, so it is drawn rather than lettered: the shaft
                        // retracts into its own base while the chevron
                        // straightens into a tick, and the colour crosses with
                        // it. A glyph swap here happens at the exact moment
                        // nobody is looking at the row any more.
                        DownloadState::Running | DownloadState::Complete => {
                            let done = *state == DownloadState::Complete;
                            let cross = glass::ease_out(ui.ctx().animate_bool_with_time(
                                ui.scope_id().with(("download_done", download)),
                                done,
                                palette.material.animation,
                            ));
                            crate::morphicons::draw(
                                ui.painter(),
                                glyph,
                                &crate::morphicons::DOWNLOADING,
                                &crate::morphicons::DONE,
                                cross,
                                theme::mix(palette.text_muted, palette.accent_ink(), cross),
                            );
                        },
                        _ => icons::draw_icon(
                            ui.painter(),
                            glyph,
                            Icon::XCircle,
                            palette.text_muted.gamma_multiply(0.8),
                        ),
                    }
                    // Reserve the action buttons' actual width before painting
                    // either label. A character count cannot predict it.
                    let retry = cfg!(feature = "engine-downloads") && *can_retry;
                    let buttons = if running || *state == DownloadState::Complete {
                        2
                    } else {
                        0
                    } + usize::from(retry);
                    let labels = row
                        .with_min_x(row.left() + 34.0)
                        .with_max_x(row.right() - 10.0 - 26.0 * buttons as f32);
                    crate::overlay_glass::row_label(
                        ui,
                        labels.translate(vec2(0.0, -8.0)),
                        filename,
                        FontId::proportional(13.0),
                        palette.text,
                    );
                    let detail = match state {
                        DownloadState::Running => match total {
                            Some(total) => crate::downloads::format_progress(*received, *total),
                            None => format_bytes(*received),
                        },
                        DownloadState::Complete => format_bytes(*received),
                        DownloadState::Cancelled => tr("chrome-stopped").to_owned(),
                        DownloadState::Failed(why) => why.clone(),
                    };
                    response.widget_info(|| {
                        egui::WidgetInfo::labeled(
                            if *state == DownloadState::Complete {
                                egui::Role::Button
                            } else {
                                egui::Role::Label
                            },
                            true,
                            format!("{filename} · {detail}"),
                        )
                    });
                    if response.has_focus() {
                        icons::paint_focus(ui, &palette, row, Tier::Row);
                    }
                    crate::overlay_glass::row_label(
                        ui,
                        labels.translate(vec2(0.0, if running { 6.0 } else { 8.0 })),
                        &detail,
                        FontId::proportional(11.0),
                        palette.text_muted,
                    );
                    if let Some(fraction) = fraction
                        && running
                    {
                        let track = Rect::from_min_size(
                            pos2(labels.left(), row.max.y - 5.0),
                            vec2(labels.width().max(0.0), 3.0),
                        );
                        ui.painter().rect_filled(
                            track,
                            palette.corner(Tier::Hairline),
                            palette.border,
                        );
                        ui.painter().rect_filled(
                            Rect::from_min_size(
                                track.min,
                                vec2(track.width() * fraction, track.height()),
                            ),
                            palette.corner(Tier::Hairline),
                            palette.accent,
                        );
                    }

                    // ── Controls, on hover so a quiet list stays quiet.
                    if over {
                        let mut x = row.max.x - 16.0;
                        let mut control = |ui: &mut Ui,
                                           icon: Icon,
                                           tip: &str,
                                           enabled: bool,
                                           key: &str| {
                            let hit =
                                Rect::from_center_size(pos2(x, row.center().y), vec2(24.0, 24.0));
                            x -= 26.0;
                            let response = ui.interact(
                                hit,
                                id.with((key, download)),
                                if enabled {
                                    Sense::click()
                                } else {
                                    Sense::hover()
                                },
                            );
                            response.widget_info(|| {
                                egui::WidgetInfo::labeled(egui::Role::Button, enabled, tip)
                            });
                            icons::paint_icon_button(ui, &response, icon, 12.0, &palette);
                            let response = crate::overlay_glass::tooltip(response, &palette, tip);
                            enabled && response.clicked()
                        };

                        if running {
                            if control(ui, Icon::Close, tr("chrome-stop"), true, "stop") {
                                actions.push(UiAction::CancelDownload(*download));
                            }
                            control(
                                ui,
                                Icon::Pause,
                                tr("chrome-pause-the-engine-cannot-suspend-a-transfer"),
                                false,
                                "pause",
                            );
                        } else {
                            if retry
                                && control(
                                    ui,
                                    Icon::Reload,
                                    tr("chrome-start-again"),
                                    true,
                                    "restart",
                                )
                            {
                                actions.push(UiAction::RestartDownload(*download));
                            }
                            if *state == DownloadState::Complete {
                                if control(
                                    ui,
                                    Icon::Folder,
                                    tr("chrome-show-in-folder"),
                                    true,
                                    "reveal",
                                ) {
                                    actions.push(UiAction::RevealDownload(*download));
                                }
                                if control(ui, Icon::ExternalLink, tr("common-open"), true, "open")
                                {
                                    actions.push(UiAction::OpenDownload(*download));
                                }
                            }
                        }
                    }

                    if response.secondary_clicked()
                        && let Some(pos) = pointer
                    {
                        ctx.data_mut(|data| data.insert_temp(menu_id, (*download, pos)));
                    }
                    if *state == DownloadState::Complete && response.drag_started() {
                        actions.push(UiAction::DragDownloadOut(*download));
                    }
                    if *state == DownloadState::Complete
                        && response.on_hover_cursor(CursorIcon::PointingHand).clicked()
                    {
                        actions.push(UiAction::OpenDownload(*download));
                    }
                }
            });

            // ── Right-click menu.
            if let Some((download, at)) =
                ctx.data(|data| data.get_temp::<(DownloadId, egui::Pos2)>(menu_id))
            {
                let Some(chosen) = items.iter().find(|entry| entry.id == download) else {
                    ctx.data_mut(|data| data.remove::<(DownloadId, egui::Pos2)>(menu_id));
                    return;
                };
                let mut rows = vec![
                    (tr("chrome-copy-download-link").to_owned(), 0u8),
                    (tr("chrome-copy-file-name").to_owned(), 1),
                    (tr("chrome-show-in-folder").to_owned(), 2),
                    (tr("common-open").to_owned(), 3),
                    (tr("chrome-start-again").to_owned(), 4),
                    (tr("chrome-remove-from-list").to_owned(), 5),
                ];
                if chosen.state != DownloadState::Complete {
                    rows.retain(|(_, action)| !matches!(*action, 2 | 3));
                }
                if !cfg!(feature = "engine-downloads") || !chosen.can_retry {
                    rows.retain(|(_, action)| *action != 4);
                }
                if chosen.state == DownloadState::Running {
                    rows.retain(|(_, action)| *action != 5);
                    rows.push((tr("chrome-stop").to_owned(), 6));
                }
                match popup_menu(&ctx, &palette, menu_id.with("area"), at, &rows) {
                    Some(choice) => {
                        ctx.data_mut(|data| data.remove::<(DownloadId, egui::Pos2)>(menu_id));
                        match choice {
                            0 => ctx.copy_text(chosen.url.clone()),
                            1 => ctx.copy_text(chosen.filename.clone()),
                            2 => actions.push(UiAction::RevealDownload(download)),
                            3 => actions.push(UiAction::OpenDownload(download)),
                            4 => actions.push(UiAction::RestartDownload(download)),
                            6 => actions.push(UiAction::CancelDownload(download)),
                            _ => actions.push(UiAction::RemoveDownload(download)),
                        }
                    },
                    // A press anywhere else puts it away.
                    None if ctx.input(|input| input.pointer.any_pressed()) => {
                        ctx.data_mut(|data| data.remove::<(DownloadId, egui::Pos2)>(menu_id));
                    },
                    None => {},
                }
            }
        },
    );
}
