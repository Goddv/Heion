//! What every page of Heion's own is made of: its heading, its search field
//! and the rows of its cards.

use super::*;
use egui::epaint::text::VariationCoords;
use egui::text::{CCursor, CCursorRange, LayoutJob};

/// Text in the window's own face at a weight, where the face has weights.
/// `strong()` changes the ink alone.
pub(in crate::ui) fn weighted(text: &str, size: f32, weight: f32, ink: egui::Color32) -> LayoutJob {
    let mut job = crate::newtab_hero::set_thin(text, size, weight, ink);
    for section in &mut job.sections {
        section.format.coords = VariationCoords::new([(b"wght", weight), (b"opsz", size)]);
    }
    job
}

/// An icon on a small pane of the accent, which stands for a page or for
/// what a card is about.
pub(in crate::ui) fn icon_tile(painter: &egui::Painter, rect: Rect, icon: Icon, palette: &Palette) {
    let radius = palette.rounding(Tier::Card, rect);
    painter.rect(
        rect,
        radius,
        palette.accent.gamma_multiply(0.15),
        Stroke::new(1.0, palette.accent.gamma_multiply(0.22)),
        StrokeKind::Inside,
    );
    let glyph = Rect::from_center_size(rect.center(), rect.size() * 0.48);
    icons::draw_icon(painter, glyph, icon, palette.accent_ink());
}

/// The top of a built-in page: its title, a line on what is in it, and
/// whatever `trailing` adds on the right.
pub(in crate::ui) fn page_heading(
    ui: &mut Ui,
    palette: &Palette,
    title: &str,
    description: Option<&str>,
    trailing: impl FnOnce(&mut Ui),
) {
    heading(ui, palette, None, title, description, trailing);
}

/// The same with the page's icon before it.
pub(in crate::ui) fn page_heading_icon(
    ui: &mut Ui,
    palette: &Palette,
    icon: Icon,
    title: &str,
    description: Option<&str>,
    trailing: impl FnOnce(&mut Ui),
) {
    heading(ui, palette, Some(icon), title, description, trailing);
}

fn heading(
    ui: &mut Ui,
    palette: &Palette,
    icon: Option<Icon>,
    title: &str,
    description: Option<&str>,
    trailing: impl FnOnce(&mut Ui),
) {
    let roomy = ui.available_width() >= 460.0;
    let size = if roomy { 29.0 } else { 24.0 };
    ui.allocate_ui_with_layout(
        vec2(ui.available_width(), size + 9.0),
        egui::Layout::right_to_left(egui::Align::Min),
        |ui| {
            trailing(ui);
            ui.add_space(12.0);
            ui.with_layout(egui::Layout::left_to_right(egui::Align::Min), |ui| {
                if let Some(icon) = icon.filter(|_| roomy) {
                    let (tile, _) = ui.allocate_exact_size(vec2(50.0, 50.0), Sense::hover());
                    icon_tile(
                        ui.painter(),
                        tile.shrink(1.0).translate(vec2(0.0, 2.0)),
                        icon,
                        palette,
                    );
                    ui.add_space(8.0);
                }
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 3.0;
                    ui.label(weighted(title, size, 640.0, palette.text));
                    if let Some(description) = description {
                        ui.label(
                            RichText::new(description)
                                .size(14.0)
                                .color(palette.text_muted),
                        );
                    }
                });
            });
        },
    );
    ui.add_space(16.0);
}

pub(in crate::ui) fn builtin_search(
    ui: &mut Ui,
    palette: &Palette,
    id: &str,
    query: &mut String,
    label: &str,
) {
    let (field, _) = ui.allocate_exact_size(vec2(ui.available_width(), 38.0), Sense::hover());
    let surface = crate::overlay_glass::Surface::begin(ui);
    let role = crate::overlay_glass::Role::Field;
    let over = ui.rect_contains_pointer(field);
    let hover = ui.ctx().animate_bool_with_time(
        ui.scope_id().with((id, "hover")),
        over,
        palette.material.animation.min(0.12),
    );
    let fill = palette
        .field_fill()
        .blend(palette.text.gamma_multiply(0.03 * hover));
    ui.painter().rect(
        field,
        role.radius(),
        fill.gamma_multiply(if surface.is_native() { 0.60 } else { 1.0 }),
        Stroke::new(1.0, palette.hairline()),
        StrokeKind::Inside,
    );
    // The way here from the keyboard, where it leaves the words their room.
    let keys = if cfg!(target_os = "macos") {
        "⌘F"
    } else {
        "Ctrl+F"
    };
    let font = FontId::proportional(13.5);
    let words = ui
        .painter()
        .layout_no_wrap(label.to_owned(), font.clone(), palette.text_muted)
        .size()
        .x;
    let hint = query.is_empty() && field.width() - words > 104.0;
    let area = field
        .with_min_x(field.left() + 37.0)
        .with_max_x(field.right() - if hint { 56.0 } else { 34.0 });
    let mut entry = ui.new_child(egui::UiBuilder::new().id_salt(id).max_rect(area));
    entry.style_mut().visuals.weak_text_color = Some(palette.text_muted);
    let search = entry.put(
        area,
        TextEdit::singleline(query)
            .font(font)
            .text_color(palette.text)
            .hint_text(label)
            .frame(Frame::NONE)
            .margin(Margin::ZERO)
            .min_size(area.size())
            .align(Align2::LEFT_CENTER)
            .desired_width(area.width()),
    );
    search.widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, label));
    let asked = crate::find::page_search_asked(ui.ctx());
    if asked {
        search.request_focus();
        let mut state = TextEdit::load_state(ui.ctx(), search.id).unwrap_or_default();
        let all = CCursorRange::two(CCursor::new(0), CCursor::new(query.chars().count()));
        state.cursor.set_char_range(Some(all));
        state.store(ui.ctx(), search.id);
    } else if over && !search.hovered() && ui.input(|input| input.pointer.primary_pressed()) {
        // The icon and the edge of the field are the field too.
        search.request_focus();
    }
    let focused = search.has_focus();
    if focused && entry.input(|input| input.key_pressed(Key::Escape)) {
        query.clear();
    }
    icons::draw_icon(
        ui.painter(),
        Rect::from_center_size(
            pos2(field.left() + 20.0, field.center().y),
            vec2(16.0, 16.0),
        ),
        Icon::Search,
        if focused {
            palette.accent_ink()
        } else {
            theme::mix(palette.text_muted, palette.text, hover)
        },
    );
    crate::widgets::outline_field(ui, &search, field);
    if !query.is_empty() {
        let rect = Rect::from_center_size(
            pos2(field.right() - 19.0, field.center().y),
            vec2(24.0, 24.0),
        );
        let clear = ui.interact(rect, entry.scope_id().with("clear"), Sense::click());
        icons::paint_icon_button(ui, &clear, Icon::Close, 12.0, palette);
        if crate::overlay_glass::tooltip(clear, palette, tr("settings-clear-search")).clicked() {
            query.clear();
            search.request_focus();
        }
    } else if hint && !focused {
        afterglow::shortcut(ui, field.shrink2(vec2(9.0, 0.0)), palette, keys);
    }
    surface.unlit().finish(ui, field, role);
}

