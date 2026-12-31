//! Render a bounded snapshot of the popup. Scripts have no access to egui,
//! browser actions, page input or navigation. Events refer to a DOM node,
//! independent of its position in the latest list of visible controls.
use egui::{Color32, FontId, RichText, TextEdit, Ui, WidgetInfo, vec2};
use serde::Deserialize;

use crate::theme::{self, Palette};
use crate::widgets;

mod layout;

#[derive(Debug, Clone, Deserialize, PartialEq)]
struct Choice {
    label: String,
    value: String,
    #[serde(default)]
    disabled: bool,
}

#[derive(Debug, Clone, Deserialize, PartialEq)]
pub(crate) struct Control {
    pub(crate) index: usize,
    pub(crate) kind: String,
    #[serde(default)]
    pub(crate) label: String,
    #[serde(default)]
    pub(crate) value: String,
    #[serde(default)]
    pub(crate) checked: bool,
    #[serde(default)]
    disabled: bool,
    #[serde(default)]
    hint: String,
    #[serde(default)]
    options: Vec<Choice>,
    parent: Option<usize>,
    style: Option<Box<layout::Css>>,
    focus: Option<u64>,
    min: Option<f64>,
    max: Option<f64>,
    step: Option<f64>,
}

fn valid_label(text: &str) -> bool {
    text.len() <= 4096
        && !text.chars().any(|c| {
            c.is_control() || matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
        })
}

impl Control {
    fn valid(&self) -> bool {
        valid_label(&self.label)
            && valid_label(&self.hint)
            && self.value.len() <= 16 * 1024
            && self.options.len() <= 64
            && self.options.iter().all(|item| valid_label(&item.label))
    }

    fn request_focus(&self, ui: &Ui, response: &egui::Response) {
        let Some(sequence) = self.focus else { return };
        let key = response.id.with("focus-sequence");
        if response.enabled()
            && !self.disabled
            && ui.data(|d| d.get_temp::<u64>(key)) != Some(sequence)
        {
            ui.data_mut(|d| d.insert_temp(key, sequence));
            response.request_focus();
        }
    }

    fn caption(&self, ui: &mut Ui, palette: &Palette) {
        if !self.label.is_empty() {
            ui.add(egui::Label::new(RichText::new(&self.label).color(palette.text_muted)).wrap());
        }
    }

    fn edit(&self, ui: &mut Ui, palette: &Palette, mut send: impl FnMut(&str, &str)) {
        self.caption(ui, palette);
        // Keep a draft between keystrokes while the runtime is processing
        // earlier input. Drop it on blur so further script updates are visible.
        let id = ui.scope_id().with("field");
        let draft = ui.data_mut(|d| d.remove_temp::<String>(id));
        let dirty = draft.is_some();
        let mut text = draft.unwrap_or_else(|| self.value.clone());
        let edit = if self.kind == "textarea" {
            TextEdit::multiline(&mut text).desired_rows(3)
        } else {
            TextEdit::singleline(&mut text)
        };
        let edit = edit.id(id).char_limit(4096);
        let response = if let Some(css) = &self.style {
            css.edit(ui, edit, palette, &self.hint, self.kind == "textarea")
        } else {
            crate::overlay_glass::text_field(
                ui,
                edit.font(FontId::proportional(13.))
                    .hint_text(&self.hint)
                    .desired_width((ui.available_width() - 24.).max(1.)),
            )
            .response
        };
        let label = if self.label.is_empty() {
            &self.hint
        } else {
            &self.label
        };
        response
            .widget_info(|| WidgetInfo::labeled(egui::Role::TextInput, response.enabled(), label));
        widgets::reveal_focus(ui, &response);
        self.request_focus(ui, &response);
        if response.gained_focus() {
            send("focus", "");
        }
        if response.changed() {
            send("input", &text);
        }
        if response.lost_focus() {
            if dirty || response.changed() {
                send("change", &text);
            }
            if self.kind == "input" && ui.input(|input| input.key_pressed(egui::Key::Enter)) {
                send("enter", "");
            }
            send("blur", "");
        } else if response.has_focus() && (dirty || response.changed()) {
            ui.data_mut(|d| d.insert_temp(id, text));
        }
    }

    fn select(&self, ui: &mut Ui, palette: &Palette, mut send: impl FnMut(&str, &str)) {
        self.caption(ui, palette);
        let selected = self.options.iter().find(|item| item.value == self.value);
        let picker = egui::ComboBox::from_id_salt("select")
            .selected_text(selected.map_or("", |item| item.label.as_str()))
            .width(ui.available_width())
            .truncate()
            .show_ui(ui, |ui| {
                for item in &self.options {
                    let active = item.value == self.value;
                    let response = ui.add_enabled(
                        !item.disabled,
                        egui::Button::selectable(active, &item.label).wrap(),
                    );
                    if response.clicked() && !active {
                        send("change", &item.value);
                    }
                }
            });
        self.request_focus(ui, &picker.response);
        widgets::reveal_focus(ui, &picker.response);
    }

