//! The backdrops to choose from, in their three groups, and the editor for
//! the reader's own. The start page's menu and Settings show it as it is
//! here; first run lays the same choices out its own way.

use egui::{
    Color32, CornerRadius, CursorIcon, Id, Rect, RichText, Sense, Stroke, StrokeKind, Ui, pos2,
    vec2,
};

use super::{ChromeContext, UiAction, settings_page};
use crate::icons::{self, Icon};
use crate::l10n::{self, text as tr};
use crate::newtab;
use crate::newtab_wallpaper::in_view;
use crate::pictures::{Change, Photo, Picture, State};
use crate::settings::NewTabBackground;
use crate::theme::{self, Palette, Tier};
use crate::widgets::{self, Controls as _};

/// What a group holds.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Group {
    Animated,
    Static,
    /// The reader's own pictures.
    Custom,
}

impl Group {
    pub const ALL: [Self; 3] = [Self::Animated, Self::Static, Self::Custom];

    pub fn label(self) -> &'static str {
        tr(match self {
            Self::Animated => "newtab-backdrops-animated",
            Self::Static => "newtab-backdrops-static",
            Self::Custom => "newtab-backdrops-custom",
        })
    }

    /// What there is to choose in it. The pictures are followed by the way to
    /// add one.
    pub fn choices(self, wallpaper: &State) -> Vec<Choice> {
        let drawn = |all: &[NewTabBackground]| all.iter().copied().map(Choice::Drawn).collect();
        match self {
            Self::Animated => drawn(&NewTabBackground::MOVING),
            Self::Static => drawn(&NewTabBackground::STILL),
            Self::Custom => wallpaper
                .pictures()
                .iter()
                .cloned()
                .map(Choice::Kept)
                .chain([Choice::Add])
                .collect(),
        }
    }
}

/// One thing to choose.
pub(crate) enum Choice {
    Drawn(NewTabBackground),
    Kept(Picture),
    /// Not a backdrop yet: choose a picture to make one of.
    Add,
}

impl Choice {
    pub fn label(&self) -> &str {
        match self {
            Self::Drawn(background) => background.label(),
            Self::Kept(picture) => picture.title(),
            Self::Add => tr("newtab-backdrops-add"),
        }
    }

    pub fn chosen(&self, chrome: &ChromeContext) -> bool {
        let now = chrome.background();
        match self {
            Self::Drawn(background) => now == *background,
            Self::Kept(picture) => {
                now == NewTabBackground::CustomImage
                    && chrome.wallpaper.shown().map(|shown| shown.id) == Some(picture.id)
            },
            Self::Add => false,
        }
    }

    pub fn choose(&self, chrome: &mut ChromeContext, actions: &mut Vec<UiAction>) {
        match self {
            Self::Drawn(background) => {
                chrome.settings.new_tab_background = *background;
                actions.push(UiAction::PersistSettings);
            },
            Self::Kept(picture) => actions.push(UiAction::Backdrop(Change::Show(picture.id))),
            Self::Add => actions.push(UiAction::ImportWallpaper),
        }
    }

    /// It as a small picture of itself.
    pub fn paint(
        &self,
        ui: &Ui,
        rect: Rect,
        radius: CornerRadius,
        palette: &Palette,
        chrome: &ChromeContext,
    ) {
        let wallpaper = chrome.wallpaper;
        let painter = ui.painter();
        match self {
            Self::Drawn(background) => {
                let shown = if background.uses_window_backdrop() {
                    newtab::page_palette(chrome, *background)
                } else {
                    *palette
                };
                newtab::paint_thumbnail(painter, rect, radius, &shown, *background, None);
            },
            Self::Kept(picture) => {
                painter.rect_filled(rect, radius, palette.surface_hover);
                // While it is being changed it is shown as it is so far.
                let picture = wallpaper
                    .draft()
                    .filter(|draft| draft.id == picture.id)
                    .unwrap_or(picture);
                if let Some(photo) = wallpaper.thumbnail(picture) {
                    newtab::paint_thumbnail(
                        painter,
                        rect,
                        radius,
                        palette,
                        NewTabBackground::CustomImage,
                        Some(&photo),
                    );
                }
            },
            Self::Add => {
                painter.rect(
                    rect,
                    radius,
                    palette.text.gamma_multiply(0.05),
                    Stroke::new(1.0, palette.text.gamma_multiply(0.20)),
                    StrokeKind::Inside,
                );
                let middle = Rect::from_center_size(rect.center(), vec2(20.0, 20.0));
                if wallpaper.busy {
                    egui::Spinner::new()
                        .color(palette.accent_ink())
                        .paint_at(ui, middle);
                } else {
                    icons::draw_icon(painter, middle, Icon::Plus, palette.text_muted);
                }
            },
        }
    }
}

