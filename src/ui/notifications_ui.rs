//! Toasts and the status text at the foot of the page.

use super::*;

/// The link target, in the corner of the page.
///
/// Every browser has this and it is not decoration: it is how somebody checks
/// where a link actually goes before clicking it, which is the whole defence
/// against a link that says one thing and points at another.
///
/// Bottom-left, hugging the content card's corner, and clipped to the card so
/// it cannot spill into the chrome. It is drawn over the page rather than
/// reserving space, so nothing reflows when it appears.
/// Interpolate a rectangle, corner for corner.
pub(super) fn lerp_rect(from: Rect, to: Rect, t: f32) -> Rect {
    Rect::from_min_max(
        pos2(
            from.min.x + (to.min.x - from.min.x) * t,
            from.min.y + (to.min.y - from.min.y) * t,
        ),
        pos2(
            from.max.x + (to.max.x - from.max.x) * t,
            from.max.y + (to.max.y - from.max.y) * t,
        ),
    )
}

/// Notifications raised by pages, stacked down the top-right of the content.
///
/// Clicking anywhere on a toast dismisses it and shows the tab it came from,
/// so a separate close target would be a smaller version of the same thing.
pub(super) fn draw_toasts(
    root: &Ui,
    palette: &Palette,
    content_rect: Rect,
    notifications: &crate::notifications::View,
    actions: &mut Vec<UiAction>,
) {
    let toasts = notifications.visible;
    if toasts.is_empty() {
        return;
    }

    const MARGIN: f32 = 12.0;
    const GAP: f32 = 8.0;
    const PAD: f32 = 10.0;

    let width = 320.0_f32.min(content_rect.width() - MARGIN * 2.0);
    if width < 120.0 {
        // A window too narrow to read one in is a window too narrow to cover
        // with one.
        return;
    }

    // Where the bell is, if the address bar drew one this frame.
    let anchor: Option<Rect> = root
        .ctx()
        .data(|data| data.get_temp::<Rect>(Id::unique(BELL_ANCHOR)));

    let mut dismissed = None;
    let mut clear_all = false;
    let mut top = content_rect.top() + MARGIN;

    egui::Area::new(Id::unique("heion_toasts"))
        .order(egui::Order::Foreground)
        .fixed_pos(content_rect.min)
        .show(root.ctx(), |ui| {
            let painter = ui.painter().with_clip_rect(content_rect);
            for toast in toasts {
                let wrap = width - PAD * 2.0;
                let title = painter.layout(
                    ellipsize(&toast.title, 120),
                    FontId::proportional(12.5),
                    palette.text,
                    wrap,
                );
                let body = (!toast.body.trim().is_empty()).then(|| {
                    painter.layout(
                        ellipsize(&toast.body, 300),
                        FontId::proportional(11.5),
                        palette.text_muted,
                        wrap,
                    )
                });

                let title_height = title.size().y;
                let mut height = PAD * 2.0 + title_height;
                if let Some(body) = &body {
                    height += 3.0 + body.size().y;
                }

                let rect = Rect::from_min_size(
                    pos2(content_rect.right() - MARGIN - width, top),
                    vec2(width, height),
                );
                if rect.bottom() > content_rect.bottom() {
                    break;
                }

                // Grow out of the bell rather than simply appear: a
                // notification with no visible cause reads as the window doing
                // something, not the page.
                //
                // Driven by the toast's own age, not `animate_bool_with_time`.
                // Asked to animate a brand-new id towards `true`, egui seeds
                // the entry with the target and hands it straight back, so the
                // ramp never runs and every toast snaps to its resting place
                // fully drawn. The id here is new every time by construction,
                // so that is the only thing that would ever have happened.
                let grow = if palette.material.animation > 0.0 {
                    glass::ease_out(
                        (toast.age.as_secs_f32() / crate::notifications::MORPH.as_secs_f32())
                            .clamp(0.0, 1.0),
                    )
                } else {
                    1.0
                };
                let rect = anchor.map_or(rect, |from| lerp_rect(from, rect, grow));

                // Claim the space. An `Area` whose contents are only painted
                // never grows its own `min_rect`, so egui stores it as
                // zero-sized, `layer_id_at` never resolves the pointer to it,
                // and `is_pointer_over_egui` stays false — which is exactly
                // what the event loop uses to decide a click belongs to the
                // page. The toast would show a pointing-hand cursor, refuse to
                // be dismissed, and pass the click through to the page under it.
                ui.advance_cursor_after_rect(rect);

                // Keyed on the toast's own id rather than its position, so
                // dismissing the one above does not hand its hover state to
                // the next.
                let response = ui.interact(
                    rect,
                    Id::unique("heion_toast").with(toast.id),
                    Sense::click(),
                );
                if response.clicked() {
                    if toast.browser_update {
                        actions.push(UiAction::OpenUpdates);
                    } else if let Some(tab) = toast.tab {
                        actions.push(UiAction::ShowNotifiedTab(tab));
                    }
                    dismissed = Some(toast.id);
                }
                if response.hovered() {
                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                }

                let surface = crate::overlay_glass::Surface::begin(ui);
                if !surface.is_native() {
                    glass::paint(
                        &painter,
                        rect,
                        palette,
                        Glass::of(Surface::Menu)
                            .radius(Tier::Floating)
                            .opaque(palette.bg)
                            .border(palette.border),
                    );
                }

                // Text only once there is somewhere to put it — at the start of
                // the morph the surface is bell-sized, and anything drawn into
                // it would spill out and then snap into place.
                let ink = ((grow - 0.45) / 0.55).clamp(0.0, 1.0);
                if ink > 0.0 {
                    let text_left = rect.left() + PAD;
                    let text_top = rect.top() + PAD;
                    painter.galley(
                        pos2(text_left, text_top),
                        title,
                        palette.text.gamma_multiply(ink),
                    );
                    if let Some(body) = body {
                        painter.galley(
                            pos2(text_left, text_top + title_height + 3.0),
                            body,
                            palette.text_muted.gamma_multiply(ink),
                        );
                    }
                }

                surface.finish(
                    ui,
                    rect.intersect(content_rect),
                    crate::overlay_glass::Role::Panel,
                );
                top = rect.bottom() + GAP;
            }

            // ── Clearing the lot. Only worth offering once the tray is open
            // and there is more than one thing in it — with a single
            // notification, clicking it is already the shorter way.
            if notifications.open && toasts.len() > 1 {
                let rect = Rect::from_min_size(
                    pos2(content_rect.right() - MARGIN - width, top),
                    vec2(width, 26.0),
                );
                if rect.bottom() <= content_rect.bottom() {
                    ui.advance_cursor_after_rect(rect);
                    let response =
                        ui.interact(rect, Id::unique("heion_toasts_clear"), Sense::click());
                    if response.clicked() {
                        clear_all = true;
                    }
                    if response.hovered() {
                        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                    }
                    let lit = glass::ease_out(ui.ctx().animate_bool_with_time(
                        Id::unique("heion_toasts_clear_hover"),
                        response.hovered(),
                        0.12,
                    ));
                    let surface = crate::overlay_glass::Surface::begin(ui);
                    if !surface.is_native() {
                        glass::paint(
                            &painter,
                            rect,
                            palette,
                            Glass::of(Surface::Menu)
                                .radius(Tier::Tooltip)
                                .opaque(palette.bg)
                                .border(palette.border),
                        );
                    }
                    painter.text(
                        rect.center(),
                        Align2::CENTER_CENTER,
                        tr("chrome-clear-all"),
                        FontId::proportional(11.5),
                        theme::mix(palette.text_muted, palette.text, lit),
                    );
                    surface.finish(ui, rect, crate::overlay_glass::Role::Status);
                }
            }
        });

    if let Some(id) = dismissed {
        actions.push(UiAction::DismissNotification(id));
    }
    if clear_all {
        actions.push(UiAction::ClearNotifications);
    }
}

