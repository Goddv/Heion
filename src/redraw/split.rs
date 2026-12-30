//! Split View geometry and the shared mouse, keyboard and accessibility handle.
use crate::ui::UiAction;
use crate::{theme, ui};

/// The gap between the panes of Split View, in points.
pub(super) const SPLIT_GAP: f32 = 8.0;

/// The two panes of Split View in `full`, first then second, `gap` apart:
/// side by side, or one above the other, the first taking `ratio` of the
/// room. Whole points, so neither pane's edge falls between pixels.
pub(super) fn split_panes(
    full: egui::Rect,
    layout: crate::state::SplitLayout,
    gap: f32,
) -> (egui::Rect, egui::Rect) {
    let layout = layout.with_ratio(layout.ratio);
    if layout.stacked {
        let room = (full.height() - gap).max(2.0);
        let first = (room * layout.ratio).round().clamp(1.0, room - 1.0);
        (
            egui::Rect::from_min_max(full.min, egui::pos2(full.max.x, full.min.y + first)),
            egui::Rect::from_min_max(egui::pos2(full.min.x, full.min.y + first + gap), full.max),
        )
    } else {
        let room = (full.width() - gap).max(2.0);
        let first = (room * layout.ratio).round().clamp(1.0, room - 1.0);
        (
            egui::Rect::from_min_max(full.min, egui::pos2(full.min.x + first, full.max.y)),
            egui::Rect::from_min_max(egui::pos2(full.min.x + first + gap, full.min.y), full.max),
        )
    }
}

/// The handle between the panes: drag to share the room differently,
/// double-click to halve it, and a menu for the rest.
pub(super) fn split_divider(
    root: &mut egui::Ui,
    palette: &theme::Palette,
    full: egui::Rect,
    (first, second): (egui::Rect, egui::Rect),
    layout: &mut crate::state::SplitLayout,
    actions: &mut Vec<UiAction>,
) {
    use egui::accesskit::{Action, ActionData, Orientation};
    let stacked = layout.stacked;
    let gap = if stacked {
        egui::Rect::from_min_max(
            egui::pos2(full.min.x, first.max.y),
            egui::pos2(full.max.x, second.min.y),
        )
    } else {
        egui::Rect::from_min_max(
            egui::pos2(first.max.x, full.min.y),
            egui::pos2(second.min.x, full.max.y),
        )
    };
    let id = egui::Id::unique("heion_split_divider");
    let response = root
        .interact(gap, id, egui::Sense::click_and_drag())
        .on_hover_cursor(if stacked {
            egui::CursorIcon::ResizeRow
        } else {
            egui::CursorIcon::ResizeColumn
        });
    let axis = usize::from(stacked);
    let room = (full.size()[axis] - gap.size()[axis]).max(2.0);
    let focused = response.has_focus();
    if response.double_clicked() {
        *layout = layout.with_ratio(0.5);
    } else if response.dragged()
        && let Some(pointer) = response.interact_pointer_pos()
    {
        let start = full.min[axis] + gap.size()[axis] / 2.0;
        *layout = layout.with_ratio((pointer[axis] - start) / room);
    } else {
        let mut delta = if focused {
            ui::resize_axis_delta(root, stacked)
        } else {
            0.0
        };
        root.input(|input| {
            let count = |action| input.num_accesskit_action_requests(id, action) as f32;
            delta += (count(Action::Increment) - count(Action::Decrement)) * ui::RESIZE_STEP;
            for request in input.accesskit_action_requests(id, Action::SetValue) {
                if let Some(ActionData::NumericValue(value)) = request.data {
                    *layout = layout.with_ratio(value as f32 / 100.0);
                }
            }
        });
        *layout = layout.with_ratio(layout.ratio + delta / room);
    }
    let minimum = crate::state::SplitLayout::MIN_RATIO;
    response.widget_info(|| {
        let mut info = egui::WidgetInfo::labeled(
            egui::Role::Splitter,
            true,
            crate::l10n::text("split-divider"),
        );
        info.value = Some(f64::from(layout.ratio * 100.0));
        info
    });
    root.ctx().accesskit_node_builder(id, |node| {
        node.set_orientation(if stacked {
            Orientation::Horizontal
        } else {
            Orientation::Vertical
        });
        node.set_min_numeric_value(f64::from(minimum * 100.0));
        node.set_max_numeric_value(f64::from((1.0 - minimum) * 100.0));
        node.set_numeric_value_step(f64::from(ui::RESIZE_STEP * 100.0 / room));
        node.add_action(Action::SetValue);
        if layout.ratio < 1.0 - minimum {
            node.add_action(Action::Increment);
        }
        if layout.ratio > minimum {
            node.add_action(Action::Decrement);
        }
    });
    // The panes below use the new ratio in this frame. Keep the grip with them.
    let mut centre = gap.center();
    centre[axis] = full.min[axis] + (room * layout.ratio).round() + gap.size()[axis] / 2.0;
    let active = response.hovered() || response.dragged();
    let grow = root
        .ctx()
        .animate_bool_with_time(id.with("grow"), active, 0.12);
    let length = 28.0 + 16.0 * grow;
    let handle = if stacked {
        egui::Rect::from_center_size(centre, egui::vec2(length, 4.0))
    } else {
        egui::Rect::from_center_size(centre, egui::vec2(4.0, length))
    };
    let colour = if response.dragged() {
        palette.accent
    } else {
        palette.text_muted.gamma_multiply(0.45 + 0.4 * grow)
    };
    if focused && !response.dragged() {
        ui::draw_axis_grip(root.painter(), palette, centre, stacked);
    } else {
        root.painter()
            .rect_filled(handle, egui::CornerRadius::same(2), colour);
    }
    crate::overlay_glass::context_menu(&response, |ui| {
        if ui
            .radio(!stacked, crate::l10n::text("split-side-by-side"))
            .clicked()
        {
            actions.push(UiAction::StackSplit(false));
            ui.close();
        }
        if ui
            .radio(stacked, crate::l10n::text("split-stacked"))
            .clicked()
        {
            actions.push(UiAction::StackSplit(true));
            ui.close();
        }
        ui.separator();
        if ui.button(crate::l10n::text("split-swap")).clicked() {
            actions.push(UiAction::SwapSplit);
            ui.close();
        }
        if ui.button(crate::l10n::text("split-even")).clicked() {
            *layout = layout.with_ratio(0.5);
            ui.close();
        }
        if ui
            .button(crate::l10n::text("sidebar-close-split-view"))
            .clicked()
        {
            actions.push(UiAction::EndSplit);
            ui.close();
        }
    });
}

