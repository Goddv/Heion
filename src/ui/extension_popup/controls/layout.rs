//! Layout of the extension-owned part of the panel only. Taffy receives
//! bounded dimensions and an acyclic tree. No positioning or overflow can
//! paint outside the panel or hit-test against the surrounding browser UI.
use std::collections::BTreeMap;
use std::sync::Arc;

use egui::{Color32, FontId, RichText, Ui, WidgetInfo, vec2};
use serde::Deserialize;
use taffy::prelude::*;

use super::{Control, Palette, theme, widgets};

#[derive(Debug, Default, Clone, Deserialize, PartialEq)]
#[serde(default)]
pub(super) struct Css {
    color: String,
    fill: String,
    line: String,
    hover: String,
    active: String,
    align: String,
    items: String,
    justify: String,
    size: Option<f32>,
    bold: bool,
    row: bool,
    wrap: bool,
    full: bool,
    gap: Option<f32>,
    grow: Option<f32>,
    width: Option<f32>,
    height: Option<f32>,
    minimum: Option<f32>,
    radius: Option<f32>,
    border: Option<f32>,
    columns: usize,
    margin: Option<[f32; 4]>,
    padding: Option<[f32; 4]>,
}

fn bounded(value: Option<f32>, default: f32, max: f32) -> f32 {
    value
        .filter(|x| x.is_finite())
        .unwrap_or(default)
        .clamp(0., max)
}

fn sides<T: FromLength>(edges: [f32; 4]) -> Rect<T> {
    let [top, right, bottom, left] = edges.map(|v| length(bounded(Some(v), 0., 48.)));
    Rect {
        top,
        right,
        bottom,
        left,
    }
}

impl Css {
    fn size(&self) -> f32 {
        bounded(self.size, 14., 48.).max(10.)
    }

    fn align(&self) -> egui::Align {
        match self.align.as_str() {
            "center" => egui::Align::Center,
            "right" | "end" => egui::Align::Max,
            _ => egui::Align::Min,
        }
    }

    pub(super) fn edit(
        &self,
        ui: &mut Ui,
        edit: egui::TextEdit<'_>,
        palette: &Palette,
        hint: &str,
        multiline: bool,
    ) -> egui::WidgetAtomResponse {
        let edit = edit
            .frame(egui::Frame::NONE)
            .align(egui::Align2([
                self.align(),
                if multiline {
                    egui::Align::Min
                } else {
                    egui::Align::Center
                },
            ]))
            .font(FontId::proportional(self.size()))
            .text_color(palette.text)
            .hint_text(RichText::new(hint).color(palette.text_muted))
            .desired_width(ui.available_width().max(1.));
        let height = ui.available_height().max(1.);
        if multiline {
            egui::ScrollArea::vertical()
                .auto_shrink([false; 2])
                .max_height(height)
                .show(ui, |ui| {
                    edit.desired_rows((height / (1.3 * self.size())).clamp(1., 18.) as usize)
                        .show(ui)
                        .response
                })
                .inner
        } else {
            edit.min_size(vec2(ui.available_width().max(1.), height))
                .show(ui)
                .response
        }
    }

    fn style(&self, control: &Control, width: f32) -> Style {
        let root = control.parent.is_none();
        let gap = length(bounded(self.gap, 6., 48.));
        let padding = self.padding.unwrap_or({
            if root {
                [10.; 4]
            } else if matches!(control.kind.as_str(), "button" | "input" | "textarea") {
                [6., 11., 6., 11.]
            } else {
                [0.; 4]
            }
        });
        let mut style = Style {
            size: Size {
                width: if root {
                    length(width)
                } else if self.full {
                    percent(1.)
                } else {
                    self.width
                        .map_or_else(auto, |n| length(bounded(Some(n), 0., width)))
                },
                height: self
                    .height
                    .map_or_else(auto, |n| length(bounded(Some(n), 0., 512.))),
            },
            min_size: Size {
                width: length(0.),
                height: length(bounded(
                    self.minimum,
                    if control.kind == "button" { 28. } else { 0. },
                    512.,
                )),
            },
            max_size: Size {
                width: percent(1.),
                height: auto(),
            },
            margin: sides(if root {
                [0.; 4]
            } else {
                self.margin.unwrap_or_default()
            }),
            padding: sides(padding),
            gap: Size {
                width: gap,
                height: gap,
            },
            flex_grow: bounded(self.grow, 0., 20.),
            flex_direction: if self.row {
                FlexDirection::Row
            } else {
                FlexDirection::Column
            },
            flex_wrap: if self.wrap {
                FlexWrap::Wrap
            } else {
                FlexWrap::NoWrap
            },
            align_items: match self.items.as_str() {
                "center" => AlignItems::CENTER,
                "flex-start" | "start" => AlignItems::FLEX_START,
                "flex-end" | "end" => AlignItems::FLEX_END,
                _ => AlignItems::STRETCH,
            },
            justify_content: match self.justify.as_str() {
                "center" => JustifyContent::CENTER,
                "end" | "right" | "flex-end" => JustifyContent::FLEX_END,
                "space-between" => JustifyContent::SPACE_BETWEEN,
                "space-around" => JustifyContent::SPACE_AROUND,
                "space-evenly" => JustifyContent::SPACE_EVENLY,
                _ => JustifyContent::FLEX_START,
            },
            ..Default::default()
        };
        if self.columns > 0 {
            style.display = Display::Grid;
            style.grid_template_columns = evenly_sized_tracks(self.columns.min(8) as u16);
        }
        style
    }

