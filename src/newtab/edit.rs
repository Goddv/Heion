//! Dashboard edit handles. Pointer and keyboard edits share the same grid
//! constraints and commit only a placement that fits.
use super::*;
use crate::widgets::arrow_steps;

fn move_handle_id(ui: &Ui, kind: Kind) -> Id {
    ui.scope_id().with(("move_widget", kind))
}

fn resize_handle_id(ui: &Ui, kind: Kind) -> Id {
    ui.scope_id().with(("resize_widget", kind))
}

pub(super) fn widget_options_id(ui: &Ui, kind: Kind) -> Id {
    move_handle_id(ui, kind).with("options")
}

pub(super) fn is_edit_handle(ui: &Ui, kind: Kind, active: Option<Id>) -> bool {
    active.is_some_and(|id| id == move_handle_id(ui, kind) || id == resize_handle_id(ui, kind))
}

#[derive(Clone, Copy)]
pub(super) struct CardEditControls {
    grip: Rect,
    remove: Rect,
    resize: Rect,
    pub(super) content: Rect,
    pub(super) symbol_only: bool,
}

pub(super) fn is_compact_card(rect: Rect, widget: Widget) -> bool {
    widget.span.h == 1 || rect.width() < 126.0 || rect.height() < 108.0
}

impl CardEditControls {
    pub(super) fn new(rect: Rect, compact: bool) -> Self {
        let hit = (rect.size().min_elem() * 0.5).clamp(16.0, 22.0);
        let half = hit / 2.0;
        let box_at = |x, y| Rect::from_center_size(pos2(x, y), vec2(hit, hit));
        if compact && rect.width() >= 112.0 {
            // On a pill the actions share its center line and the content
            // stops before the controls, clear of the rounded cap.
            let y = rect.center().y;
            let x = rect.right() - half - 9.0;
            let spacing = hit + 3.0;
            let grip = box_at(x - 2.0 * spacing, y);
            let content = rect.with_max_x(grip.left() - 2.0);
            return Self {
                grip,
                remove: box_at(x, y),
                resize: box_at(x - spacing, y),
                symbol_only: content.width() < 82.0,
                content,
            };
        }
        if compact {
            let top = rect.top() + half + 4.0;
            let bottom = rect.bottom() - half - 4.0;
            let x = rect.center().x;
            let offset = (half + 2.0).min(rect.width() / 4.0);
            return Self {
                grip: box_at(x - offset, top),
                remove: box_at(x + offset, top),
                resize: box_at(x + offset, bottom),
                content: box_at(x - offset, bottom),
                symbol_only: true,
            };
        }
        let right = rect.right() - half - 8.0;
        let top = rect.top() + 25.0;
        Self {
            grip: box_at(right - hit - 4.0, top),
            remove: box_at(right, top),
            resize: box_at(right, rect.bottom() - half - 8.0),
            content: rect,
            symbol_only: false,
        }
    }
}

pub(super) enum WidgetEdit {
    Commit(Vec<Widget>),
    Preview { widget: Widget, resizing: bool },
}