/// Every backdrop, group by group, and under the pictures the editor while
/// one of them is being changed.
pub(crate) fn gallery(
    ui: &mut Ui,
    chrome: &mut ChromeContext,
    palette: &Palette,
    actions: &mut Vec<UiAction>,
) {
    const GAP: f32 = 8.0;
    let room = ui.available_width();
    // Narrow enough that Settings fits the six animated ones in one row.
    let columns = ((room + GAP) / (92.0 + GAP)).floor().clamp(2.0, 6.0);
    let columns = if room >= 265.0 {
        columns.max(3.0)
    } else {
        columns
    };
    let width = (room - (columns - 1.0) * GAP) / columns;
    for group in Group::ALL {
        ui.add_space(if group == Group::Animated { 2.0 } else { 10.0 });
        caption(ui, palette, group.label());
        let width = if group == Group::Static {
            width.max(122.0).min((room - GAP) / 2.0)
        } else {
            width
        };
        for row in group.choices(chrome.wallpaper).chunks(columns as usize) {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = GAP;
                for choice in row {
                    tile(ui, chrome, palette, choice, width, actions);
                }
            });
        }
        if group == Group::Static && chrome.settings.new_tab_background.uses_window_backdrop() {
            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                ui.label(
                    RichText::new(tr(if chrome.native_glass.vibrancy_available {
                        "newtab-match-window-note"
                    } else {
                        "newtab-match-window-base-note"
                    }))
                    .size(12.0)
                    .color(palette.text_muted),
                );
                if widgets::action_button(
                    ui,
                    palette,
                    Icon::Palette,
                    tr("common-appearance"),
                    false,
                )
                .clicked()
                {
                    actions.push(UiAction::OpenSetting("settings-base"));
                }
            });
        }
    }
    #[cfg(target_os = "macos")]
    crate::aerial::picker::draw(ui, chrome, actions, palette);
    if let Some(draft) = chrome.wallpaper.draft().cloned() {
        ui.add_space(4.0);
        editor(ui, chrome.wallpaper, palette, draft, actions);
    }
    #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
    if chrome.wallpaper.can_generate() {
        ui.add_space(6.0);
        ui.add_enabled_ui(!chrome.wallpaper.busy, |ui| {
            let label = tr("newtab-wallpaper-generate");
            if widgets::label_button(ui, palette, label, 28.0, 22.0, false).clicked() {
                actions.push(UiAction::GenerateWallpaper);
            }
        });
    }
    if let Some(error) = chrome.wallpaper.error {
        ui.add_space(4.0);
        ui.label(
            RichText::new(error.label())
                .size(12.0)
                .color(palette.danger),
        );
    }
}

/// The name of a group, in small capitals.
fn caption(ui: &mut Ui, palette: &Palette, label: &str) {
    let ink = theme::mix(palette.text_muted, palette.text, 0.2);
    ui.label(newtab::small_capitals(label, ink));
    ui.add_space(3.0);
}

