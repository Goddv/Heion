//! The favourites card, its star, and the hover card and menu it shares.

use super::*;

/// The favourites star, sitting just after the forward button. Returns its
/// rect so the hover card can be anchored to it.
pub(super) fn draw_favourite_star(
    ui: &mut Ui,
    chrome: &mut ChromeContext,
    actions: &mut Vec<UiAction>,
) -> Rect {
    let palette = chrome.palette;
    let url = chrome
        .browser
        .active_tab()
        .map(|tab| tab.url.clone())
        .unwrap_or_default();
    let saved = !url.is_empty() && chrome.library.is_favourite(&url);

    let response = icons::icon_button(ui, Icon::Star, SIDEBAR_ICON, &palette, !url.is_empty());
    let label = if saved {
        tr("chrome-remove-from-favourites")
    } else {
        tr("chrome-add-to-favourites")
    };
    response.widget_info(|| {
        egui::WidgetInfo::labeled(
            egui::Role::Button,
            response.enabled() && !url.is_empty(),
            label,
        )
    });
    let rect = response.rect;
    let lit = glass::ease_out(ui.ctx().animate_bool_with_time(
        ui.scope_id().with("favourite_lit"),
        saved,
        palette.material.animation,
    ));
    if lit > 0.0 {
        // The material has declared a `glow` and a `glow_reach` all along, and
        // the starred state was the one place that said "saved" with a hue and
        // nothing else. A hue is something to read; a light coming on is
        // something you feel change, which is what a state you just toggled
        // should be.
        ui.painter().add(glass::shadow(
            rect,
            f32::from(palette.radius(Tier::Control)),
            palette.accent.gamma_multiply(palette.material.glow * lit),
            palette.material.glow_reach,
            glass::Inner::Under,
        ));
        // No filled star in the vendored pack, so the colour still has to do
        // the other half of the work.
        icons::draw_icon(
            ui.painter(),
            Rect::from_center_size(rect.center(), vec2(SIDEBAR_ICON, SIDEBAR_ICON)),
            Icon::Star,
            palette.accent.gamma_multiply(lit),
        );
    }
    if crate::overlay_glass::tooltip(response, &palette, label).clicked() {
        actions.push(UiAction::ToggleFavourite);
    }
    rect
}

/// A card that opens while the pointer is on `anchor` and stays open while it
/// is on either. Returns the rect it drew into, so a caller can tell whether
/// it is showing.
///
/// Shared because every reveal in the bar wants the same behaviour, and the
/// fiddly parts — the gap between trigger and card counting as "still here",
/// growing downward so the card never covers what opened it — are worth
/// getting right once.
pub(super) fn hover_card(
    root: &mut Ui,
    palette: &Palette,
    key: &str,
    anchor: Rect,
    size: egui::Vec2,
    add: impl FnOnce(&mut Ui, Rect, Palette),
) -> Option<Rect> {
    let ctx = root.ctx().clone();
    let id = Id::unique(key);
    let pointer = ctx.input(|input| input.pointer.latest_pos());
    let was_open = ctx.data(|data| data.get_temp::<bool>(id)).unwrap_or(false);

    let card = anchored_popup(anchor, size, ctx.content_rect(), true);
    // Cover the gap in either direction when the panel flips.
    let (top, bottom) = if card.top() >= anchor.bottom() {
        (anchor.bottom(), card.top())
    } else {
        (card.bottom(), anchor.top())
    };
    let bridge = Rect::from_min_max(
        pos2(anchor.left().min(card.left()), top),
        pos2(anchor.right().max(card.right()), bottom),
    );
    let open = pointer.is_some_and(|pos| {
        anchor.contains(pos)
            || (was_open && (card.expand(6.0).contains(pos) || bridge.contains(pos)))
    });
    ctx.data_mut(|data| data.insert_temp(id, open));

    let grow = glass::ease_out(ctx.animate_bool_with_time(
        id.with("grow"),
        open,
        palette.material.animation.min(0.13),
    ));
    if grow <= 0.0 {
        ctx.data_mut(|data| data.remove::<Rect>(id.with("visible_rect")));
        return None;
    }
    let drawn = Rect::from_min_max(
        anchor.min.lerp(card.min, grow),
        anchor.max.lerp(card.max, grow),
    );
    ctx.data_mut(|data| data.insert_temp(id.with("visible_rect"), drawn));

    egui::Area::new(id.with("area"))
        .order(egui::Order::Foreground)
        .fixed_pos(drawn.min)
        .constrain(false)
        .show(&ctx, |ui| {
            // Room for the shadow, which is painted outside the card. Clipping
            // tight to the card scissors it off with a hard rectangle and
            // leaves a square-cornered wedge of shadow outside each rounded
            // corner — the second corner that kept showing up in screenshots.
            ui.set_clip_rect(drawn.expand(glass::room(palette.radius(Tier::Floating))));
            let painter = ui.painter();
            let surface = crate::overlay_glass::Surface::begin(ui);
            if !surface.is_native() {
                glass::paint(
                    painter,
                    drawn,
                    &palette.reaching(PANEL_REACH),
                    Glass::of(Surface::Menu)
                        .radius(Tier::Floating)
                        .opaque(palette.bg)
                        .border(palette.border),
                );
            }
            // The contents keep the tight clip, so a half-grown card shows the
            // top of a whole one rather than a squashed one — and so its
            // widgets are not interactive before they are visible.
            ui.set_clip_rect(drawn);
            // The card knows where it landed; its contents do not. Handing the
            // palette down rather than letting the closure capture the outer
            // one is what lets pale text turn dark when this card opens over a
            // white page in dark mode.
            let ink = if surface.is_native() {
                *palette
            } else {
                palette.reaching(PANEL_REACH).over(drawn)
            };
            add(ui, card, ink);
            surface.finish(ui, drawn, crate::overlay_glass::Role::Panel);
            ui.advance_cursor_after_rect(drawn);
        });
    Some(drawn)
}

