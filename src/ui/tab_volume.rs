//! The speaker on a tab, and the volume slider it opens into.
//!
//! It opens in place like the zoom figure in the address field. The speaker
//! stays under the pointer and becomes the mute button, so a second click
//! mutes the tab. A click anywhere else folds the slider up.

use super::*;
use crate::state::TabSound;

const HEIGHT: f32 = 24.0;
/// The open control, from the far end of the slider to that of the speaker.
const WIDTH: f32 = 128.0;
/// From the groove to the open end, and to the speaker.
const PAD: f32 = 12.0;
const GAP: f32 = 8.0;
const KNOB: f32 = 6.0;
/// One press of an arrow key.
const STEP: f32 = 0.05;

/// The tab a speaker belongs to.
#[derive(Clone, Copy)]
pub(super) struct Source<'a> {
    /// One for each place, since a tab can be listed in more than one.
    pub(super) id: Id,
    pub(super) tab: TabId,
    pub(super) title: &'a str,
    pub(super) sound: TabSound,
    /// Whether it has a speaker, because it can be heard or is muted.
    pub(super) shown: bool,
    /// Whether some tab is being dragged, which leaves the pointer busy.
    pub(super) dragging: bool,
}

/// The speaker with an open slider, and the last frame that drew it. When its
/// row is gone, with a closed sidebar or another Space, the slider is too.
#[derive(Clone, Copy)]
struct Open {
    speaker: Id,
    frame: u64,
}

fn open_id() -> Id {
    Id::unique("heion_tab_volume")
}

fn is_open(ctx: &egui::Context, speaker: Id) -> bool {
    let frame = ctx.cumulative_frame_nr();
    ctx.data(|data| data.get_temp::<Open>(open_id()))
        .is_some_and(|open| open.speaker == speaker && open.frame + 1 >= frame)
}

/// Fold up the open slider, for a click that egui does not hear of.
pub(super) fn close(ctx: &egui::Context) {
    ctx.data_mut(|data| data.remove::<Open>(open_id()));
}

/// How far open the slider is, 0 to 1.
pub(super) fn openness(ctx: &egui::Context, speaker: Id, palette: &Palette) -> f32 {
    glass::ease_out(ctx.animate_bool_with_time(
        speaker.with("open"),
        is_open(ctx, speaker),
        palette.material.animation * 1.3,
    ))
}

/// A wave for each part of the range, and a cross for silence.
pub(super) fn speaker_icon(sound: TabSound) -> Icon {
    WAVES[waves(sound)]
}

/// Drawn round the same loudspeaker, which stays put while they change.
const WAVES: [Icon; 4] = [
    Icon::SpeakerX,
    Icon::SpeakerNone,
    Icon::SpeakerLow,
    Icon::Speaker,
];

fn waves(sound: TabSound) -> usize {
    if sound.muted {
        0
    } else {
        1 + ((sound.level * 3.0) as usize).min(2)
    }
}

/// The sound at this point of the slider. Its silent end mutes the tab and
/// keeps the level from `before` for when it is turned on again.
fn sound_at(level: f32, before: f32) -> TabSound {
    let level = (level.clamp(0.0, 1.0) * 100.0).round() / 100.0;
    let muted = level == 0.0;
    TabSound {
        level: if muted { before } else { level },
        muted,
    }
}

pub(super) fn shown_level(sound: TabSound) -> f32 {
    if sound.muted { 0.0 } else { sound.level }
}

/// A tab's speaker for one frame, with its slider while that is open.
pub(super) struct Speaker {
    /// The button alone, or the button with its slider.
    pub(super) rect: Rect,
    pub(super) button: egui::Response,
    slider: Option<egui::Response>,
    groove: Rect,
    sound: TabSound,
    open: f32,
}

