//! The downloads card in the sidebar.

use super::*;
use crate::downloads::{DownloadState, RowView, format_bytes};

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
    const ROW: f32 = 46.0;

    let palette = chrome.palette;
    let rows = chrome.downloads.items.len().clamp(1, 8) as f32;
    let size = vec2(360.0, rows * ROW + 52.0);
    let id = Id::unique("heion_downloads_card");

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

                    card_context_menu(id, &response, |ui| download_menu(ui, entry, actions));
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
        },
    );
}

fn download_menu(ui: &mut Ui, item: &RowView, actions: &mut Vec<UiAction>) {
    ui.set_min_width(184.0);
    ui.spacing_mut().interact_size.y = 28.0;
    let mut clicked = |key| {
        let clicked = ui.button(tr(key)).clicked();
        if clicked {
            ui.close();
        }
        clicked
    };
    let complete = item.state == DownloadState::Complete;
    let running = item.state == DownloadState::Running;
    if clicked("chrome-copy-download-link") {
        ui.ctx().copy_text(item.url.clone());
    } else if clicked("chrome-copy-file-name") {
        ui.ctx().copy_text(item.filename.clone());
    } else if complete && clicked("chrome-show-in-folder") {
        actions.push(UiAction::RevealDownload(item.id));
    } else if complete && clicked("common-open") {
        actions.push(UiAction::OpenDownload(item.id));
    } else if cfg!(feature = "engine-downloads") && item.can_retry && clicked("chrome-start-again")
    {
        actions.push(UiAction::RestartDownload(item.id));
    } else if running && clicked("chrome-stop") {
        actions.push(UiAction::CancelDownload(item.id));
    } else if !running && clicked("chrome-remove-from-list") {
        actions.push(UiAction::RemoveDownload(item.id));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Event, PointerButton};

    #[test]
    fn download_menu_accepts_a_press_and_release_beyond_the_card() {
        let ctx = egui::Context::default();
        let mut palette = theme::resolve(
            theme::ThemeMode::Dark,
            true,
            theme::AccentColor::Blue,
            &theme::Appearance::default(),
        );
        palette.material.animation = 0.0;
        let item = RowView {
            id: Default::default(),
            filename: "file".into(),
            url: "https://example.org/file".into(),
            state: DownloadState::Cancelled,
            fraction: None,
            received: 0,
            total: None,
            can_retry: false,
        };
        let anchor = Rect::from_center_size(pos2(110.0, 40.0), vec2(22.0, 22.0));
        let size = vec2(160.0, 54.0);
        let screen = Rect::from_min_size(egui::Pos2::ZERO, vec2(900.0, 500.0));
        let row = anchored_popup(anchor, size, screen, true).shrink(4.0);
        let at = row.right_bottom() - vec2(8.0, 8.0);
        let pass = |pos, button: Option<(PointerButton, bool)>| {
            let mut events = vec![Event::PointerMoved(pos)];
            if let Some((button, pressed)) = button {
                events.push(Event::PointerButton {
                    pos,
                    button,
                    pressed,
                    modifiers: egui::Modifiers::NONE,
                });
            }
            let input = egui::RawInput {
                screen_rect: Some(screen),
                events,
                ..Default::default()
            };
            let mut target = None;
            let mut actions = Vec::new();
            let mut output = ctx.run_ui(input, |ui| {
                hover_card(ui, &palette, "downloads", anchor, size, |ui, _, _| {
                    let response = ui.interact(row, Id::unique("row"), Sense::click_and_drag());
                    card_context_menu(Id::unique("downloads"), &response, |ui| {
                        download_menu(ui, &item, &mut actions);
                        target = Some(ui.min_rect().center_bottom() - vec2(0.0, 12.0));
                    });
                });
            });
            output.textures_delta.clear();
            (target, actions)
        };
        pass(anchor.center(), None);
        pass(at, None);
        pass(at, Some((PointerButton::Secondary, true)));
        pass(at, Some((PointerButton::Secondary, false)));
        let target = pass(at, None).0.expect("menu opened");
        assert!(!row.expand(12.0).contains(target));
        pass(target, None);
        assert!(
            pass(target, Some((PointerButton::Primary, true)))
                .0
                .is_some()
        );
        let (_, actions) = pass(target, Some((PointerButton::Primary, false)));
        assert!(matches!(actions[..], [UiAction::RemoveDownload(id)] if id == item.id));
        assert!(!egui::Popup::is_any_open(&ctx));
    }
}