    fn galley(&self, ui: &Ui, label: &str, width: f32) -> Arc<egui::Galley> {
        let text = RichText::new(label).size(self.size());
        let text = if self.bold { text.strong() } else { text };
        egui::WidgetText::from(text).into_galley(
            ui,
            Some(egui::TextWrapMode::Wrap),
            width.max(1.),
            FontId::proportional(self.size()),
        )
    }

    fn measure(&self, ui: &Ui, c: &Control, width: f32) -> egui::Vec2 {
        match c.kind.as_str() {
            "heading" | "text" | "button" => self.galley(ui, &c.label, width).size(),
            "box" => egui::Vec2::ZERO,
            "divider" => vec2(width, 10.),
            _ => {
                let caption =
                    if c.label.is_empty() || matches!(c.kind.as_str(), "checkbox" | "radio") {
                        0.
                    } else {
                        self.galley(ui, &c.label, width).size().y + 6.
                    };
                let height = match c.kind.as_str() {
                    "textarea" => self.size() * 4.5,
                    "input" => self.size() * 1.5,
                    "checkbox" | "radio" => {
                        (self.galley(ui, &c.label, width - 58.).size().y + 14.).max(38.)
                    },
                    _ => 32.,
                };
                vec2(width, height + caption)
            },
        }
    }
}

struct Area {
    rect: egui::Rect,
    padding: egui::epaint::MarginF32,
    parent: Option<usize>,
}

// Reject dangling, duplicate or forward references. Unknown layouts fall
// back to the same keyboard-accessible linear controls as unstyled popups.
fn arrange(ui: &Ui, controls: &[Control], width: f32) -> Option<Vec<Area>> {
    let mut tree = TaffyTree::<usize>::new();
    let mut parents = BTreeMap::new();
    let mut nodes = Vec::with_capacity(controls.len());
    for (i, c) in controls.iter().enumerate() {
        let node = tree
            .new_leaf_with_context(c.style.as_ref()?.style(c, width), i)
            .ok()?;
        let (parent, depth) = match c.parent {
            None if i == 0 => (None, 0),
            Some(id) => {
                let &(position, ancestor, depth) = parents.get(&id)?;
                if depth >= 10 {
                    return None;
                }
                tree.add_child(ancestor, node).ok()?;
                (Some(position), depth + 1)
            },
            _ => return None,
        };
        if c.kind == "box" && parents.insert(c.index, (i, node, depth)).is_some() {
            return None;
        }
        nodes.push((node, parent));
    }
    let available = Size {
        width: AvailableSpace::Definite(width),
        height: AvailableSpace::MaxContent,
    };
    tree.compute_layout_with_measure(nodes.first()?.0, available, |input, _, context, style| {
        taffy::compute_leaf_layout(
            input,
            style,
            |_, _| 0.,
            |known, space| {
                let Some(c) = context.as_deref().and_then(|i| controls.get(*i)) else {
                    return Size::ZERO;
                };
                let Some(css) = c.style.as_ref() else {
                    return Size::ZERO;
                };
                let limit = known.width.unwrap_or_else(|| space.width.unwrap_or(width));
                let size = css.measure(ui, c, limit.clamp(1., width));
                Size {
                    width: known.width.unwrap_or(size.x),
                    height: known.height.unwrap_or(size.y),
                }
            },
        )
    })
    .ok()?;
    let mut areas: Vec<Area> = Vec::with_capacity(nodes.len());
    for (id, parent) in nodes {
        let layout = tree.layout(id).ok()?;
        let origin = parent.map_or(egui::Pos2::ZERO, |p| areas[p].rect.min);
        let pos = origin + vec2(layout.location.x, layout.location.y);
        let size = vec2(layout.size.width, layout.size.height);
        if !pos.is_finite() || !size.is_finite() || size.y > 4096. {
            return None;
        }
        let padding = egui::epaint::MarginF32 {
            left: layout.padding.left,
            right: layout.padding.right,
            top: layout.padding.top,
            bottom: layout.padding.bottom,
        };
        areas.push(Area {
            rect: egui::Rect::from_min_size(pos, size),
            padding,
            parent,
        });
    }
    Some(areas)
}

