//! A live illustration, drawn in the setup step's own layer. Nothing in
//! the miniature takes focus or starts another scene clock.
use egui::StrokeKind;

use super::super::afterglow;
use super::*;
use crate::overlay_glass::row_label;

pub(super) fn browser(ui: &mut Ui, chrome: &ChromeContext, view: &View, height: f32) {
    let height = height.min(ui.available_width() / 3.1).clamp(110.0, 175.0);
    let width = ui.available_width().min(520.0).min(height * 3.1);
    let (window, _) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
    if width < 160.0 || !ui.is_rect_visible(window) {
        return;
    }

    let painter = ui.painter();
    let k = height / 160.0;
    let mut p = chrome.palette;
    p.accent = view.colour;
    let radius = super::sketch_radius(&p, SKETCH * k).round() as u8;
    let rim = Stroke::new(1.0, p.text.gamma_multiply(0.20));
    painter.add(glass::shadow(
        window.translate(vec2(0.0, 3.0 * k)),
        f32::from(radius),
        p.shadow,
        14.0 * k,
        glass::Inner::Under,
    ));
    painter.rect_filled(window, radius, p.bg);
    afterglow::chrome(painter, &p, window, radius, 1.0);

    let inset = (5.0 * k).round();
    let mut page = window.shrink(inset);
    let name = space_called(chrome);
    if chrome.settings.layout.is_sidebar() {
        let rail = window.with_max_x(window.left() + (width * 0.27).max(86.0));
        sidebar(ui, rail, &p, name);
        page.min.x = rail.right();
    } else {
        page.min.y = window.top() + 26.0 * k;
        let title = Rect::from_min_max(window.min, window.right_top() + vec2(0.0, 26.0 * k))
            .shrink2(vec2(52.0 * k, 0.0));
        afterglow::marker(ui, title.left_center(), view.colour, &p);
        row_label(
            ui,
            title.with_min_x(title.left() + 12.0),
            name,
            FontId::proportional(11.0),
            p.text,
        );
    }
    let lights = window.min + vec2(14.0, 13.0) * k;
    for (i, colour) in [
        Color32::from_rgb(255, 95, 87),
        Color32::from_rgb(254, 188, 46),
        Color32::from_rgb(40, 200, 64),
    ]
    .into_iter()
    .enumerate()
    {
        painter.circle_filled(lights + vec2(i as f32 * 10.0 * k, 0.0), 3.1 * k, colour);
    }

    let corners = CornerRadius::same(radius.saturating_sub(inset as u8));
    let photo = chrome.wallpaper.photo();
    let background = match chrome.settings.new_tab_background {
        NewTabBackground::CustomImage if photo.is_none() => NewTabBackground::Grid,
        chosen => chosen,
    };
    let mut page_palette = view.palette;
    // The CPU scene thumbnail is cached by accent. Regenerate it once per
    // choice, without rebuilding it at every step of the chrome's fade.
    page_palette.accent = chosen_colour(chrome);
    newtab::paint_thumbnail(
        painter,
        page,
        corners,
        &page_palette,
        background,
        photo.as_ref(),
    );
    if background.pictured(false) {
        painter.rect_filled(page, corners, Color32::from_black_alpha(96));
    }
    start_page(
        ui,
        page,
        &page_palette,
        background,
        chrome.settings.search_engine,
    );
    painter.rect_stroke(page, corners, rim, StrokeKind::Inside);
    painter.rect_stroke(window, radius, rim, StrokeKind::Inside);
}

fn sidebar(ui: &Ui, rail: Rect, p: &Palette, name: &str) {
    let painter = ui.painter();
    let k = rail.height() / 160.0;
    let at = |x, y| rail.min + vec2(x, y) * k;
    let icon = |centre, glyph| {
        let size = Vec2::splat((14.0 * k).max(11.0));
        icons::draw_icon(
            painter,
            Rect::from_center_size(centre, size),
            glyph,
            p.text_muted,
        );
    };
    icon(rail.right_top() + vec2(-16.0, 13.0) * k, Icon::Sidebar);
    let row = |y| {
        Rect::from_center_size(
            pos2(rail.center().x, at(0.0, y).y),
            vec2(rail.width() - 12.0 * k, 26.0 * k),
        )
    };
    let label = |row: Rect, text, ink| {
        let slot = row
            .with_min_x(row.left() + (28.0 * k).max(23.0))
            .with_max_x(row.right() - 4.0);
        row_label(
            ui,
            slot,
            text,
            FontId::proportional((11.5 * k).max(9.5)),
            ink,
        );
    };
    afterglow::marker(ui, at(21.0, 41.0), p.accent, p);
    label(row(41.0), name, p.text);
    afterglow::selection(ui, row(72.0), p, k.min(1.0));
    icon(at(21.0, 72.0), Icon::Apps);
    label(row(72.0), tr("common-new-tab"), p.text);
    icon(at(21.0, 99.0), Icon::Gear);
    label(row(99.0), tr("common-settings"), p.text_muted);
    let dock = row(139.0);
    painter.rect_filled(dock, p.corner(Tier::Pill), p.text.gamma_multiply(0.065));
    for (i, glyph) in [Icon::History, Icon::Download, Icon::Plus]
        .into_iter()
        .enumerate()
    {
        icon(dock.lerp_inside(vec2((i as f32 + 0.5) / 3.0, 0.5)), glyph);
    }
}

fn start_page(
    ui: &Ui,
    page: Rect,
    p: &Palette,
    background: NewTabBackground,
    engine: SearchEngine,
) {
    let painter = ui.painter();
    let ink = if background == NewTabBackground::Fjord {
        hero::sky_ink(if p.dark { 0.0 } else { 1.0 })
    } else {
        hero::bare_ink(p, background.pictured(p.dark))
    };
    let now = jiff::ZonedDateTime::now();
    let time = hero::thin(
        painter,
        &now.strftime("%H:%M").to_string(),
        page.height() * 0.26,
        270.0,
        ink,
    );
    let top = page.lerp_inside(vec2(0.5, 0.30)) - time.size() * 0.5;
    painter.galley(top, time, ink);

    let field = Rect::from_center_size(
        page.lerp_inside(vec2(0.5, 0.59)),
        vec2(
            (page.width() * 0.62).max(110.0).min(page.width() - 10.0),
            (page.height() * 0.17).max(19.0),
        ),
    );
    let alpha = if p.translucency.is_translucent() {
        0.82
    } else {
        1.0
    };
    painter.rect(
        field,
        p.corner(Tier::Hero),
        p.surface.gamma_multiply(alpha),
        Stroke::new(1.0, p.text.gamma_multiply(0.28)),
        StrokeKind::Inside,
    );
    let side = field.height() * 0.56;
    let mark = Rect::from_center_size(field.left_center() + vec2(side, 0.0), Vec2::splat(side));
    engines::paint(painter, mark, engine, 1.0);
    let label = field
        .with_min_x(mark.right() + 6.0)
        .with_max_x(field.right() - 24.0);
    row_label(
        ui,
        label,
        engine.label(),
        FontId::proportional((side * 0.78).max(9.5)),
        p.text,
    );
    icons::draw_icon(
        painter,
        Rect::from_center_size(field.right_center() - vec2(side, 0.0), Vec2::splat(side)),
        Icon::Search,
        p.text_muted,
    );
}