fn tile(
    ui: &mut Ui,
    chrome: &mut ChromeContext,
    palette: &Palette,
    choice: &Choice,
    width: f32,
    actions: &mut Vec<UiAction>,
) {
    let picture = vec2(width, (width * 0.58).round());
    let (bounds, response) = ui.allocate_exact_size(picture + vec2(0.0, 21.0), Sense::click());
    let at = Rect::from_min_size(bounds.min, picture).shrink(2.0);
    let edge = palette.corner(Tier::Row);
    let radius = edge - CornerRadius::same(1);
    let selected = choice.chosen(chrome);
    choice.paint(ui, at, radius, palette, chrome);
    let pointed = response.hovered() || response.has_focus();
    widgets::outline(ui, at.expand(1.0), f32::from(edge.nw), 0.0);
    if selected || pointed {
        ui.painter().rect_stroke(
            at.expand(1.5),
            edge,
            Stroke::new(
                if selected { 2.0 } else { 1.2 },
                palette
                    .accent
                    .gamma_multiply(if selected { 1.0 } else { 0.55 }),
            ),
            StrokeKind::Inside,
        );
    }
    if selected {
        let centre = at.right_top() + vec2(-11.0, 11.0);
        ui.painter().circle_filled(centre, 8.0, palette.accent);
        icons::draw_icon(
            ui.painter(),
            Rect::from_center_size(centre, vec2(11.0, 11.0)),
            Icon::Check,
            palette.ink_on(palette.accent).0,
        );
    }
    let label = choice.label();
    let mut job = egui::text::LayoutJob::simple_singleline(
        label.to_owned(),
        egui::FontId::proportional(12.0),
        palette.text,
    );
    job.wrap = egui::text::TextWrapping::truncate_at_width(width - 6.0);
    let name = ui.painter().layout_job(job);
    ui.painter().galley(
        pos2(
            bounds.left() + 3.0,
            bounds.bottom() - 10.0 - name.size().y * 0.5,
        ),
        name,
        palette.text,
    );
    response
        .widget_info(|| egui::WidgetInfo::selected(egui::Role::RadioButton, true, selected, label));
    if let Choice::Kept(picture) = choice
        && (selected || ui.rect_contains_pointer(bounds) || response.has_focus())
        && pencil(ui, palette, at, picture)
    {
        actions.push(UiAction::Backdrop(Change::Edit(picture.id)));
    }
    if response
        .on_hover_cursor(CursorIcon::PointingHand)
        .on_hover_text(label)
        .clicked()
    {
        choice.choose(chrome, actions);
        ui.ctx().request_repaint();
    }
}

/// The button on a picture that opens its editor.
fn pencil(ui: &Ui, palette: &Palette, tile: Rect, picture: &Picture) -> bool {
    let at = Rect::from_center_size(tile.right_bottom() - vec2(14.0, 14.0), vec2(22.0, 22.0));
    let label = l10n::message(
        "newtab-backdrops-edit",
        [("name", picture.title().to_owned().into())],
    );
    let response = ui
        .interact(
            at,
            Id::unique(("heion_backdrop_edit", picture.id)),
            Sense::click(),
        )
        .on_hover_cursor(CursorIcon::PointingHand);
    let fill = if response.hovered() || response.has_focus() {
        palette.accent
    } else {
        Color32::from_black_alpha(150)
    };
    let under = Rect::from_center_size(at.center(), vec2(22.0, 22.0));
    ui.painter()
        .rect_filled(under, palette.rounding(Tier::Pill, under), fill);
    icons::draw_icon(
        ui.painter(),
        Rect::from_center_size(at.center(), vec2(12.0, 12.0)),
        Icon::Pencil,
        palette.ink_on(fill.to_opaque()).0,
    );
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &label));
    response.on_hover_text(label).clicked()
}