impl Speaker {
    /// Lay the control out and let it be used. `place` is where the button
    /// stands, and `room` how far the open control may reach beside it.
    pub(super) fn new(
        ui: &Ui,
        source: Source<'_>,
        place: Rect,
        room: egui::Rangef,
        palette: &Palette,
        actions: &mut Vec<UiAction>,
    ) -> Option<Self> {
        let ctx = ui.ctx();
        let id = source.id;
        let t = openness(ctx, id, palette);
        let was_open = is_open(ctx, id);
        if !cfg!(servo_tab_volume) || (!source.shown && t == 0.0) {
            return None;
        }

        // The slider grows out to the side with more room.
        let to_left = place.right() - room.min >= room.max - place.left();
        let (near, far) = if to_left {
            let right = place.right() + 1.0;
            ((right - WIDTH).max(room.min), right)
        } else {
            let left = place.left() - 1.0;
            (left, (left + WIDTH).min(room.max))
        };
        let mid = place.center().y;
        let full = Rect::from_x_y_ranges(near..=far, mid - HEIGHT / 2.0..=mid + HEIGHT / 2.0);
        let rect = place.lerp_towards(&full, t);
        let mut track = rect;
        let groove = if to_left {
            track.set_right(place.left().max(rect.left()));
            track.left() + PAD..=track.right() - GAP
        } else {
            track.set_left(place.right().min(rect.right()));
            track.left() + GAP..=track.right() - PAD
        };
        let groove = Rect::from_x_y_ranges(
            *groove.start()..=groove.end().max(*groove.start()),
            mid - 2.0..=mid + 2.0,
        );

        let mut sound = source.sound;
        let slider = was_open.then(|| {
            let slider = ui.interact(track, id.with("slider"), Sense::click_and_drag());
            adjust(ui, &slider, groove, &mut sound, source.title);
            slider
        });

        // Capture drag as well as click so a press on the button cannot
        // start dragging the tab underneath it.
        let button = ui.interact(place, id, Sense::click_and_drag());
        let mut open = was_open;
        if button.clicked() && !source.dragging {
            if was_open {
                sound.muted = !sound.muted;
            } else {
                open = true;
                if button.has_focus() {
                    ctx.memory_mut(|memory| memory.request_focus(id.with("slider")));
                }
            }
        }
        if let Some(slider) = &slider {
            open = stays_open(ui, rect, &button, slider);
        }
        if open {
            let open = Open {
                speaker: id,
                frame: ctx.cumulative_frame_nr(),
            };
            ctx.data_mut(|data| data.insert_temp(open_id(), open));
        } else if was_open {
            close(ctx);
        }
        if open != was_open {
            ctx.request_repaint();
        }
        if sound != source.sound {
            actions.push(UiAction::SetTabSound(source.tab, sound));
        }

        let speaker = Self {
            rect,
            button,
            slider,
            groove,
            sound,
            open: t,
        };
        speaker.name(ui, source, palette, was_open);
        Some(speaker)
    }

    fn name(&self, ui: &Ui, source: Source<'_>, palette: &Palette, open: bool) {
        let label = if open {
            tr(mute_label(self.sound)).to_owned()
        } else if self.sound.muted {
            tr("sidebar-muted-adjust").to_owned()
        } else {
            let level = format!("{}%", (self.sound.level * 100.0).round());
            crate::l10n::message("sidebar-volume-adjust", [("volume", level.into())])
        };
        self.button.widget_info(|| {
            egui::WidgetInfo::labeled(
                egui::Role::Button,
                true,
                format!("{label} · {}", source.title),
            )
        });
        if !source.dragging && ui.is_rect_visible(self.button.rect) {
            let button = self.button.clone();
            let button = button.on_hover_cursor(CursorIcon::PointingHand);
            crate::overlay_glass::tooltip(button, palette, label);
        }
    }

    pub(super) fn hovered(&self) -> bool {
        self.button.hovered() || self.slider.as_ref().is_some_and(egui::Response::hovered)
    }

    pub(super) fn is_folded(&self) -> bool {
        self.open == 0.0
    }