    fn range(&self, ui: &mut Ui, palette: &Palette, mut send: impl FnMut(&str, &str)) {
        self.caption(ui, palette);
        let (min, max, step) = (
            self.min.unwrap_or(0.),
            self.max.unwrap_or(100.),
            self.step.unwrap_or(1.),
        );
        if min >= max || min < -1e12 || max > 1e12 || !(1e-9..=2e12).contains(&step) {
            return;
        }
        let mut value = self
            .value
            .parse::<f64>()
            .ok()
            .filter(|v| v.is_finite())
            .unwrap_or((min + max) / 2.)
            .clamp(min, max);
        ui.spacing_mut().slider_width = (ui.available_width() - 70.).max(1.);
        let slider = ui.add(egui::Slider::new(&mut value, min..=max).step_by(step));
        self.request_focus(ui, &slider);
        widgets::reveal_focus(ui, &slider);
        if slider.changed() {
            send("input", &value.to_string());
        }
        if slider.drag_stopped() || (slider.changed() && !slider.dragged()) {
            send("change", &value.to_string());
        }
    }

    fn draw(&self, ui: &mut Ui, palette: &Palette, mut send: impl FnMut(&str, &str)) {
        if self.disabled {
            ui.disable();
        }
        match self.kind.as_str() {
            "heading" | "text" => {
                let text = RichText::new(&self.label).color(palette.text);
                let text = if self.kind == "heading" {
                    text.strong().size(14.)
                } else if self.label.len() < 15 && self.label.parse::<f64>().is_ok() {
                    text.strong().size(22.).color(palette.accent_ink())
                } else {
                    text
                };
                ui.add(egui::Label::new(text).wrap());
            },
            "divider" => {
                ui.separator();
            },
            "input" | "textarea" => self.edit(ui, palette, send),
            "range" => self.range(ui, palette, send),
            "select" => self.select(ui, palette, send),
            "checkbox" => {
                let mut checked = self.checked;
                if widgets::toggle(ui, &mut checked, &self.label, palette) {
                    send("click", if checked { "true" } else { "false" });
                }
            },
            "radio" => {
                let choice = ui.radio(self.checked, &self.label);
                self.request_focus(ui, &choice);
                widgets::reveal_focus(ui, &choice);
                if choice.clicked() {
                    send("click", "true");
                }
            },
            _ => {},
        }
    }

    fn button(&self, ui: &mut Ui, palette: &Palette, width: f32) -> bool {
        if self.label.is_empty() {
            return false;
        }
        let label = ui.painter().layout(
            self.label.clone(),
            FontId::proportional(13.),
            Color32::PLACEHOLDER,
            (width - 22.).max(1.),
        );
        let size = vec2(
            (label.size().x + 22.).max(36.).min(width),
            (label.size().y + 10.).max(30.),
        );
        let (_, rect) = ui.allocate_space(size);
        let sense = if self.disabled {
            egui::Sense::hover()
        } else {
            egui::Sense::click()
        };
        let response = ui.interact(rect, ui.scope_id().with(("button", self.index)), sense);
        self.request_focus(ui, &response);
        let ink = widgets::button_ink(ui, &response, rect, palette, false);
        ui.painter()
            .with_clip_rect(rect)
            .galley(rect.center() - label.size() * 0.5, label, ink);
        response.widget_info(|| {
            WidgetInfo::labeled(
                egui::Role::Button,
                response.enabled() && !self.disabled,
                &self.label,
            )
        });
        widgets::reveal_focus(ui, &response);
        !self.disabled && response.clicked()
    }
}