/// A hairline between two rows of a card. Nothing is drawn above the first
/// row, so a card never opens on a line.
pub(in crate::ui) fn row_divider(ui: &mut Ui, palette: &Palette) {
    if ui.min_rect().height() <= 0.5 {
        return;
    }
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
    ui.painter().hline(
        rect.x_range(),
        rect.center().y,
        Stroke::new(1.0, palette.border.gamma_multiply(0.75)),
    );
}

/// Draw a row on the light it stands in: the pointer's, or the accent's
/// while the row answers a search.
pub(super) fn on_row<R>(
    ui: &mut Ui,
    palette: &Palette,
    title: &str,
    description: Option<&str>,
    add: impl FnOnce(&mut Ui) -> R,
) -> R {
    row_divider(ui, palette);
    let under = ui.painter().add(Shape::Noop);
    let top = ui.cursor().top();
    let added = add(ui);
    let room = ui.max_rect();
    let row = Rect::from_min_max(
        pos2(room.left(), top),
        pos2(room.right(), ui.min_rect().bottom()),
    )
    .expand2(vec2(9.0, 1.0));
    let hover = ui.ctx().animate_bool_with_time(
        ui.scope_id().with(("row", title)),
        ui.rect_contains_pointer(row),
        palette.material.animation.min(0.12),
    );
    let found = answers_search(ui.ctx(), title, description);
    if found || hover > 0.0 {
        let light = palette.text.gamma_multiply(0.04 * hover);
        let fill = if found {
            palette.accent.gamma_multiply(0.15).blend(light)
        } else {
            light
        };
        ui.painter().set(
            under,
            Shape::rect_filled(row, palette.corner(Tier::Row), fill),
        );
    }
    added
}

/// One row of a card: its name and, under that, what it does, with the
/// control on the right, or below them where they leave it no room.
pub(in crate::ui) fn setting_row(
    ui: &mut Ui,
    palette: &Palette,
    title: &str,
    description: Option<&str>,
    control: impl FnOnce(&mut Ui),
) {
    /// The least a title and its description are read well in.
    const WORDS: f32 = 190.0;
    let description = description.filter(|text| !text.is_empty());
    on_row(ui, palette, title, description, |ui| {
        let words = |ui: &mut Ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            ui.label(RichText::new(title).size(14.0).color(palette.text));
            if let Some(description) = description {
                ui.label(
                    RichText::new(description)
                        .size(12.5)
                        .color(palette.text_muted),
                );
            }
        };
        // How wide a control is comes out only once it has been drawn, so
        // where it goes is settled by the last time it was.
        let id = ui.scope_id().with(("control", title));
        let room = ui.available_width();
        let took: f32 = ui.ctx().data(|data| data.get_temp(id)).unwrap_or_default();
        ui.add_space(5.0);
        if took > 0.0 && room - took < WORDS {
            ui.vertical(words);
            ui.add_space(4.0);
            ui.horizontal_wrapped(control);
        } else {
            // Sized to one control's height, so the controls centre on the
            // row and not on whatever is left of the page below it.
            ui.allocate_ui_with_layout(
                vec2(room, 30.0),
                egui::Layout::right_to_left(egui::Align::Center),
                |ui| {
                    control(ui);
                    let took = room - ui.available_width();
                    ui.ctx().data_mut(|data| data.insert_temp(id, took));
                    ui.add_space(12.0);
                    // A lone title centres on the control; a title with a
                    // line under it sits at the top, the pair centred as one
                    // block.
                    let layout = if description.is_some() {
                        egui::Layout::top_down(egui::Align::Min)
                    } else {
                        egui::Layout::left_to_right(egui::Align::Center)
                    };
                    ui.with_layout(layout, words);
                },
            );
        }
        ui.add_space(5.0);
    });
}