/// Change how one picture is shown, seeing it behind the page meanwhile.
fn editor(
    ui: &mut Ui,
    wallpaper: &State,
    palette: &Palette,
    was: Picture,
    actions: &mut Vec<UiAction>,
) {
    let asking = Id::unique("heion_backdrop_delete");
    let mut picture = was.clone();
    egui::Frame::NONE
        .fill(palette.text.gamma_multiply(0.045))
        .stroke(Stroke::new(1.0, palette.text.gamma_multiply(0.10)))
        .corner_radius(palette.corner(Tier::Field))
        .inner_margin(12)
        .show(ui, |ui| {
            if let Some(photo) = wallpaper.thumbnail(&picture) {
                placing(ui, palette, &photo, &mut picture.focus);
                ui.add_space(8.0);
            }
            crate::overlay_glass::text_field(
                ui,
                egui::TextEdit::singleline(&mut picture.name)
                    .hint_text(tr("newtab-backdrops-name"))
                    .char_limit(60)
                    .desired_width(f32::INFINITY),
            );
            ui.add_space(10.0);
            let percent = |value: f32| format!("{:.0}%", value * 100.0);
            settings_page::tuning(
                ui,
                palette,
                tr("newtab-backdrops-dim"),
                &mut picture.dim,
                0.0..=Picture::DARKEST,
                percent,
            );
            ui.add_space(4.0);
            settings_page::tuning(
                ui,
                palette,
                tr("newtab-backdrops-blur"),
                &mut picture.blur,
                0.0..=1.0,
                percent,
            );
            ui.add_space(10.0);
            let sure = ui
                .ctx()
                .data(|data| data.get_temp::<u64>(asking) == Some(was.id));
            let button = |ui: &mut Ui, label: &str, chief: bool| {
                widgets::label_button(ui, palette, label, 28.0, 22.0, chief).clicked()
            };
            if sure {
                ui.label(
                    RichText::new(l10n::message(
                        "newtab-backdrops-delete-sure",
                        [("name", was.title().to_owned().into())],
                    ))
                    .size(12.0)
                    .color(palette.text),
                );
                ui.add_space(6.0);
                ui.horizontal_wrapped(|ui| {
                    if ui
                        .press_if(
                            true,
                            egui::Button::new(
                                RichText::new(tr("newtab-backdrops-delete"))
                                    .color(settings_page::danger_ink(palette)),
                            )
                            .fill(palette.danger)
                            .min_size(vec2(0.0, 28.0)),
                        )
                        .clicked()
                    {
                        ui.ctx().data_mut(|data| data.remove::<u64>(asking));
                        actions.push(UiAction::Backdrop(Change::Delete(was.id)));
                    }
                    if button(ui, tr("newtab-backdrops-keep"), false) {
                        ui.ctx().data_mut(|data| data.remove::<u64>(asking));
                    }
                });
                return;
            }
            ui.horizontal_wrapped(|ui| {
                if button(ui, tr("common-save"), true) {
                    actions.push(UiAction::Backdrop(Change::Save));
                }
                if button(ui, tr("common-cancel"), false) {
                    actions.push(UiAction::Backdrop(Change::Cancel));
                }
                ui.add_enabled_ui(!wallpaper.busy, |ui| {
                    if button(ui, tr("newtab-backdrops-replace"), false) {
                        actions.push(UiAction::Backdrop(Change::Replace(was.id)));
                    }
                });
                if button(ui, tr("newtab-backdrops-delete"), false) {
                    ui.ctx().data_mut(|data| data.insert_temp(asking, was.id));
                }
            });
        });
    if picture != was {
        // Before anything the buttons asked for.
        actions.insert(0, UiAction::Backdrop(Change::Try(picture)));
        ui.ctx().request_repaint();
    }
}