    /// Draw it in the ink of the row it stands on.
    pub(super) fn paint(&self, ui: &Ui, palette: &Palette, ink: Color32) {
        let painter = ui.painter();
        let ctx = ui.ctx();
        let duration = palette.material.animation;
        let id = self.button.id;
        if self.open > 0.0 {
            let radius = palette.rounding(Tier::Pill, self.rect);
            painter.rect_filled(self.rect, radius, ink.gamma_multiply(0.12 * self.open));
            // Follow the pointer at once, and glide when the mute button is used.
            let held = self
                .slider
                .as_ref()
                .is_some_and(egui::Response::is_pointer_button_down_on);
            let level = ctx.animate_value_with_time(
                id.with("level"),
                shown_level(self.sound),
                if held { 0.0 } else { duration },
            );
            let mut painter = painter.with_clip_rect(self.rect.intersect(ui.clip_rect()));
            painter.multiply_opacity(((self.open - 0.4) / 0.6).clamp(0.0, 1.0));
            let hover = self.slider.as_ref().map_or(0.0, |slider| {
                glass::ease_out(ctx.animate_bool_with_time(
                    id.with("grip"),
                    slider.hovered() || held || slider.has_focus(),
                    duration.min(0.12),
                ))
            });
            let empty = ink.gamma_multiply(0.24);
            crate::widgets::paint_slider(&painter, self.groove, empty, level, KNOB, palette, hover);
            if let Some(slider) = self.slider.as_ref().filter(|slider| slider.has_focus()) {
                icons::paint_focus(ui, palette, slider.rect.shrink(1.0), Tier::Pill);
            }
        }

        let hover = glass::ease_out(ctx.animate_bool_with_time(
            id.with("hover"),
            self.button.hovered() || self.button.has_focus(),
            duration,
        ));
        let place = self.button.rect;
        if hover > 0.0 {
            painter.circle_filled(place.center(), 11.0, ink.gamma_multiply(0.12 * hover));
        }
        paint_speaker(painter, place.shrink(3.5), id, self.sound, ink, duration);
        if self.button.has_focus() {
            icons::paint_focus(ui, palette, place, Tier::Control);
        }
    }
}

/// The waves come and go one after another, around a loudspeaker that stays.
fn paint_speaker(
    painter: &egui::Painter,
    rect: Rect,
    id: Id,
    sound: TabSound,
    ink: Color32,
    duration: f32,
) {
    let target = waves(sound);
    let at = painter
        .ctx()
        .animate_value_with_time(id.with("waves"), target as f32, duration * 0.8);
    if at == target as f32 {
        icons::draw_icon(painter, rect, WAVES[target], ink);
        return;
    }
    for (icon, there) in [
        (Icon::SpeakerNone, 1.0),
        (Icon::SpeakerX, 1.0 - at),
        (Icon::SpeakerLow, at - 1.0),
        (Icon::Speaker, at - 2.0),
    ] {
        if there > 0.0 {
            icons::draw_icon(painter, rect, icon, ink.gamma_multiply(there.min(1.0)));
        }
    }
}

/// Move the slider with the pointer, the arrow keys, or a screen reader.
/// Shared by the tab speaker and the silent examples on the Updates page.
pub(super) fn adjust(
    ui: &Ui,
    slider: &egui::Response,
    groove: Rect,
    sound: &mut TabSound,
    title: &str,
) {
    slide(ui, slider, groove, sound);
    slider.widget_info(|| {
        egui::WidgetInfo::slider(
            true,
            f64::from(shown_level(*sound) * 100.0).round(),
            format!("{} · {}", tr("sidebar-tab-volume"), title),
        )
    });
    slider.clone().on_hover_cursor(CursorIcon::ResizeHorizontal);
}

fn slide(ui: &Ui, slider: &egui::Response, groove: Rect, sound: &mut TabSound) {
    let ctx = ui.ctx();
    let start = slider.id.with("start");
    if slider.is_pointer_button_down_on()
        && let Some(pos) = slider.interact_pointer_pos()
    {
        let before = ctx.data_mut(|data| *data.get_temp_mut_or(start, sound.level));
        let along = (pos.x - groove.left()) / groove.width().max(1.0);
        *sound = sound_at(along, before);
        return;
    }
    ctx.data_mut(|data| data.remove::<f32>(start));

    let focused = slider.has_focus();
    if focused {
        ctx.memory_mut(|memory| {
            memory.set_focus_lock_filter(
                slider.id,
                egui::EventFilter {
                    horizontal_arrows: true,
                    vertical_arrows: true,
                    ..Default::default()
                },
            );
        });
    }
    let steps = ui.input(|input| {
        use egui::accesskit::Action;
        let asked = |action| input.num_accesskit_action_requests(slider.id, action);
        let mut up = asked(Action::Increment);
        let mut down = asked(Action::Decrement);
        if focused {
            up += input.num_presses(Key::ArrowRight) + input.num_presses(Key::ArrowUp);
            down += input.num_presses(Key::ArrowLeft) + input.num_presses(Key::ArrowDown);
        }
        up as f32 - down as f32
    });
    if steps != 0.0 {
        *sound = sound_at(shown_level(*sound) + steps * STEP, sound.level);
    }
}