pub(super) fn edit_widget(
    ui: &Ui,
    palette: &Palette,
    grid: Metrics,
    placed: &[Widget],
    index: usize,
    controls: CardEditControls,
    fit: Option<crate::grid::Span>,
) -> Option<WidgetEdit> {
    let widget = placed[index];
    let rect = grid.rect(widget.cell, widget.span);
    let remove = tr("newtab-take-this-card-off");
    let glyph = (controls.remove.width() - 6.0).min(15.0);
    let draw = |rect: Rect, icon| {
        icons::draw_icon(
            ui.painter(),
            Rect::from_center_size(rect.center(), vec2(glyph, glyph)),
            icon,
            palette.text,
        );
    };
    let remove_response = button(
        ui,
        controls.remove,
        ("newtab_remove_widget", widget.kind),
        remove,
        palette,
    );
    draw(controls.remove, Icon::Close);
    if overlay_glass::tooltip(remove_response, palette, remove).clicked() {
        return Some(WidgetEdit::Commit(
            placed
                .iter()
                .copied()
                .filter(|other| other.kind != widget.kind)
                .collect(),
        ));
    }

    let move_label = tr("newtab-widget-options");
    let resize_label = tr("newtab-resize-widget");
    let drag = ui.interact(
        controls.grip,
        move_handle_id(ui, widget.kind),
        Sense::click_and_drag(),
    );
    drag.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, move_label));
    let corner = ui.interact(
        controls.resize,
        resize_handle_id(ui, widget.kind),
        Sense::drag(),
    );
    for response in [&drag, &corner] {
        if response.hovered() || response.is_pointer_button_down_on() || response.has_focus() {
            ui.painter().rect_filled(
                response.rect,
                palette.corner(Tier::Control),
                palette.surface_hover,
            );
        }
        if response.has_focus() {
            ui.painter().rect_stroke(
                response.rect,
                palette.corner(Tier::Control),
                Stroke::new(1.5, palette.text),
                StrokeKind::Inside,
            );
        }
    }
    draw(controls.grip, Icon::DragHandle);
    draw(controls.resize, Icon::Resize);
    corner.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, resize_label));
    let drag = drag.on_hover_cursor(CursorIcon::Grab);
    let corner = corner.on_hover_cursor(CursorIcon::ResizeNwSe);
    if !egui::Popup::is_id_open(ui.ctx(), widget_options_id(ui, widget.kind)) {
        overlay_glass::tooltip(drag.clone(), palette, tr("newtab-drag-widget"));
        overlay_glass::tooltip(corner.clone(), palette, resize_label);
    }

    let mut change = None;
    overlay_glass::popup(
        egui::Popup::menu(&drag).id(widget_options_id(ui, widget.kind)),
        ui.ctx(),
        |ui| {
            for (label, col, row) in [
                ("newtab-move-left", -1, 0),
                ("newtab-move-right", 1, 0),
                ("newtab-move-up", 0, -1),
                ("newtab-move-down", 0, 1),
            ] {
                let candidate = Widget {
                    cell: Cell::new(
                        widget.cell.col.saturating_add_signed(col),
                        widget.cell.row.saturating_add_signed(row),
                    ),
                    ..widget
                };
                let next = widgets::reposition(placed, index, candidate, grid.columns, grid.rows);
                if ui
                    .press_if(next.is_some(), egui::Button::new(tr(label)))
                    .clicked()
                {
                    change = next.map(WidgetEdit::Commit);
                    ui.close();
                }
            }
            ui.separator();
            if let Some(span) = fit {
                let span = span.fit(grid.columns - widget.cell.col, grid.rows - widget.cell.row);
                let candidate = Widget { span, ..widget };
                let next = widgets::reposition(placed, index, candidate, grid.columns, grid.rows);
                if ui
                    .add_enabled(
                        next.is_some(),
                        egui::Button::new(tr("newtab-widget-fit-content")),
                    )
                    .clicked()
                {
                    change = next.map(WidgetEdit::Commit);
                    ui.close();
                }
            }
            for (span, label) in widgets::SIZES {
                let candidate = Widget { span, ..widget };
                let next = widgets::reposition(placed, index, candidate, grid.columns, grid.rows);
                if ui
                    .add_enabled(
                        next.is_some(),
                        egui::Button::new(tr(label)).selected(span == widget.span),
                    )
                    .clicked()
                {
                    change = next.map(WidgetEdit::Commit);
                    ui.close();
                }
            }
        },
    );
    let stride = grid.cell + egui::Vec2::splat(grid.gap);
    for (response, resizing) in [(drag, false), (corner, true)] {
        let mut keyboard = false;
        let delta = if let Some(delta) = response.total_drag_delta() {
            ui.ctx()
                .data_mut(|data| data.insert_temp(response.id, delta));
            delta
        } else if response.drag_stopped() {
            ui.ctx()
                .data_mut(|data| data.remove_temp::<egui::Vec2>(response.id))
                .unwrap_or_default()
        } else if response.has_focus()
            && !egui::Popup::is_id_open(ui.ctx(), widget_options_id(ui, widget.kind))
        {
            let steps = arrow_steps(ui);
            if steps == egui::Vec2::ZERO {
                continue;
            }
            keyboard = true;
            steps * stride
        } else {
            continue;
        };
        let mut candidate = widget;
        if resizing {
            let steps = delta / stride;
            if steps.x.abs().max(steps.y.abs()) < 0.5 {
                continue;
            }
            let size = vec2(f32::from(widget.span.w), f32::from(widget.span.h)) + steps;
            let Some(span) = widgets::snap_size(
                size,
                grid.columns - widget.cell.col,
                grid.rows - widget.cell.row,
            ) else {
                continue;
            };
            candidate.span = span;
        } else {
            candidate.cell = grid.cell_at(rect.min + delta, widget.span);
        }
        if let Some(next) = widgets::reposition(placed, index, candidate, grid.columns, grid.rows) {
            if keyboard {
                let area = grid.rect(candidate.cell, candidate.span);
                let controls = CardEditControls::new(area, is_compact_card(area, candidate));
                ui.scroll_to_rect(
                    if resizing {
                        controls.resize
                    } else {
                        controls.grip
                    },
                    None,
                );
            }
            change = if keyboard || response.drag_stopped() {
                Some(WidgetEdit::Commit(next))
            } else {
                Some(WidgetEdit::Preview {
                    widget: candidate,
                    resizing,
                })
            };
        }
    }
    change
}

