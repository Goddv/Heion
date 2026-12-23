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
    use crate::library::Bucket;
    let palette = chrome.palette;
    if chrome.library.history.is_empty() {
        return;
    }
    let now = crate::app::now();
    let groups = chrome.library.browse("", now);
    let count = |buckets: &[Bucket]| -> usize {
        groups
            .iter()
            .filter(|(bucket, _)| buckets.contains(bucket))
            .map(|(_, rows)| rows.len())
            .sum()
    };
    let today = count(&[Bucket::Today]);
    let week = count(&[Bucket::Today, Bucket::Yesterday, Bucket::ThisWeek]);
    let mut sites: std::collections::HashMap<String, usize> = std::collections::HashMap::new();
    for visit in &chrome.library.history {
        if let Some(host) = url::Url::parse(&visit.url).ok().and_then(|url| {
            url.host_str()
                .map(|host| host.trim_start_matches("www.").to_owned())
        }) {
            *sites.entry(host).or_default() += 1;
        }
    }
    stat_tiles(
        ui,
        &palette,
        &[
            (Icon::Clock, today.to_string(), tr("history-stat-today")),
            (Icon::Calendar, week.to_string(), tr("history-stat-week")),
            (Icon::Globe, sites.len().to_string(), tr("history-sites")),
        ],
    );
    let mut top: Vec<_> = sites.into_iter().collect();
    top.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    top.truncate(8);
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
            for (host, visits) in top {
                let chosen = chrome.browser.history_query == host;
                let label = format!("{host}  {visits}");
                if crate::widgets::Controls::press_if(
                    ui,
                    true,
                    egui::Button::new(label).selected(chosen),
                )
                .clicked()
                {
                    chrome.browser.history_query = if chosen { String::new() } else { host };
                }
            }
        });
    }
    ui.add_space(18.0);
}

/// A row of figures, each in a card of its own with an icon, a number and
/// what it counts. Two to a row on a narrow page.
pub(crate) fn stat_tiles(ui: &mut Ui, palette: &Palette, tiles: &[(Icon, String, &str)]) {
    const GAP: f32 = 10.0;
    const HEIGHT: f32 = 70.0;
    let width = ui.available_width();
    let per_row = if width < 420.0 { 2 } else { tiles.len().max(1) };
    let tile = (width - GAP * (per_row as f32 - 1.0)) / per_row as f32;
    for chunk in tiles.chunks(per_row) {
        let (row, _) = ui.allocate_exact_size(vec2(width, HEIGHT), Sense::hover());
        for (index, (icon, value, label)) in chunk.iter().enumerate() {
            let rect = Rect::from_min_size(
                pos2(row.left() + index as f32 * (tile + GAP), row.top()),
                vec2(tile, HEIGHT),
            );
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
            ui.painter().text(
                pos2(rect.left() + 50.0, rect.center().y - 9.0),
                Align2::LEFT_CENTER,
                value,
                FontId::proportional(19.0),
                palette.text,
            );
            crate::overlay_glass::row_label(
                ui,
                Rect::from_min_max(
                    pos2(rect.left() + 50.0, rect.center().y + 3.0),
                    pos2(rect.right() - 10.0, rect.center().y + 19.0),
                ),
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
    let palette = chrome.palette;
    let palette = &palette;
    let now = crate::app::now();
    let groups = chrome.library.browse(&chrome.browser.history_query, now);
    if groups.is_empty() {
        ui.label(
            RichText::new(if chrome.library.history.is_empty() {
                tr("chrome-nothing-here-yet")
            } else {
                tr("chrome-no-pages-match-that-search")
            })
            .size(13.5)
            .color(palette.text_muted),
        );
        return;
    }
    // Rows slide up into the place of one that was forgotten, and around one
    // another as the search narrows.
    let origin = ui.max_rect().top();
    let duration = palette.material.animation;
    for (bucket, rows) in groups {
        super::show_card(ui, palette, builtin_card(palette), |ui| {
            ui.set_width(ui.available_width());
            ui.label(
                RichText::new(bucket.label())
                    .size(15.0)
                    .strong()
                    .color(palette.text),
            );
            ui.add_space(6.0);
            for (index, visit) in rows {
                let (row, response) =
                    ui.allocate_exact_size(vec2(ui.available_width(), ROW), Sense::click());
                let place = Id::unique(("history_place", visit.at, visit.url.as_str()));
                let row = row.translate(vec2(
                    0.0,
                    motion::slide(ui.ctx(), place, row.min.y - origin, duration),
                ));
                // A list row, not a button: it fills only under
                // the pointer, like the sidebar's tab rows.
                let hover = glass::ease_out(ui.ctx().animate_bool_with_time(
                    response.id.with("hover"),
                    response.hovered(),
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
                let title = if visit.title.is_empty() {
                    visit.url.as_str()
                } else {
                    visit.title.as_str()
                };
                let labels = row
                    .with_min_x(row.left() + 34.0)
                    .with_max_x(row.right() - 84.0);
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
                ui.painter().text(
                    pos2(row.max.x - 34.0, row.center().y),
                    Align2::RIGHT_CENTER,
                    visit.local_time().strftime("%H:%M").to_string(),
                    FontId::proportional(11.5),
                    muted,
                );
                let forget = Rect::from_center_size(
                    pos2(row.max.x - 14.0, row.center().y),
                    vec2(18.0, 18.0),
                );
                let remove = ui.interact(
                    forget,
                    Id::unique("heion_forget").with(index),
                    Sense::click(),
                );
                if response.hovered() || remove.hovered() || remove.has_focus() {
                    icons::paint_icon_button(ui, &remove, Icon::Close, 11.0, palette);
                }
                if remove.clicked() {
                    actions.push(UiAction::ForgetVisit(index));
                } else if response.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                    actions.push(UiAction::Navigate(visit.url.clone()));
                }
            }
        });
        ui.add_space(12.0);
    }
}