pub(super) fn show(
    ui: &mut Ui,
    palette: &Palette,
    controls: &[Control],
    mut send: impl FnMut(usize, &str, &str),
) {
    // Treat all script output as untrusted, even when produced by our helper.
    let mut ids = std::collections::BTreeSet::new();
    if controls.is_empty()
        || controls.len() > 96
        || !controls.iter().all(|c| c.valid() && ids.insert(c.index))
    {
        return;
    }
    if controls[0].kind == "box" && layout::show(ui, palette, controls, &mut send) {
        return;
    }
    egui::Frame::new()
        .inner_margin(10)
        .corner_radius(theme::CORNERS.field)
        .fill(palette.field_fill())
        .stroke(egui::Stroke::new(1., palette.hairline()))
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing = vec2(6., 6.);
            ui.set_min_width(ui.available_width());
            for group in controls.chunk_by(|a, b| a.kind == "button" && b.kind == "button") {
                if group[0].kind == "button" {
                    let width = ui.available_width().max(1.);
                    ui.horizontal_wrapped(|ui| {
                        for control in group {
                            if control.button(ui, palette, width) {
                                send(control.index, "click", "");
                            }
                        }
                    });
                } else {
                    let control = &group[0];
                    ui.push_id(control.index, |ui| {
                        control.draw(ui, palette, |kind, value| send(control.index, kind, value));
                    });
                }
            }
        });
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Event, Key, Modifiers, RawInput, Rect, pos2};

    #[test]
    fn popup_round_trip_keeps_node_identity_and_bubbles_input() {
        let runtime = rquickjs::Runtime::new().unwrap();
        let context = rquickjs::Context::full(&runtime).unwrap();
        context.with(|ctx| {
            ctx.eval::<(), _>(include_str!("../../../heion-extension-host/src/dom.js"))
                .unwrap();
            ctx.eval::<(), _>(
                r#"
                __mount([
                    {tag:'body',parent:-1},
                    {tag:'label',parent:0,attrs:{for:'enabled'},text:'Count'},
                    {tag:'input',parent:0,attrs:{id:'enabled',type:'checkbox'}},
                    {tag:'button',parent:0,text:'Add'},
                    {tag:'output',parent:0,text:'0'}
                ]);
                const output = document.querySelector('body output');
                const add = document.querySelector('button');
                document.addEventListener('DOMContentLoaded', () => add.disabled = true);
                document.addEventListener('change', event => add.disabled = !event.target.checked);
                add.addEventListener('click', () => {
                    output.textContent = Number(output.textContent) + 1;
                    const item = document.createElement('button');
                    item.textContent = 'Undo';
                    item.onclick = () => { output.textContent = 0; item.remove(); };
                    document.body.appendChild(item);
                });
                __ready();
            "#,
            )
            .unwrap();
            let view = || {
                let json = ctx
                    .eval::<String, _>("JSON.stringify(__controls())")
                    .unwrap();
                serde_json::from_str::<Vec<Control>>(&json).unwrap()
            };
            let initial = view();
            assert_eq!(initial[0].label, "Count");
            assert!(initial[1].disabled);
            ctx.eval::<(), _>("__event(3,'click',''); __event(2,'click','true')")
                .unwrap();
            let enabled = view();
            assert_eq!(enabled[2].label, "0");
            assert!(enabled[0].checked && !enabled[1].disabled);
            ctx.eval::<(), _>("__event(3,'click','')").unwrap();
            let result = view();
            assert_eq!(result[2].label, "1");
            assert_eq!(result[3].label, "Undo");
            let undo = result[3].index;
            ctx.eval::<(), _>(format!("__event({undo},'click','')"))
                .unwrap();
            assert_eq!(view().len(), 3);
            assert_eq!(view()[2].label, "0");
        });
    }

    #[test]
    fn delayed_snapshots_do_not_drop_keystrokes() {
        for snapshot in [
            r#"[{"index":2,"kind":"input","hint":"Temperature"}]"#,
            r#"[{"index":0,"kind":"box","style":{"padding":[10,10,10,10]}},
                {"index":2,"kind":"input","hint":"Temperature","parent":0,"style":{"align":"center"}}]"#,
        ] {
            type_with_delayed_snapshot(snapshot);
        }
    }

    fn type_with_delayed_snapshot(snapshot: &str) {
        let controls = serde_json::from_str::<Vec<Control>>(snapshot).unwrap();
        let ctx = egui::Context::default();
        crate::redraw::install_fonts(&ctx);
        let palette = theme::resolve(
            theme::ThemeMode::Auto,
            false,
            theme::AccentColor::Sky,
            &theme::Appearance::default(),
        );
        let mut events_sent = Vec::new();
        let mut frame = |events| {
            let input = RawInput {
                events,
                screen_rect: Some(Rect::from_min_size(pos2(0., 0.), vec2(240., 360.))),
                ..Default::default()
            };
            ctx.run_ui(input, |ui| {
                show(ui, &palette, &controls, |i, kind, value| {
                    events_sent.push((i, kind.to_owned(), value.to_owned()));
                });
            })
            .textures_delta
            .clear();
        };
        let key = |key| Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::NONE,
        };
        frame(vec![]);
        frame(vec![key(Key::Tab)]);
        frame(vec![]);
        frame(vec![Event::Text("3".into())]);
        frame(vec![Event::Text("2".into())]);
        frame(vec![key(Key::Enter)]);
        frame(vec![]);
        assert!(
            events_sent.contains(&(2, "input".into(), "32".into())),
            "{events_sent:?}"
        );
        assert!(
            events_sent.contains(&(2, "change".into(), "32".into())),
            "{events_sent:?}"
        );
    }
}