/// A small floating list, anchored under `at`. Used for right-click menus in
/// the chrome, which egui's own menus do not cover because these hang off
/// hand-drawn rows rather than widgets.
pub(super) fn popup_menu<T: Clone>(
    ctx: &egui::Context,
    palette: &Palette,
    key: Id,
    at: egui::Pos2,
    rows: &[(String, T)],
) -> Option<T> {
    const ROW: f32 = 28.0;
    let width = 200.0;
    let rect = clamp_into(
        Rect::from_min_size(at, vec2(width, rows.len() as f32 * ROW + 12.0)),
        ctx.content_rect(),
    );
    let mut chosen = None;
    egui::Area::new(key)
        .order(egui::Order::Foreground)
        .fixed_pos(rect.min)
        .constrain(false)
        .show(ctx, |ui| {
            let painter = ui.painter();
            let surface = crate::overlay_glass::Surface::begin(ui);
            let fallback = palette.reaching(PANEL_REACH).over(rect);
            let palette = if surface.is_native() {
                palette
            } else {
                &fallback
            };
            if !surface.is_native() {
                glass::paint(
                    painter,
                    rect,
                    palette,
                    Glass::of(Surface::Menu)
                        .opaque(palette.bg)
                        .border(palette.border),
                );
            }
            crate::overlay_glass::scroll_body(ui, rect.shrink(6.0), |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                for (label, value) in rows {
                    let (row, response) =
                        ui.allocate_exact_size(vec2(ui.available_width(), ROW), Sense::click());
                    let ink = crate::widgets::button_ink(ui, &response, row, palette, false);
                    crate::overlay_glass::row_label(
                        ui,
                        row.shrink2(vec2(8.0, 0.0)),
                        label,
                        FontId::proportional(13.0),
                        ink,
                    );
                    if response.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                        chosen = Some(value.clone());
                    }
                }
            });
            surface.finish(ui, rect, crate::overlay_glass::Role::Menu);
            ui.advance_cursor_after_rect(rect);
        });
    chosen
}

