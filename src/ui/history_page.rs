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
    ui.shrink_clip_rect(super::builtin_clip(page));

    let has_history = !chrome.library.history.is_empty();
    let mut requested = false;
    settings_page::page_heading_icon(
        &mut ui,
        &palette,
        Icon::History,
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
                requested = true;
            }
        },
    );
    settings_page::confirm_clear_history(&mut ui, &palette, chrome, requested, actions);
    let last_query = chrome.browser.history_query.clone();
    builtin_search(
        &mut ui,
        &palette,
        "history_search",
        &mut chrome.browser.history_query,
        tr("chrome-search-history"),
    );
    ui.add_space(10.0);
    let mut list = egui::ScrollArea::vertical();
    if last_query != chrome.browser.history_query {
        list = list.vertical_scroll_offset(0.0);
    }
    super::builtin_scroll(&mut ui, list, |ui| {
        history_overview(ui, chrome);
        history_list(ui, chrome, actions);
    });
}

/// Keep the count separate so it stays legible when a long label has to
/// truncate. The same filters are used for tabs, visits and downloads.
pub(crate) fn activity_filter(
    ui: &mut Ui,
    palette: &Palette,
    label: &str,
    count: usize,
    selected: bool,
) -> egui::Response {
    let font = FontId::proportional(13.0);
    let text_width = ui
        .painter()
        .layout_no_wrap(label.to_owned(), font.clone(), palette.text)
        .size()
        .x;
    let number = ui.painter().layout_no_wrap(
        count.to_string(),
        FontId::proportional(12.0),
        palette.accent_ink(),
    );
    let width = text_width + number.size().x + 33.0;
    let size = vec2(width.min(ui.max_rect().width()), 30.0);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    response.widget_info(|| {
        egui::WidgetInfo::selected(
            egui::Role::RadioButton,
            ui.is_enabled(),
            selected,
            format!("{label} · {count}"),
        )
    });
    let duration = palette.material.animation.min(0.18);
    let on = glass::ease_out(ui.ctx().animate_bool_with_time(
        response.id.with("selected"),
        selected,
        duration,
    ));
    let hover = glass::ease_out(ui.ctx().animate_bool_with_time(
        response.id.with("hover"),
        response.hovered(),
        duration,
    ));
    if hover > 0.0 {
        ui.painter().rect_filled(
            rect,
            palette.corner(Tier::Row),
            palette.surface_hover.gamma_multiply(hover),
        );
    }
    afterglow::selection(ui, rect, palette, on);
    if response.has_focus() {
        icons::paint_focus(ui, palette, rect, Tier::Row);
    }
    let right = rect.right() - 11.0 - number.size().x;
    crate::overlay_glass::row_label(
        ui,
        rect.with_min_x(rect.left() + 13.0).with_max_x(right - 9.0),
        label,
        font,
        theme::mix(palette.text_muted, palette.text, on.max(hover)),
    );
    ui.painter().galley(
        pos2(right, rect.center().y - number.size().y * 0.5),
        number,
        palette.accent_ink(),
    );
    let response = response.on_hover_cursor(CursorIcon::PointingHand);
    if rect.width() < width {
        response.on_hover_text(label)
    } else {
        response
    }
}

/// A rule after each heading separates groups without boxing in every row.
pub(crate) fn activity_heading(ui: &mut Ui, palette: &Palette, title: &str, count: usize) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(title).size(14.5).strong().color(palette.text));
        ui.label(
            RichText::new(count.to_string())
                .size(12.0)
                .color(palette.text_muted),
        );
        let (rule, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
        ui.painter().hline(
            rule.x_range(),
            rule.center().y,
            Stroke::new(1.0, palette.hairline()),
        );
    });
    ui.add_space(4.0);
}