pub(super) fn draw_status_text(root: &Ui, palette: &Palette, content_rect: Rect, status: &str) {
    if status.trim().is_empty() {
        return;
    }
    let font = FontId::proportional(11.5);
    let text = ellipsize(status, 128);
    let desired = root
        .painter()
        .layout_no_wrap(text.clone(), font.clone(), palette.text)
        .size();
    let width = (desired.x + 20.0).min((content_rect.width() - 16.0).min(520.0));
    let height = 24.0;
    if width < 24.0 {
        return;
    }
    let rect = Rect::from_min_size(
        pos2(
            content_rect.left() + 8.0,
            content_rect.bottom() - height - 8.0,
        ),
        vec2(width, height),
    );
    let role = crate::overlay_glass::Role::Status;
    egui::Area::new(Id::unique("heion_link_preview"))
        .order(egui::Order::Foreground)
        .interactable(false)
        .fixed_pos(rect.min)
        .constrain(false)
        .fade_in(false)
        .show(root.ctx(), |ui| {
            let surface = crate::overlay_glass::Surface::begin(ui);
            if !surface.is_native() {
                glass::paint(
                    ui.painter(),
                    rect,
                    palette,
                    Glass::of(Surface::Menu)
                        .opaque(palette.bg)
                        .radius_exact(role.radius())
                        .border(palette.border),
                );
            }
            crate::overlay_glass::row_label(
                ui,
                rect.shrink2(vec2(10.0, 0.0)),
                &text,
                font,
                palette.text_muted,
            );
            surface.finish(ui, rect, role);
            ui.advance_cursor_after_rect(rect);
        });
}