#[cfg(test)]
mod tests {
    use super::split_panes;
    use crate::state::SplitLayout;

    fn rect(w: f32, h: f32) -> egui::Rect {
        egui::Rect::from_min_size(egui::pos2(100.0, 50.0), egui::vec2(w, h))
    }

    #[test]
    fn side_by_side_panes_share_the_width_around_the_gap() {
        let (first, second) = split_panes(rect(808.0, 600.0), SplitLayout::default(), 8.0);
        assert_eq!(first.width(), 400.0);
        assert_eq!(second.width(), 400.0);
        assert_eq!(second.min.x - first.max.x, 8.0);
        assert_eq!(first.height(), 600.0);
    }

    #[test]
    fn stacked_panes_share_the_height_by_the_ratio() {
        let layout = SplitLayout {
            ratio: 0.25,
            stacked: true,
        };
        let (first, second) = split_panes(rect(800.0, 408.0), layout, 8.0);
        assert_eq!(first.height(), 100.0);
        assert_eq!(second.height(), 300.0);
        assert_eq!(second.min.y - first.max.y, 8.0);
        assert_eq!(first.width(), 800.0);
    }

    #[test]
    fn split_handle_responds_to_its_arrow_axis_and_accesskit() {
        use crate::theme;
        use egui::accesskit::{Action, ActionData, ActionRequest, TreeId};
        use egui::{Event, Key};
        let palette = theme::resolve(
            theme::ThemeMode::Dark,
            true,
            theme::AccentColor::Blue,
            &theme::Appearance::default(),
        );
        let id = egui::Id::unique("heion_split_divider");
        let full = rect(808., 808.);
        for (stacked, key) in [(false, Key::ArrowRight), (true, Key::ArrowDown)] {
            let ctx = egui::Context::default();
            let mut layout = SplitLayout {
                stacked,
                ..Default::default()
            };
            let mut frame = |event| {
                let input = egui::RawInput {
                    events: vec![event],
                    ..Default::default()
                };
                ctx.run_ui(input, |ui| {
                    let panes = split_panes(full, layout, super::SPLIT_GAP);
                    super::split_divider(ui, &palette, full, panes, &mut layout, &mut Vec::new());
                })
                .textures_delta
                .clear();
                layout.ratio
            };
            let press = |key| Event::Key {
                key,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            };
            let ask = |action, data| {
                Event::AccessKitActionRequest(ActionRequest {
                    action,
                    data,
                    target_node: id.accesskit_id(),
                    target_tree: TreeId::ROOT,
                })
            };
            assert_eq!(frame(press(Key::Tab)), 0.5);
            assert_eq!(frame(press(key)), 0.51);
            assert_eq!(ctx.memory(egui::Memory::focused), Some(id));
            assert_eq!(frame(ask(Action::Decrement, None)), 0.5);
            assert_eq!(
                frame(ask(Action::SetValue, Some(ActionData::NumericValue(99.)))),
                0.8
            );
            assert_eq!(frame(ask(Action::Increment, None)), 0.8);
        }
    }

    #[test]
    fn neither_pane_shrinks_past_a_fifth() {
        let layout = SplitLayout::default().with_ratio(0.01);
        assert_eq!(layout.ratio, SplitLayout::MIN_RATIO);
        assert_eq!(SplitLayout::default().with_ratio(f32::NAN).ratio, 0.5);
    }
}