pub(super) fn activity_empty(ui: &mut Ui, palette: &Palette, icon: Icon, title: &str) {
    ui.add_space(28.0);
    let (rect, _) = ui.allocate_exact_size(vec2(48.0, 48.0), Sense::hover());
    ui.painter().rect_filled(
        rect,
        palette.corner(Tier::Panel),
        palette.accent.gamma_multiply(0.12),
    );
    icons::draw_icon(ui.painter(), rect.shrink(12.0), icon, palette.accent_ink());
    ui.add_space(6.0);
    ui.label(RichText::new(title).size(14.5).color(palette.text));
}

#[derive(Clone, Copy, PartialEq, Default)]
enum HistoryRange {
    #[default]
    All,
    Today,
    Yesterday,
    Week,
}

impl HistoryRange {
    fn shows(self, bucket: crate::library::Bucket) -> bool {
        use crate::library::Bucket;
        match self {
            Self::All => true,
            Self::Today => bucket == Bucket::Today,
            Self::Yesterday => bucket == Bucket::Yesterday,
            // The library puts today and yesterday in their own buckets.
            Self::Week => matches!(bucket, Bucket::Today | Bucket::Yesterday | Bucket::ThisWeek),
        }
    }

    fn count(self, groups: &[(crate::library::Bucket, Vec<usize>)]) -> usize {
        groups
            .iter()
            .filter(|(bucket, _)| self.shows(*bucket))
            .map(|(_, rows)| rows.len())
            .sum()
    }
}

fn history_range(ui: &Ui) -> HistoryRange {
    ui.ctx()
        .data(|data| data.get_temp(Id::unique("history_range")))
        .unwrap_or_default()
}

fn set_history_range(ui: &Ui, range: HistoryRange) {
    ui.ctx()
        .data_mut(|data| data.insert_temp(Id::unique("history_range"), range));
    ui.ctx().request_repaint();
}

/// Count only matches for the current search. The shortcuts below stay in
/// visit order across searches so the same site never moves under the mouse.
pub(crate) fn history_overview(ui: &mut Ui, chrome: &mut ChromeContext) {
    if chrome.library.history.is_empty() {
        return;
    }
    let palette = &chrome.palette;
    let groups = chrome
        .library
        .browse(&chrome.browser.history_query, crate::app::now());
    let selected = history_range(ui);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
        for (range, label) in [
            (HistoryRange::All, tr("downloads-filter-all")),
            (HistoryRange::Today, tr("history-today")),
            (HistoryRange::Yesterday, tr("history-yesterday")),
            (HistoryRange::Week, tr("history-stat-week")),
        ] {
            if activity_filter(ui, palette, label, range.count(&groups), selected == range)
                .clicked()
            {
                set_history_range(ui, range);
            }
        }
    });
    let sites = chrome.library.top_sites(usize::MAX);
    if !sites.is_empty() {
        ui.add_space(6.0);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
            let heading = format!(
                "{} · {} {}",
                tr("history-most-visited"),
                sites.len(),
                tr("history-sites")
            );
            ui.label(RichText::new(heading).size(12.0).color(palette.text_muted));
            for site in sites.iter().take(8) {
                let chosen = chrome.browser.history_query == site.host;
                let shortcut = activity_filter(ui, palette, &site.host, site.visits, chosen);
                if !chosen && !shortcut.has_focus() {
                    ui.painter().rect_stroke(
                        shortcut.rect,
                        palette.corner(Tier::Row),
                        Stroke::new(1.0, palette.hairline()),
                        StrokeKind::Inside,
                    );
                }
                if shortcut.clicked() {
                    chrome.browser.history_query = if chosen {
                        String::new()
                    } else {
                        site.host.clone()
                    };
                    ui.ctx().request_repaint();
                }
            }
        });
    }
    ui.add_space(15.0);
}