/// Hovering the star opens a card of the favourites, rather than spending a
/// whole bar on them.
pub(super) fn draw_favourites_card(
    root: &mut Ui,
    chrome: &mut ChromeContext,
    actions: &mut Vec<UiAction>,
    star: Rect,
) {
    const ROW: f32 = 32.0;
    const TILE: f32 = 62.0;

    let palette = chrome.palette;
    let grid = chrome.settings.favourites_grid;
    let count = chrome.library.favourites.len().max(1);
    let size = if grid {
        let rows = count.div_ceil(4).clamp(1, 4) as f32;
        vec2(4.0 * TILE + 20.0, rows * TILE + 46.0)
    } else {
        vec2(300.0, count.clamp(1, 10) as f32 * ROW + 46.0)
    };

    let favourites = &chrome.library.favourites;
    let editing = chrome.browser.favourite_edit.clone();
    let id = Id::unique("heion_favourites_card");

    let mut toggle_layout = false;
    let mut edit: Option<Option<(String, String)>> = None;

    hover_card(
        root,
        &palette,
        "heion_favourites_card",
        star,
        size,
        |ui, card, palette| {
            let pointer = ui.ctx().input(|input| input.pointer.latest_pos());

            // ── Header: what this is, and how to show it.
            let header =
                Rect::from_min_size(card.min + vec2(12.0, 8.0), vec2(card.width() - 24.0, 20.0));
            ui.painter().text(
                header.left_center(),
                Align2::LEFT_CENTER,
                tr("common-favourites"),
                FontId::proportional(11.5),
                palette.text_muted,
            );
            let switch = Rect::from_center_size(
                pos2(header.max.x - 9.0, header.center().y),
                vec2(18.0, 18.0),
            );
            icons::draw_icon(
                ui.painter(),
                switch.shrink(3.0),
                if grid { Icon::Sidebar } else { Icon::Browser },
                palette.text_muted,
            );
            if ui
                .interact(switch, id.with("layout"), Sense::click())
                .on_hover_text(if grid {
                    tr("chrome-show-as-a-list")
                } else {
                    tr("chrome-show-as-tiles")
                })
                .on_hover_cursor(CursorIcon::PointingHand)
                .clicked()
            {
                toggle_layout = true;
            }

            let body = Rect::from_min_max(
                pos2(card.min.x + 10.0, card.min.y + 34.0),
                card.max - vec2(10.0, 8.0),
            );
            if favourites.is_empty() {
                ui.painter().text(
                    body.left_top() + vec2(4.0, 12.0),
                    Align2::LEFT_TOP,
                    tr("chrome-nothing-saved-yet-the-star-adds-this"),
                    FontId::proportional(12.0),
                    palette.text_muted,
                );
                return;
            }

            crate::overlay_glass::scroll_body(ui, body, |ui| {
                let body = ui.max_rect();
                if grid {
                    for (index, entry) in favourites.iter().enumerate() {
                        let (url, title) = (&entry.url, &entry.title);
                        let tile = Rect::from_min_size(
                            body.min + vec2((index % 4) as f32 * TILE, (index / 4) as f32 * TILE),
                            vec2(TILE - 6.0, TILE - 6.0),
                        );
                        ui.advance_cursor_after_rect(tile);
                        if !ui.is_rect_visible(tile) {
                            continue;
                        }
                        let response = ui.interact(tile, id.with(("tile", index)), Sense::click());
                        let over = pointer.is_some_and(|pos| tile.contains(pos));
                        if over {
                            ui.painter().rect_filled(
                                tile,
                                palette.corner(Tier::Card),
                                palette.surface_hover,
                            );
                        }
                        let badge = Rect::from_center_size(
                            pos2(tile.center().x, tile.min.y + 20.0),
                            vec2(26.0, 26.0),
                        );
                        ui.painter().rect_filled(
                            badge,
                            palette.corner(Tier::Control),
                            palette.accent.gamma_multiply(0.22),
                        );
                        if !paint_site_icon(ui, chrome.saved_favicons, url, badge.shrink(4.0)) {
                            ui.painter().text(
                                badge.center(),
                                Align2::CENTER_CENTER,
                                initial(title, url),
                                FontId::proportional(13.0),
                                palette.accent_ink(),
                            );
                        }
                        ui.painter().text(
                            pos2(tile.center().x, tile.max.y - 12.0),
                            Align2::CENTER_CENTER,
                            ellipsize(display_name(title, url), 9),
                            FontId::proportional(10.5),
                            palette.text,
                        );
                        if over {
                            let close = Rect::from_center_size(
                                pos2(tile.max.x - 8.0, tile.min.y + 8.0),
                                vec2(14.0, 14.0),
                            );
                            icons::draw_icon(
                                ui.painter(),
                                close.shrink(2.0),
                                Icon::Close,
                                palette.text_muted,
                            );
                            if ui
                                .interact(close, id.with(("gx", index)), Sense::click())
                                .clicked()
                            {
                                actions.push(UiAction::RemoveFavourite(url.clone()));
                            }
                        }
                        if response.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                            actions.push(UiAction::Navigate(url.clone()));
                        }
                    }
                    return;
                }

                for (index, entry) in favourites.iter().enumerate() {
                    let (url, title) = (&entry.url, &entry.title);
                    let row = Rect::from_min_size(
                        pos2(body.min.x, body.min.y + index as f32 * ROW),
                        vec2(body.width(), ROW - 2.0),
                    );
                    ui.advance_cursor_after_rect(row);
                    if !ui.is_rect_visible(row) {
                        continue;
                    }
                    let being_edited = editing.as_ref().is_some_and(|(at, _)| at == url);
                    let response = ui.interact(row, id.with(("row", index)), Sense::click());
                    // Hover from the pointer, not the row's response: the controls sit
                    // on top of the row, which stops the row counting as hovered.
                    let over = pointer.is_some_and(|pos| row.contains(pos));
                    if over && !being_edited {
                        ui.painter().rect_filled(
                            row,
                            palette.corner(Tier::Row),
                            palette.surface_hover,
                        );
                    }
                    let icon_rect = Rect::from_center_size(
                        pos2(row.min.x + 14.0, row.center().y),
                        vec2(14.0, 14.0),
                    );
                    if !paint_site_icon(ui, chrome.saved_favicons, url, icon_rect) {
                        icons::draw_icon(ui.painter(), icon_rect, Icon::Globe, palette.text_muted);
                    }

                    if being_edited {
                        let mut draft = editing
                            .as_ref()
                            .map(|(_, name)| name.clone())
                            .unwrap_or_default();
                        let field = Rect::from_min_max(
                            pos2(row.min.x + 28.0, row.min.y + 2.0),
                            pos2(row.max.x - 46.0, row.max.y - 2.0),
                        );
                        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(field));
                        let material = crate::overlay_glass::Surface::begin(&child);
                        let editor = child.add_sized(
                            field.size(),
                            material.text_edit(
                                TextEdit::singleline(&mut draft).font(FontId::proportional(12.5)),
                            ),
                        );
                        material.finish(&child, field, crate::overlay_glass::Role::Field);
                        if !editor.has_focus() && !editor.lost_focus() {
                            // Once, when the editor opens. Requesting it every frame pins the
                            // keyboard here: clicking the address bar takes focus for a single
                            // frame and loses it again, and every keystroke in the window ends up
                            // in this field until it is dismissed.
                            let focus_key = Id::unique("heion_ws_focus");
                            if ui.ctx().data(|data| data.get_temp::<usize>(focus_key))
                                != Some(index)
                            {
                                editor.request_focus();
                                ui.ctx().data_mut(|data| data.insert_temp(focus_key, index));
                            }
                        }
                        let entered = child.input(|input| input.key_pressed(Key::Enter));
                        let escaped = child.input(|input| input.key_pressed(Key::Escape));

                        // An explicit tick, because committing only on Enter-and-blur
                        // meant a rename was lost far more often than it was kept.
                        let save = Rect::from_center_size(
                            pos2(row.max.x - 30.0, row.center().y),
                            vec2(20.0, 20.0),
                        );
                        icons::draw_icon(
                            ui.painter(),
                            save.shrink(3.0),
                            Icon::Check,
                            palette.accent_ink(),
                        );
                        let saved = ui
                            .interact(save, id.with(("save", index)), Sense::click())
                            .on_hover_text(tr("common-save"))
                            .on_hover_cursor(CursorIcon::PointingHand)
                            .clicked();
                        let cancel = Rect::from_center_size(
                            pos2(row.max.x - 10.0, row.center().y),
                            vec2(20.0, 20.0),
                        );
                        icons::draw_icon(
                            ui.painter(),
                            cancel.shrink(4.0),
                            Icon::Close,
                            palette.text_muted,
                        );
                        let cancelled = ui
                            .interact(cancel, id.with(("cancelrename", index)), Sense::click())
                            .on_hover_text(tr("chrome-discard"))
                            .clicked();

                        if saved || entered {
                            actions.push(UiAction::RenameFavourite(url.clone(), draft.clone()));
                            edit = Some(None);
                        } else if cancelled || escaped {
                            edit = Some(None);
                        } else {
                            edit = Some(Some((url.clone(), draft)));
                        }
                        continue;
                    }

                    crate::overlay_glass::row_label(
                        ui,
                        row.with_min_x(row.left() + 28.0)
                            .with_max_x(row.right() - 46.0),
                        display_name(title, url),
                        FontId::proportional(13.0),
                        palette.text,
                    );
                    if over {
                        let rename = Rect::from_center_size(
                            pos2(row.max.x - 30.0, row.center().y),
                            vec2(18.0, 18.0),
                        );
                        icons::draw_icon(
                            ui.painter(),
                            rename.shrink(3.0),
                            Icon::Sliders,
                            palette.text_muted,
                        );
                        if ui
                            .interact(rename, id.with(("edit", index)), Sense::click())
                            .on_hover_text(tr("common-rename"))
                            .clicked()
                        {
                            edit = Some(Some((url.clone(), title.clone())));
                        }
                        let close = Rect::from_center_size(
                            pos2(row.max.x - 10.0, row.center().y),
                            vec2(18.0, 18.0),
                        );
                        icons::draw_icon(
                            ui.painter(),
                            close.shrink(3.0),
                            Icon::Close,
                            palette.text_muted,
                        );
                        if ui
                            .interact(close, id.with(("x", index)), Sense::click())
                            .on_hover_text(tr("common-remove"))
                            .clicked()
                        {
                            actions.push(UiAction::RemoveFavourite(url.clone()));
                        }
                    }
                    if response.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                        actions.push(UiAction::Navigate(url.clone()));
                    }
                }
            });
        },
    );

    if toggle_layout {
        chrome.settings.favourites_grid = !grid;
        actions.push(UiAction::PersistSettings);
    }
    if let Some(next) = edit {
        chrome.browser.favourite_edit = next;
    }
}
