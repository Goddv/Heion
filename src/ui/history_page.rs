//! The History page.

use super::*;

/// heion://history — everything visited, newest first, grouped by how long ago
/// and searchable.
pub(super) fn draw_history_page(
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
    let mut ui = root.new_child(
        egui::UiBuilder::new()
            .max_rect(page)
            .layout(egui::Layout::top_down(egui::Align::Min)),
    );
    ui.shrink_clip_rect(page);

    let has_history = !chrome.library.history.is_empty();
    settings_page::page_heading(
        &mut ui,
        &palette,
        tr("common-history"),
        Some(tr("history-description")),
        |ui| {
            if has_history
                && icons::labelled_button(
                    ui,
                    Icon::Trash,
                    15.0,
                    &palette,
                    true,
                    tr("chrome-clear-all-history"),
                )
                .clicked()
            {
                actions.push(UiAction::ClearHistory);
            }
        },
    );
    builtin_search(
        &mut ui,
        &palette,
        "history_search",
        &mut chrome.browser.history_query,
        tr("chrome-search-history"),
    );
    ui.add_space(16.0);
    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(&mut ui, |ui| {
            history_overview(ui, chrome);
            history_list(ui, chrome, actions);
        });
}

/// Figures over the whole history: pages today and this week, how many
/// sites, and the sites visited most, each a click from filtering to it.
pub(crate) fn history_overview(ui: &mut Ui, chrome: &mut ChromeContext) {
    let palette = chrome.palette;
    if chrome.library.history.is_empty() {
        return;
    }
    let now = crate::app::now();
    let today = chrome.library.visits_within(0, now);
    let week = chrome.library.visits_within(6, now);
    let sites = chrome.library.top_sites(usize::MAX);
    stat_tiles(
        ui,
        &palette,
        &[
            (Icon::Clock, today.to_string(), tr("history-stat-today")),
            (Icon::Calendar, week.to_string(), tr("history-stat-week")),
            (Icon::Globe, sites.len().to_string(), tr("history-sites")),
        ],
    );
    let top = &sites[..sites.len().min(8)];
    if top.len() > 1 {
        ui.add_space(14.0);
        ui.label(
            RichText::new(tr("history-most-visited"))
                .size(12.0)
                .color(palette.text_muted),
        );
        ui.add_space(4.0);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
            for site in top {
                let chosen = chrome.browser.history_query == site.host;
                let label = format!("{}  {}", site.host, site.visits);
                if crate::widgets::Controls::press_if(
                    ui,
                    true,
                    egui::Button::new(label).selected(chosen),
                )
                .clicked()
                {
                    chrome.browser.history_query = if chosen {
                        String::new()
                    } else {
                        site.host.clone()
                    };
                }
            }
        });
    }
    ui.add_space(18.0);
}

/// A row of figures, each in a card of its own with an icon, a number and
/// what it counts. A short last row shares out all the remaining width.
pub(crate) fn stat_tiles(ui: &mut Ui, palette: &Palette, tiles: &[(Icon, String, &str)]) {
    const GAP: f32 = 10.0;
    const HEIGHT: f32 = 70.0;
    let width = ui.available_width();
    let per_row = if width < 290.0 {
        1
    } else if width < 440.0 {
        2
    } else {
        tiles.len().max(1)
    };
    for chunk in tiles.chunks(per_row) {
        let tile = (width + GAP) / chunk.len() as f32 - GAP;
        let (id, row) = ui.allocate_space(vec2(width, HEIGHT));
        for (index, (icon, value, label)) in chunk.iter().enumerate() {
            let rect = Rect::from_min_size(
                pos2(row.left() + index as f32 * (tile + GAP), row.top()),
                vec2(tile, HEIGHT),
            );
            let response = ui.interact(rect, id.with(index), Sense::hover());
            response.widget_info(|| {
                egui::WidgetInfo::labeled(egui::Role::Label, true, format!("{label} · {value}"))
            });
            super::paint_card(ui, rect, palette.corner(Tier::Card), palette);
            let badge = pos2(rect.left() + 26.0, rect.center().y);
            ui.painter()
                .circle_filled(badge, 15.0, palette.accent.gamma_multiply(0.15));
            icons::draw_icon(
                ui.painter(),
                Rect::from_center_size(badge, vec2(16.0, 16.0)),
                *icon,
                palette.accent_ink(),
            );
            let text = rect
                .with_min_x(rect.left() + 50.0)
                .with_max_x(rect.right() - 10.0);
            crate::overlay_glass::row_label(
                ui,
                text.translate(vec2(0.0, -9.0)),
                value,
                FontId::proportional(19.0),
                palette.text,
            );
            crate::overlay_glass::row_label(
                ui,
                text.translate(vec2(0.0, 11.0)),
                label,
                FontId::proportional(12.0),
                palette.text_muted,
            );
        }
        ui.add_space(GAP - ui.spacing().item_spacing.y);
    }
}