pub(super) fn paint_widget_preview(
    ui: &Ui,
    palette: &Palette,
    grid: Metrics,
    widget: Widget,
    resizing: bool,
) {
    let outline = grid.rect(widget.cell, widget.span);
    if !ui.is_rect_visible(outline) {
        return;
    }
    // Capture after every card so the native glass compositor places this
    // ink above the old card, including when the target fits inside it.
    let preview = Surface::begin_page(ui, palette.translucency == Translucency::LiquidGlass);
    let role = if widget.span.h == 1 {
        Role::DashboardControl
    } else {
        Role::DashboardCard
    };
    let radius = role.radius().min((outline.size().min_elem() * 0.5) as u8);
    let painter = ui.painter();
    painter.rect_stroke(
        outline,
        radius,
        Stroke::new(4.0, palette.surface),
        StrokeKind::Inside,
    );
    painter.rect_stroke(
        outline,
        radius,
        Stroke::new(2.0, palette.accent),
        StrokeKind::Inside,
    );
    if resizing {
        let size = crate::l10n::message(
            "newtab-widget-grid-size",
            [
                ("columns", i32::from(widget.span.w).into()),
                ("rows", i32::from(widget.span.h).into()),
            ],
        );
        let center = outline.center_bottom() - vec2(0.0, 16.0);
        let chip = Rect::from_center_size(center, vec2(45.0_f32.min(outline.width() - 8.0), 20.0));
        painter.rect_filled(chip, palette.corner(Tier::Row), palette.surface);
        centered_text(ui, chip.shrink2(vec2(2.0, 0.0)), &size, 11.0, palette.text);
    }
    preview.finish(ui, outline, Role::DashboardDragPreview);
}

#[test]
fn keyboard_moves_and_resizes_widgets_within_grid() {
    use crate::grid::Span;
    use egui::Key::{ArrowDown, ArrowLeft, ArrowRight, Tab};
    let ctx = egui::Context::default();
    crate::redraw::install_fonts(&ctx);
    let palette = theme::resolve(
        theme::ThemeMode::Dark,
        true,
        theme::AccentColor::Sky,
        &theme::Appearance::default(),
    );
    let grid = Metrics::new(
        Rect::from_min_size(pos2(20., 20.), vec2(500., 500.)),
        4,
        80.,
        GAP,
    );
    let mut widget = Widget {
        kind: Kind::Clock,
        cell: Cell::new(0, 0),
        span: Span::new(2, 2),
    };
    let mut press = |key| {
        let mut input = egui::RawInput::default();
        input.events.push(egui::Event::Key {
            key,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
            physical_key: None,
        });
        ctx.run_ui(input, |ui| {
            let rect = grid.rect(widget.cell, widget.span);
            let controls = CardEditControls::new(rect, is_compact_card(rect, widget));
            if let Some(WidgetEdit::Commit(placed)) =
                edit_widget(ui, &palette, grid, &[widget], 0, controls, None)
            {
                widget = placed[0];
            }
        })
        .textures_delta
        .clear();
        widget
    };
    press(Tab); // Remove
    press(Tab); // Move or open options
    assert_eq!(press(ArrowLeft).cell, Cell::new(0, 0));
    assert_eq!(press(ArrowRight).cell, Cell::new(1, 0));
    assert_eq!(press(ArrowDown).cell, Cell::new(1, 1));
    press(Tab); // Resize
    assert_eq!(press(ArrowRight).span, Span::new(3, 2));
    assert_eq!(press(ArrowRight).span, Span::new(3, 2));
    assert_eq!(press(ArrowDown).span, Span::new(3, 3));
}
