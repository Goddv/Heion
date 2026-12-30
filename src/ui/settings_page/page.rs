//! What every page of Heion's own is made of: its heading, its search field
//! and the rows of its cards.

use super::*;
use egui::epaint::text::VariationCoords;
use egui::text::{CCursor, CCursorRange, LayoutJob};

/// Text in the window's own face at a weight, where the face has weights.
/// `strong()` changes the ink alone. Only a title is cut for its size: small
/// text keeps the cut, and so the spacing, of the text around it.
pub(in crate::ui) fn weighted(text: &str, size: f32, weight: f32, ink: egui::Color32) -> LayoutJob {
    let mut job = crate::newtab_hero::set_thin(text, size, weight, ink);
    for section in &mut job.sections {
        section.format.coords = if size >= 24.0 {
            VariationCoords::new([(b"wght", weight), (b"opsz", size)])
        } else {
            VariationCoords::new([(b"wght", weight)])
        };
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
    let fill = palette.bg.blend(palette.accent.gamma_multiply(0.15));
    icons::draw_icon(
        painter,
        glyph,
        icon,
        theme::contrasting_ink(fill, palette.accent_ink(), 3.0),
    );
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

/// How a page scrolls to something that was asked for.
pub(super) fn travel(palette: &Palette) -> egui::style::ScrollAnimation {
    if palette.material.animation > 0.0 {
        egui::style::ScrollAnimation::duration(0.28)
    } else {
        egui::style::ScrollAnimation::none()
    }
}

/// Whether a search field is the first of its page, which is the one that
/// Command-F goes to.
fn first_search(ctx: &egui::Context, field: Id) -> bool {
    let pass = ctx.cumulative_pass_nr();
    ctx.data_mut(|data| {
        let id = Id::unique("page_search_first");
        let first = data.get_temp_mut_or_insert_with(id, || (pass, field));
        if first.0 != pass {
            *first = (pass, field);
        }
        first.1 == field
    })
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
    let first = first_search(ui.ctx(), ui.scope_id().with(id));
    let hint = first && query.is_empty() && field.width() - words > 104.0;
    let area = field
        .with_min_x(field.left() + 37.0)
        .with_max_x(field.right() - if hint { 56.0 } else { 34.0 });
    let mut entry = ui.new_child(egui::UiBuilder::new().id_salt(id).max_rect(area));
    entry.style_mut().visuals.weak_text_color = Some(palette.text_muted);
    // TextEdit consumes input while it is drawn. A paste or keystroke can
    // arrive in the same frame as the shortcut that focused this field.
    let editor = entry.scope_id().with("search");
    let asked = first && crate::find::page_search_asked(ui.ctx());
    if asked {
        ui.memory_mut(|memory| memory.request_focus(editor));
        let mut state = TextEdit::load_state(ui.ctx(), editor).unwrap_or_default();
        let all = CCursorRange::two(CCursor::new(0), CCursor::new(query.chars().count()));
        state.cursor.set_char_range(Some(all));
        state.store(ui.ctx(), editor);
    }
    if id == "settings_search" && !query.trim().is_empty() && ui.memory(|m| m.has_focus(editor)) {
        let pressed = ui.input_mut(|input| {
            if input
                .events
                .iter()
                .any(|e| matches!(e, egui::Event::Ime(_)))
            {
                return None;
            }
            [Key::ArrowDown, Key::ArrowUp, Key::Enter]
                .into_iter()
                .find(|&k| input.consume_key(egui::Modifiers::NONE, k))
        });
        if let Some(key) = pressed {
            // egui queues spatial navigation before the editor sees the key.
            // Keep focus in the search box even on its first focused frame.
            if matches!(key, Key::ArrowUp | Key::ArrowDown) {
                ui.memory_mut(|m| m.move_focus(egui::FocusDirection::None));
            }
            ui.ctx().data_mut(|d| d.insert_temp(result_key_id(), key));
        }
    }
    let search = entry.put(
        area,
        TextEdit::singleline(query)
            .id(editor)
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
    if asked {
        // It may be far above what a long page is showing.
        ui.scroll_to_rect_animation(field.expand2(vec2(0.0, 24.0)), None, travel(palette));
    } else if over && !search.hovered() && ui.input(|input| input.pointer.primary_pressed()) {
        // The icon and the edge of the field are the field too.
        search.request_focus();
    }
    // By now Escape has taken the keyboard from the field. It clears the words
    // first, and leaves the field only once there are none.
    let escaped = search.lost_focus() && ui.input(|input| input.key_pressed(Key::Escape));
    if escaped && !query.is_empty() {
        query.clear();
        search.request_focus();
    }
    let focused = search.has_focus();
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
        let name = tr("settings-clear-search");
        clear.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name));
        icons::paint_icon_button(ui, &clear, Icon::Close, 12.0, palette);
        if crate::overlay_glass::tooltip(clear, palette, name).clicked() {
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
    _description: Option<&str>,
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
    let found = ui
        .ctx()
        .data(|d| d.get_temp::<&'static str>(jump_id()))
        .is_some_and(|key| tr(key) == title);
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
    let nothing = (Vec2::ZERO, |_: &mut Ui| {});
    row(ui, palette, nothing, (title, 14.0), description, control);
}

/// The same led by a picture of what the row is about: how much room that
/// takes, and what draws it.
pub(super) fn led_row(
    ui: &mut Ui,
    palette: &Palette,
    picture: (Vec2, impl FnOnce(&mut Ui)),
    title: &str,
    description: Option<&str>,
    control: impl FnOnce(&mut Ui),
) {
    row(ui, palette, picture, (title, 14.0), description, control);
}

/// The same for the one thing a card is about, whose name is set larger.
pub(in crate::ui) fn headline_row(
    ui: &mut Ui,
    palette: &Palette,
    picture: (Vec2, impl FnOnce(&mut Ui)),
    title: &str,
    description: Option<&str>,
    control: impl FnOnce(&mut Ui),
) {
    row(ui, palette, picture, (title, 18.0), description, control);
}

fn row(
    ui: &mut Ui,
    palette: &Palette,
    (picture, lead): (Vec2, impl FnOnce(&mut Ui)),
    (title, size): (&str, f32),
    description: Option<&str>,
    control: impl FnOnce(&mut Ui),
) {
    /// The least a longer title or description is read well in.
    const WORDS: f32 = 190.0;
    const GAP: f32 = 12.0;
    let description = description.filter(|text| !text.is_empty());
    let before = if picture.x > 0.0 {
        picture.x + GAP
    } else {
        0.0
    };
    // The words as they come out `width` wide, and how high that makes them.
    let set = |ui: &Ui, width: f32| {
        let lay = |text: &str, size: f32, weight: f32, ink: egui::Color32| {
            let mut job = if weight > 400.0 {
                weighted(text, size, weight, ink)
            } else {
                LayoutJob::simple(text.to_owned(), FontId::proportional(size), ink, 0.0)
            };
            job.wrap.max_width = width.max(1.0);
            ui.painter().layout_job(job)
        };
        let weight = if size > 14.0 { 620.0 } else { 400.0 };
        let title = lay(title, size, weight, palette.text);
        let detail = description.map(|text| lay(text, 12.5, 400.0, palette.text_muted));
        let high = title.size().y + detail.as_ref().map_or(0.0, |detail| detail.size().y + 2.0);
        (title, detail, high)
    };
    // The picture and the words, each centred on a row this high.
    let words = |ui: &mut Ui, height: f32| {
        ui.spacing_mut().item_spacing.x = 0.0;
        if before > 0.0 {
            ui.vertical(|ui| {
                ui.add_space(((height - picture.y) * 0.5).max(0.0));
                lead(ui);
            });
            ui.add_space(GAP);
        }
        let (title, detail, high) = set(ui, ui.available_width());
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            ui.add_space(((height - high) * 0.5).max(0.0));
            ui.label(title);
            if let Some(detail) = detail {
                ui.label(detail);
            }
        });
    };
    on_row(ui, palette, title, description, |ui| {
        // How wide a control is comes out only once it has been drawn, so
        // where it goes is settled by the last time it was.
        let id = ui.scope_id().with(("control", title));
        let room = ui.available_width();
        let took: f32 = ui.ctx().data(|data| data.get_temp(id)).unwrap_or_default();
        let (name, detail, _) = set(ui, f32::INFINITY);
        let long = detail.map_or(0.0, |detail| detail.size().x);
        let words_need = name.size().x.max(long).min(WORDS);
        ui.add_space(5.0);
        if took > 0.0 && room - before - took - GAP < words_need {
            let height = set(ui, room - before).2.max(picture.y);
            ui.horizontal_top(|ui| words(ui, height));
            ui.add_space(6.0);
            // On the right here too, where the rows around it have theirs.
            ui.allocate_ui_with_layout(
                vec2(room, 30.0),
                egui::Layout::right_to_left(egui::Align::Center).with_main_wrap(true),
                control,
            );
        } else {
            let beside = if took > 0.0 { took + GAP } else { 0.0 };
            let height = set(ui, room - before - beside).2.max(picture.y).max(30.0);
            ui.allocate_ui_with_layout(
                vec2(room, height),
                egui::Layout::right_to_left(egui::Align::Center),
                |ui| {
                    control(ui);
                    let took = room - ui.available_width();
                    ui.ctx().data_mut(|data| data.insert_temp(id, took));
                    if took > 0.0 {
                        ui.add_space(GAP);
                    }
                    ui.with_layout(egui::Layout::left_to_right(egui::Align::Min), |ui| {
                        words(ui, height);
                    });
                },
            );
        }
        ui.add_space(5.0);
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Event, Modifiers, RawInput};

    #[test]
    fn search_accepts_the_shortcut_and_replacement_in_one_frame() {
        let ctx = egui::Context::default();
        let palette = theme::resolve(
            ThemeMode::Dark,
            true,
            AccentColor::Blue,
            &theme::Appearance::default(),
        );
        let mut query = String::from("旧しい🌊");
        let mut secondary = String::from("other");
        for (replacement, expected) in [
            (Event::Text("p".into()), "p"),
            (Event::Paste("café".into()), "café"),
        ] {
            let input = RawInput {
                events: vec![
                    Event::Key {
                        key: Key::F,
                        physical_key: None,
                        pressed: true,
                        repeat: false,
                        modifiers: Modifiers::COMMAND,
                    },
                    replacement,
                ],
                ..Default::default()
            };
            let mut output = ctx.run_ui(input, |ui| {
                crate::find::route_page_search(ui.ctx(), Some(crate::state::TabId::from_raw(1)));
                builtin_search(ui, &palette, "main", &mut query, "Find");
                builtin_search(ui, &palette, "secondary", &mut secondary, "Other");
            });
            output.textures_delta.clear();
            assert_eq!(query, expected);
            assert_eq!(secondary, "other");
        }
    }
}