/// A press elsewhere, Escape, or moving on with the keyboard folds it up.
fn stays_open(ui: &Ui, rect: Rect, button: &egui::Response, slider: &egui::Response) -> bool {
    let ctx = ui.ctx();
    let (pressed_outside, escape) = ui.input(|input| {
        let outside = input
            .pointer
            .interact_pos()
            .is_some_and(|pos| !rect.contains(pos));
        (
            input.pointer.any_pressed() && outside,
            input.key_pressed(Key::Escape),
        )
    });
    let left = button.lost_focus() || slider.lost_focus();
    if escape {
        if left {
            ctx.memory_mut(|memory| memory.request_focus(button.id));
        }
        return false;
    }
    let focused = ctx.memory(egui::Memory::focused);
    let moved_on = left && focused.is_some_and(|id| id != button.id && id != slider.id);
    !pressed_outside && !moved_on
}

/// Where a slider has no room it opens above its surroundings, out of a badge
/// of this fill and ink. A folded speaker is left to the caller to paint.
pub(super) fn over(
    ui: &Ui,
    source: Source<'_>,
    place: Rect,
    (fill, ink): (Color32, Color32),
    palette: &Palette,
    actions: &mut Vec<UiAction>,
) -> Option<Speaker> {
    let ctx = ui.ctx();
    let room = ui.clip_rect().x_range();
    if openness(ctx, source.id, palette) == 0.0 || !ui.is_rect_visible(place) {
        return Speaker::new(ui, source, place, room, palette, actions);
    }
    // As wide as the control can get either way, so it never outgrows its area.
    let bounds = place.expand2(vec2(WIDTH, 4.0));
    egui::Area::new(source.id.with("area"))
        .order(egui::Order::Foreground)
        .fixed_pos(bounds.min)
        .constrain(false)
        .fade_in(false)
        .show(ctx, |ui| {
            ui.set_clip_rect(ctx.content_rect());
            let surface = crate::overlay_glass::Surface::begin(ui);
            let speaker = Speaker::new(ui, source, place, room, palette, actions)?;
            let t = speaker.open;
            let radius = palette.rounding(Tier::Pill, speaker.rect);
            if surface.is_native() {
                // Dim what the glass lets through, such as another speaker.
                let tint = palette.bg.gamma_multiply(0.5);
                let fill = fill.lerp_to_gamma(tint, t);
                ui.painter().rect_filled(speaker.rect, radius, fill);
            } else {
                ui.painter().rect(
                    speaker.rect,
                    radius,
                    fill.lerp_to_gamma(palette.surface, t),
                    Stroke::new(1.0, palette.border.gamma_multiply(t)),
                    StrokeKind::Inside,
                );
            }
            speaker.paint(ui, palette, theme::mix(ink, palette.text, t));
            surface.finish(ui, speaker.rect, crate::overlay_glass::Role::Pill);
            Some(speaker)
        })
        .inner
}

pub(super) fn mute_label(sound: TabSound) -> &'static str {
    if sound.muted {
        "sidebar-unmute-tab"
    } else {
        "sidebar-mute-tab"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_speaker_gains_waves_with_the_volume() {
        let icon = |level, muted| speaker_icon(TabSound { level, muted });
        assert_eq!(icon(1.0, true), Icon::SpeakerX);
        assert_eq!(icon(0.01, false), Icon::SpeakerNone);
        assert_eq!(icon(0.33, false), Icon::SpeakerNone);
        assert_eq!(icon(0.34, false), Icon::SpeakerLow);
        assert_eq!(icon(0.66, false), Icon::SpeakerLow);
        assert_eq!(icon(0.67, false), Icon::Speaker);
        assert_eq!(icon(1.0, false), Icon::Speaker);
    }

    #[test]
    fn sliding_to_silence_mutes_and_remembers_the_level() {
        let silent = sound_at(-0.2, 0.8);
        assert_eq!((silent.level, silent.muted), (0.8, true));
        assert_eq!(shown_level(silent), 0.0);
        let back = sound_at(0.404, 0.8);
        assert_eq!((back.level, back.muted), (0.4, false));
        assert_eq!(sound_at(1.7, 0.8), TabSound::default());
    }
}