/// The history itself, by day, filtered by the history search.
pub(crate) fn history_list(ui: &mut Ui, chrome: &mut ChromeContext, actions: &mut Vec<UiAction>) {
    const ROW: f32 = 34.0;
    // Rows drawn beyond the visible ones, so that Tab can reach the next.
    const MARGIN: usize = 3;
    let palette = chrome.palette;
    let palette = &palette;
    let now = crate::app::now();
    let groups = chrome.library.browse(&chrome.browser.history_query, now);
    if groups.is_empty() {
        let empty = chrome.library.history.is_empty();
        ui.add_space(if empty { 40.0 } else { 12.0 });
        ui.vertical_centered(|ui| {
            if empty {
                let (rect, _) = ui.allocate_exact_size(vec2(40.0, 40.0), Sense::hover());
                icons::draw_icon(
                    ui.painter(),
                    rect,
                    Icon::Clock,
                    palette.text_muted.gamma_multiply(0.6),
                );
            }
            ui.label(
                RichText::new(if empty {
                    tr("newtab-nothing-visited-yet")
                } else {
                    tr("chrome-no-pages-match-that-search")
                })
                .size(13.5)
                .color(palette.text_muted),
            );
            if !empty {
                ui.add_space(6.0);
                if crate::widgets::Controls::press(ui, tr("settings-clear-search")).clicked() {
                    chrome.browser.history_query.clear();
                    ui.ctx().request_repaint();
                }
            }
        });
        return;
    }
    // Rows slide up into the place of one that was forgotten, and around one
    // another as the search narrows.
    let origin = ui.max_rect().top();
    let duration = palette.material.animation;
    let this_year = crate::library::local_time(now).year();
    for (bucket, rows) in groups.iter() {
        super::show_card(ui, palette, builtin_card(palette), |ui| {
            ui.set_width(ui.available_width());
            ui.label(
                RichText::new(bucket.label())
                    .size(15.0)
                    .strong()
                    .color(palette.text),
            );
            ui.add_space(6.0);
            // Every row is as tall as the next, so only those in sight have
            // to be laid out: a full history has twenty thousand.
            let step = ROW + ui.spacing().item_spacing.y;
            let height = rows.len() as f32 * step - ui.spacing().item_spacing.y;
            let (_, list) = ui.allocate_space(vec2(ui.available_width(), height));
            let clip = ui.clip_rect();
            let shown = rows_in_sight(list.top(), clip, step, rows.len(), MARGIN);
            for at in shown {
                let index = rows[at];
                let visit = &chrome.library.history[index];
                let row = Rect::from_min_size(
                    pos2(list.left(), list.top() + at as f32 * step),
                    vec2(list.width(), ROW),
                );
                let place = Id::unique(("history_place", visit.at, visit.url.as_str()));
                let row = row.translate(vec2(
                    0.0,
                    motion::slide(ui.ctx(), place, row.min.y - origin, duration),
                ));
                // While filtering, the link and its remove button should
                // follow the painted row together.
                let response = ui.interact(row, place.with(("visit", index)), Sense::click());
                let title = if visit.title.is_empty() {
                    visit.url.as_str()
                } else {
                    visit.title.as_str()
                };
                response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Link, true, title));
                let forget = Rect::from_center_size(
                    pos2(row.max.x - 14.0, row.center().y),
                    vec2(24.0, 24.0),
                );
                let remove = ui.interact(forget, place.with(("forget", index)), Sense::click());
                remove.widget_info(|| {
                    egui::WidgetInfo::labeled(
                        egui::Role::Button,
                        true,
                        format!("{} · {title}", tr("common-remove")),
                    )
                });
                if response.gained_focus() || remove.gained_focus() {
                    response.scroll_to_me(None);
                }
                if remove.clicked() {
                    actions.push(UiAction::ForgetVisit(index));
                } else if response.clicked() {
                    actions.push(UiAction::Navigate(visit.url.clone()));
                }
                // A list row, not a button: it fills only under
                // the pointer, like the sidebar's tab rows.
                // Its remove button is part of it.
                let hovered = response.hovered() || remove.hovered();
                let hover = glass::ease_out(ui.ctx().animate_bool_with_time(
                    response.id.with("hover"),
                    hovered,
                    palette.material.animation,
                ));
                if response.is_pointer_button_down_on() {
                    ui.painter()
                        .rect_filled(row, palette.corner(Tier::Row), palette.active);
                } else if hover > 0.0 {
                    ui.painter().rect_filled(
                        row,
                        palette.corner(Tier::Row),
                        palette.surface_hover.gamma_multiply(hover),
                    );
                }
                if response.has_focus() {
                    icons::paint_focus(ui, palette, row, Tier::Row);
                }
                let ink = palette.text;
                let muted = palette.text_muted;
                let icon_rect = Rect::from_center_size(
                    pos2(row.min.x + 16.0, row.center().y),
                    vec2(15.0, 15.0),
                );
                if !paint_site_icon(ui, chrome.saved_favicons, &visit.url, icon_rect) {
                    icons::draw_icon(ui.painter(), icon_rect, Icon::Globe, muted);
                }
                let when = ui.painter().layout_no_wrap(
                    visit_time(
                        *bucket,
                        &visit.local_time(),
                        this_year,
                        row.width() >= 460.0,
                    ),
                    FontId::proportional(11.5),
                    muted,
                );
                let labels = row
                    .with_min_x(row.left() + 34.0)
                    .with_max_x(row.right() - 50.0 - when.size().x);
                crate::overlay_glass::row_label(
                    ui,
                    labels.translate(vec2(0.0, -7.0)),
                    title,
                    FontId::proportional(13.5),
                    ink,
                );
                crate::overlay_glass::row_label(
                    ui,
                    labels.translate(vec2(0.0, 8.0)),
                    &visit.url,
                    FontId::proportional(11.5),
                    muted,
                );
                ui.painter().galley(
                    pos2(
                        row.max.x - 34.0 - when.size().x,
                        row.center().y - when.size().y * 0.5,
                    ),
                    when,
                    muted,
                );
                if hovered || response.has_focus() || remove.has_focus() {
                    icons::paint_icon_button(ui, &remove, Icon::Close, 11.0, palette);
                }
                if remove.hovered() {
                    crate::overlay_glass::tooltip(remove, palette, tr("chrome-remove-from-list"));
                } else if response.hovered() {
                    response
                        .on_hover_cursor(CursorIcon::PointingHand)
                        .on_hover_text(visit.url.as_str());
                }
            }
        });
        ui.add_space(12.0);
    }
}