/// The history itself, by day, filtered by both the date range and search.
pub(crate) fn history_list(ui: &mut Ui, chrome: &mut ChromeContext, actions: &mut Vec<UiAction>) {
    const ROW: f32 = 52.0;
    // Keep a few rows outside the viewport so Tab can reach the next link.
    const MARGIN: usize = 3;
    let palette = &chrome.palette;
    let now = crate::app::now();
    let groups = chrome.library.browse(&chrome.browser.history_query, now);
    let range = history_range(ui);
    if range.count(&groups) == 0 {
        ui.vertical_centered(|ui| {
            if chrome.library.history.is_empty() {
                activity_empty(ui, palette, Icon::History, tr("newtab-nothing-visited-yet"));
            } else {
                activity_empty(
                    ui,
                    palette,
                    Icon::Search,
                    tr("chrome-no-pages-match-that-search"),
                );
                ui.add_space(6.0);
                if crate::widgets::Controls::press(ui, tr("menu-show-all")).clicked() {
                    chrome.browser.history_query.clear();
                    set_history_range(ui, HistoryRange::All);
                }
            }
        });
        return;
    }
    let origin = ui.max_rect().top();
    let this_year = crate::library::local_time(now).year();
    for (bucket, rows) in groups.iter().filter(|(bucket, _)| range.shows(*bucket)) {
        activity_heading(ui, palette, bucket.label(), rows.len());
        // A full history has twenty thousand visits. Only lay out those in sight.
        let step = ROW + 2.0;
        let height = rows.len() as f32 * step;
        let (_, list) = ui.allocate_space(vec2(ui.available_width(), height));
        for at in rows_in_sight(list.top(), ui.clip_rect(), step, rows.len(), MARGIN) {
            let index = rows[at];
            let visit = &chrome.library.history[index];
            let row = Rect::from_min_size(
                pos2(list.left(), list.top() + at as f32 * step),
                vec2(list.width(), ROW),
            );
            let place = Id::unique(("history_place", visit.at, visit.url.as_str()));
            let offset = motion::slide(
                ui.ctx(),
                place,
                row.top() - origin,
                palette.material.animation,
            );
            // Bound motion on broad searches. Rows should never fly through
            // another heading when they move from much further down the list.
            let row = row.translate(vec2(0.0, offset.clamp(-10.0, 10.0)));
            let title = if visit.title.is_empty() {
                visit.url.as_str()
            } else {
                visit.title.as_str()
            };
            let link = ui.interact(
                row.with_max_x(row.right() - 64.0),
                place.with(("visit", index)),
                Sense::click(),
            );
            link.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Link, true, title));
            let action = |offset, key, label: &str| {
                let rect = Rect::from_center_size(
                    pos2(row.right() - offset, row.center().y),
                    vec2(28.0, 28.0),
                );
                let button = ui.interact(rect, place.with((key, index)), Sense::click());
                button.widget_info(|| {
                    egui::WidgetInfo::labeled(
                        egui::Role::Button,
                        true,
                        format!("{label} · {title}"),
                    )
                });
                button
            };
            let copy = action(48.0, "copy", tr("menu-copy"));
            let remove = action(18.0, "forget", tr("chrome-remove-from-list"));
            if link.gained_focus() || copy.gained_focus() || remove.gained_focus() {
                link.scroll_to_me(None);
            }
            if remove.clicked() {
                actions.push(UiAction::ForgetVisit(index));
            } else if copy.clicked() {
                ui.ctx().copy_text(visit.url.clone());
            } else if link.clicked() {
                actions.push(UiAction::Navigate(visit.url.clone()));
            }

            let hovered = ui.rect_contains_pointer(row);
            let hover = glass::ease_out(ui.ctx().animate_bool_with_time(
                link.id.with("hover"),
                hovered,
                palette.material.animation,
            ));
            if link.is_pointer_button_down_on() {
                ui.painter()
                    .rect_filled(row, palette.corner(Tier::Row), palette.active);
            } else if hover > 0.0 {
                ui.painter().rect_filled(
                    row,
                    palette.corner(Tier::Row),
                    palette.surface_hover.gamma_multiply(hover),
                );
            }
            if link.has_focus() {
                icons::paint_focus(ui, palette, row, Tier::Row);
            }

            let roomy = row.width() >= 460.0;
            let when = visit_time(*bucket, &visit.local_time(), this_year, roomy);
            let gutter = if !roomy {
                0.0
            } else if matches!(
                bucket,
                crate::library::Bucket::Today | crate::library::Bucket::Yesterday
            ) {
                58.0
            } else {
                124.0
            };
            if roomy {
                let time = row
                    .with_min_x(row.left() + 10.0)
                    .with_max_x(row.left() + gutter);
                crate::overlay_glass::row_label(
                    ui,
                    time,
                    &when,
                    FontId::proportional(12.0),
                    palette.text_muted,
                );
            }
            let badge = Rect::from_center_size(
                pos2(row.left() + gutter + 24.0, row.center().y),
                vec2(32.0, 32.0),
            );
            // Connect only visits within the same group.
            if at + 1 < rows.len() {
                ui.painter().vline(
                    badge.center().x,
                    badge.bottom() + 3.0..=badge.top() + step - 3.0,
                    Stroke::new(1.0, palette.hairline()),
                );
            }
            ui.painter().rect_filled(
                badge,
                palette.corner(Tier::Row),
                palette.accent.gamma_multiply(0.11),
            );
            if !chrome.settings.show_tab_favicons
                || !paint_site_icon(ui, chrome.saved_favicons, &visit.url, badge.shrink(8.0))
            {
                ui.painter().text(
                    badge.center(),
                    Align2::CENTER_CENTER,
                    initial(&visit.title, &visit.url),
                    FontId::proportional(14.5),
                    palette.accent_ink(),
                );
            }
            let labels = row
                .with_min_x(badge.right() + 11.0)
                .with_max_x(row.right() - 68.0);
            crate::overlay_glass::row_label(
                ui,
                labels.translate(vec2(0.0, -9.0)),
                title,
                FontId::proportional(14.0),
                palette.text,
            );
            let detail = if roomy {
                std::borrow::Cow::Borrowed(visit.url.as_str())
            } else {
                std::borrow::Cow::Owned(format!("{when} · {}", visit.url))
            };
            crate::overlay_glass::row_label(
                ui,
                labels.translate(vec2(0.0, 9.0)),
                &detail,
                FontId::proportional(12.0),
                palette.text_muted,
            );
            if hovered || link.has_focus() || copy.has_focus() || remove.has_focus() {
                icons::paint_icon_button(ui, &copy, Icon::Copy, 15.0, palette);
                icons::paint_icon_button(ui, &remove, Icon::Close, 13.0, palette);
            }
            if copy.hovered() {
                crate::overlay_glass::tooltip(
                    copy,
                    palette,
                    format!("{} · {}", tr("menu-copy"), ellipsize(&visit.url, 72)),
                );
            } else if remove.hovered() {
                crate::overlay_glass::tooltip(remove, palette, tr("chrome-remove-from-list"));
            } else if link.hovered() {
                link.on_hover_cursor(CursorIcon::PointingHand)
                    .on_hover_text(visit.url.as_str());
            }
        }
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
    fn date_filters_count_matching_visits_including_today_and_yesterday() {
        let now = 1_700_000_000;
        let mut library = crate::library::Library::default();
        for (page, days) in [("older", 40), ("early", 3), ("yesterday", 1), ("today", 0)] {
            library.record(
                &format!("https://test.example/{page}"),
                page,
                now - days * 86_400,
            );
        }
        let groups = library.browse("", now);
        assert_eq!(HistoryRange::All.count(&groups), 4);
        assert_eq!(HistoryRange::Week.count(&groups), 3);
        assert_eq!(HistoryRange::Today.count(&groups), 1);
        assert_eq!(HistoryRange::Yesterday.count(&groups), 1);
        let matching = library.browse("DAY", now);
        assert_eq!(HistoryRange::Week.count(&matching), 2);
        let older = library.browse("older", now);
        assert_eq!(HistoryRange::Week.count(&older), 0);
        assert_eq!(HistoryRange::All.count(&older), 1);
    }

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