pub(super) fn show(
    ui: &mut Ui,
    palette: &Palette,
    controls: &[Control],
    mut send: impl FnMut(usize, &str, &str),
) -> bool {
    let width = ui.available_width().clamp(1., 800.);
    let Some(areas) = arrange(ui, controls, width) else {
        return false;
    };
    let (_, panel) = ui.allocate_space(vec2(width, areas[0].rect.height()));
    let mut backgrounds = Vec::with_capacity(controls.len());
    let mut clips = Vec::with_capacity(controls.len());
    for (c, area) in controls.iter().zip(areas) {
        let Some(css) = &c.style else { continue };
        let rect = area.rect.translate(panel.min.to_vec2());
        let clip = rect.intersect(
            area.parent
                .map_or(ui.clip_rect().intersect(panel), |i| clips[i]),
        );
        clips.push(clip);
        let base = area.parent.map_or(palette.surface, |i| backgrounds[i]);
        let editor = matches!(c.kind.as_str(), "input" | "textarea");
        let fill = Color32::from_hex(&css.fill)
            .ok()
            .map(|fill| base.blend(fill));
        let bg = fill.unwrap_or(base);
        backgrounds.push(bg);
        if !rect.is_positive() {
            continue;
        }
        let content = rect - area.padding;
        let mut child = ui.new_child(
            egui::UiBuilder::new()
                .id_salt(c.index)
                .max_rect(if content.is_positive() { content } else { rect })
                .layout(egui::Layout::top_down(egui::Align::Min)),
        );
        child.set_clip_rect(clip);
        let requested = bg.blend(Color32::from_hex(&css.color).unwrap_or(palette.text));
        let mut ink = theme::contrasting_ink(bg, requested, 4.5);
        let radius = bounded(
            css.radius,
            if editor {
                widgets::control_radius(rect)
            } else if c.parent.is_none() {
                10.
            } else {
                0.
            },
            rect.width().min(rect.height()) * 0.5,
        );
        if c.kind == "button" {
            let sense = if c.disabled {
                egui::Sense::hover()
            } else {
                egui::Sense::click()
            };
            let response = child.interact(rect, child.scope_id().with("button"), sense);
            c.request_focus(&child, &response);
            if let Some(fill) = fill {
                let paint = if response.is_pointer_button_down_on() {
                    Color32::from_hex(&css.active).unwrap_or_else(|_| theme::mix(fill, ink, 0.18))
                } else if response.hovered() {
                    Color32::from_hex(&css.hover).unwrap_or_else(|_| theme::mix(fill, ink, 0.08))
                } else {
                    fill
                };
                child.painter().rect_filled(rect, radius, paint);
                ink = theme::contrasting_ink(paint, requested, 4.5);
                if response.has_focus() {
                    child.painter().rect_stroke(
                        rect,
                        radius,
                        egui::Stroke::new(2., ink),
                        egui::StrokeKind::Inside,
                    );
                }
                if c.disabled {
                    ink = ink.gamma_multiply(0.55);
                } else {
                    response
                        .clone()
                        .on_hover_cursor(egui::CursorIcon::PointingHand);
                }
            } else {
                ink = widgets::button_ink(&child, &response, rect, palette, false);
            }
            response.widget_info(|| WidgetInfo::labeled(egui::Role::Button, !c.disabled, &c.label));
            widgets::reveal_focus(&child, &response);
            if response.clicked() && !c.disabled {
                send(c.index, "click", "");
            }
        } else if fill.is_some() || c.parent.is_none() {
            child.painter().rect_filled(rect, radius, bg);
        }
        let focused = editor && child.memory(|m| m.has_focus(child.scope_id().with("field")));
        let border = if focused {
            2.
        } else {
            bounded(css.border, if editor { 1. } else { 0. }, 6.)
        };
        if border > 0. {
            let line = if focused {
                theme::contrasting_ink(bg, palette.accent, 3.)
            } else {
                Color32::from_hex(&css.line).unwrap_or_else(|_| theme::mix(bg, ink, 0.4))
            };
            child.painter().rect_stroke(
                rect,
                radius,
                egui::Stroke::new(border, line),
                egui::StrokeKind::Inside,
            );
        }
        if !content.is_positive() {
            continue;
        }
        match c.kind.as_str() {
            "button" | "heading" | "text" => {
                if c.kind != "button" {
                    let role = if c.kind == "heading" {
                        egui::Role::Heading
                    } else {
                        egui::Role::Label
                    };
                    child
                        .interact(rect, child.scope_id().with("text"), egui::Sense::hover())
                        .widget_info(|| WidgetInfo::labeled(role, !c.disabled, &c.label));
                }
                let text = css.galley(&child, &c.label, content.width());
                let align = if c.kind == "button" && css.align.is_empty() {
                    egui::Align::Center
                } else {
                    css.align()
                };
                let pos = egui::Align2([align, egui::Align::Center])
                    .align_size_within_rect(text.size(), content)
                    .min;
                child
                    .painter()
                    .galley_with_override_text_color(pos, text, ink);
            },
            "box" => {},
            _ => {
                let mut local = *palette;
                local.text = ink;
                local.text_muted = theme::contrasting_ink(bg, theme::mix(bg, ink, 0.68), 4.5);
                c.draw(&mut child, &local, |kind, value| send(c.index, kind, value));
            },
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flex_click_uses_dom_id_even_when_it_differs_from_layout_index() {
        let controls = serde_json::from_str::<Vec<Control>>(
            r##"[
            {"index":0,"kind":"box","style":{"row":true,"gap":8,"padding":[6,6,6,6]}},
            {"index":19,"kind":"button","label":"A","parent":0,"style":{"grow":1,"fill":"#eee"}},
            {"index":7,"kind":"button","label":"B","parent":0,"style":{"grow":1,"fill":"#127799"}}
        ]"##,
        )
        .unwrap();
        let ctx = egui::Context::default();
        crate::redraw::install_fonts(&ctx);
        let palette = theme::resolve(
            theme::ThemeMode::Auto,
            false,
            theme::AccentColor::Sky,
            &theme::Appearance::default(),
        );
        let mut clicks = vec![];
        let mut frame = |events| {
            let input = egui::RawInput {
                events,
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    vec2(280., 240.),
                )),
                ..Default::default()
            };
            let mut center = egui::Pos2::ZERO;
            ctx.run_ui(input, |ui| {
                let rect = arrange(ui, &controls, ui.available_width()).unwrap()[2].rect;
                center = rect.center() + ui.next_widget_position().to_vec2();
                assert!(show(ui, &palette, &controls, |i, event, _| {
                    if event == "click" {
                        clicks.push(i);
                    }
                }));
            })
            .textures_delta
            .clear();
            center
        };
        let pos = frame(vec![]);
        for pressed in [true, false] {
            frame(vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed,
                    modifiers: egui::Modifiers::NONE,
                },
            ]);
        }
        assert_eq!(clicks, vec![7]);
    }

    #[test]
    fn stylesheet_cascade_dynamic_classes_and_grid_survive_popup_snapshot() {
        let runtime = rquickjs::Runtime::new().unwrap();
        let context = rquickjs::Context::full(&runtime).unwrap();
        let controls = context.with(|ctx| {
            ctx.eval::<(), _>(concat!(
                include_str!("../../../../heion-extension-host/src/popup_styles.js"),
                "\n",
                include_str!("../../../../heion-extension-host/src/dom.js"),
            )).unwrap();
            let json = ctx.eval::<String, _>(r#"
                __mount([
                    {tag:'body',parent:-1,sheets:[
                        ':root{--accent:#007799} .tools{display:grid;grid-template-columns:repeat(2,1fr);gap:10px} button{background:#aaa}',
                        '.tools > .selected{background:var(--accent)} .hidden{display:none}'
                    ]},
                    {tag:'div',parent:0,attrs:{class:'tools'}},
                    {tag:'button',parent:1,text:'Save'},
                    {tag:'button',parent:1,text:'Undo',attrs:{style:'border-radius:8px'}},
                    {tag:'button',parent:1,text:'Hidden',attrs:{class:'hidden'}}
                ]);
                const save = document.querySelector('.tools > button');
                save.onclick = () => save.classList.add('selected');
                __ready(); __controls(); __event(2, 'click', '');
                JSON.stringify(__controls())
            "#).unwrap();
            serde_json::from_str::<Vec<Control>>(&json).unwrap()
        });
        assert_eq!(controls.len(), 4);
        assert_eq!(controls[2].style.as_ref().unwrap().fill, "#007799");
        assert_eq!(controls[3].style.as_ref().unwrap().radius, Some(8.));
        let ctx = egui::Context::default();
        crate::redraw::install_fonts(&ctx);
        ctx.run_ui(Default::default(), |ui| {
            let areas = arrange(ui, &controls, 260.).unwrap();
            let (left, right) = (areas[2].rect, areas[3].rect);
            assert_eq!(left.top(), right.top());
            assert!(left.height() >= 28.);
            assert_eq!(left.width(), right.width());
            assert_eq!(right.left() - left.right(), 10.);
            assert!(areas[0].rect.contains_rect(right));
            let mut malformed = controls.clone();
            malformed[1].parent = Some(1);
            assert!(arrange(ui, &malformed, 260.).is_none());
        })
        .textures_delta
        .clear();
    }
}