/// The whole picture, with the part of it the window has room for lit. The
/// lit part is dragged to where it should be.
fn placing(ui: &mut Ui, palette: &Palette, photo: &Photo, focus: &mut [f32; 2]) {
    let size = photo.texture.resolution_vec2();
    let room = vec2(ui.available_width(), 150.0);
    let fitted = size * (room / size).min_elem();
    let (slot, _) = ui.allocate_exact_size(vec2(room.x, fitted.y), Sense::hover());
    let at = Rect::from_center_size(slot.center(), fitted);
    let page = ui.ctx().content_rect().size();
    let part = in_view(size, page, *focus).size();
    let response = crop_handle(ui, at, part, focus);
    let view = in_view(size, page, *focus);
    let lit = Rect::from_min_max(
        at.lerp_inside(view.min.to_vec2()),
        at.lerp_inside(view.max.to_vec2()),
    );
    let radius = palette.corner(Tier::Control);
    let everything = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
    ui.painter().add(
        egui::epaint::RectShape::filled(at, radius, Color32::from_gray(90))
            .with_texture(photo.texture.id(), everything),
    );
    ui.painter().add(
        egui::epaint::RectShape::filled(lit, radius, Color32::WHITE)
            .with_texture(photo.texture.id(), view),
    );
    ui.painter().rect_stroke(
        lit,
        radius,
        Stroke::new(1.5, palette.accent),
        StrokeKind::Inside,
    );
    if let Some(response) = response {
        if response.has_focus() {
            // The photo can be any colour, even the current accent.
            ui.painter().rect_stroke(
                lit,
                radius,
                Stroke::new(1.5, Color32::BLACK),
                StrokeKind::Outside,
            );
            ui.painter().rect_stroke(
                lit,
                radius,
                Stroke::new(1.5, Color32::WHITE),
                StrokeKind::Inside,
            );
        }
        ui.add_space(4.0);
        ui.label(
            RichText::new(tr("newtab-backdrops-place"))
                .size(11.5)
                .color(palette.text_muted),
        );
    }
}

/// A cover crop only overflows along one axis. Keep the other coordinate
/// intact for a window with a different shape. No crop means no Tab stop.
fn crop_handle(
    ui: &Ui,
    at: Rect,
    part: egui::Vec2,
    focus: &mut [f32; 2],
) -> Option<egui::Response> {
    use egui::accesskit::Action;
    if part.min_elem() >= 0.995 {
        return None;
    }
    let axis = usize::from(part.y < part.x);
    let response = ui
        .interact(
            at,
            Id::unique("heion_backdrop_focus"),
            Sense::click_and_drag(),
        )
        .on_hover_cursor(CursorIcon::Grab);
    let position = &mut focus[axis];
    if let Some(pointer) = response.interact_pointer_pos() {
        let along = (pointer[axis] - at.min[axis]) / at.size()[axis].max(1.);
        *position = ((along - part[axis] * 0.5) / (1. - part[axis])).clamp(0., 1.);
    } else {
        let mut steps = ui.input(|input| {
            let count = |action| input.num_accesskit_action_requests(response.id, action) as f32;
            count(Action::Increment) - count(Action::Decrement)
        });
        if response.has_focus() {
            steps += crate::widgets::arrow_steps(ui)[axis];
        }
        *position = (*position + 0.05 * steps).clamp(0., 1.);
    }
    response.widget_info(|| {
        egui::WidgetInfo::slider(
            true,
            f64::from(*position * 100.).round(),
            tr("newtab-backdrops-place"),
        )
    });
    Some(response)
}

#[test]
fn photo_arrows_only_change_the_cropped_axis() {
    use egui::Key::{ArrowDown, ArrowRight, Tab};
    let ctx = egui::Context::default();
    let mut focus = [0.98, 0.5];
    let mut press = |key, part| {
        let mut input = egui::RawInput::default();
        input.events.push(egui::Event::Key {
            key,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
            physical_key: None,
        });
        ctx.run_ui(input, |ui| {
            let at = Rect::from_min_size(pos2(20., 20.), vec2(160., 90.));
            assert_eq!(
                crop_handle(ui, at, part, &mut focus).is_some(),
                part.min_elem() < 0.995
            );
        })
        .textures_delta
        .clear();
        focus
    };
    let wide = vec2(0.7, 1.);
    let tall = vec2(1., 0.6);
    press(Tab, wide);
    assert_eq!(press(ArrowDown, wide), [0.98, 0.5]);
    assert_eq!(press(ArrowRight, wide), [1., 0.5]);
    assert_eq!(press(ArrowDown, tall), [1., 0.55]);
    assert_eq!(press(ArrowDown, vec2(1., 1.)), [1., 0.55]);
}