/// Which of `count` rows, each `step` tall from `top` down, are in `clip` or
/// within `margin` rows of it.
fn rows_in_sight(
    top: f32,
    clip: Rect,
    step: f32,
    count: usize,
    margin: usize,
) -> std::ops::Range<usize> {
    // Casting to an integer stops at zero for a list that starts below the top.
    let first = ((clip.top() - top) / step).floor() as usize;
    let last = ((clip.bottom() - top) / step).ceil() as usize;
    first.saturating_sub(margin).min(count)..last.saturating_add(margin).min(count)
}

/// The time of a visit from today or yesterday, and the date of an older one.
/// A row without the room for a date names the day in numbers.
fn visit_time(
    bucket: crate::library::Bucket,
    when: &jiff::ZonedDateTime,
    this_year: i16,
    roomy: bool,
) -> String {
    use crate::library::Bucket;
    match bucket {
        Bucket::Today | Bucket::Yesterday => when.strftime("%H:%M").to_string(),
        _ if !roomy => when.strftime("%Y-%m-%d").to_string(),
        _ if when.year() == this_year => crate::newtab::calendar_date(when),
        _ => format!("{} {}", crate::newtab::calendar_date(when), when.year()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_rows_near_the_visible_part_are_drawn() {
        let clip = Rect::from_min_max(pos2(0.0, 100.0), pos2(400.0, 500.0));
        // A list that starts in sight, one scrolled far down, one still below.
        assert_eq!(rows_in_sight(120.0, clip, 40.0, 20_000, 3), 0..13);
        assert_eq!(rows_in_sight(-39_900.0, clip, 40.0, 20_000, 3), 997..1013);
        assert_eq!(rows_in_sight(900.0, clip, 40.0, 20_000, 3), 0..3);
        // One that has gone past the top, and one shorter than the window.
        assert!(rows_in_sight(-39_900.0, clip, 40.0, 50, 3).is_empty());
        assert_eq!(rows_in_sight(120.0, clip, 40.0, 2, 3), 0..2);
    }
}
