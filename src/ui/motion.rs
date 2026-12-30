//! Row motion shared by the sidebar's tab list and the History and Downloads
//! pages: rows that appear grow in, rows whose place changes slide there.
//!
//! Every duration comes from the palette's animation time, which is zero
//! under Reduce Motion, so each of these settles at once there.

use std::collections::HashSet;
use std::hash::Hash;
use std::sync::Arc;

use egui::{Context, Id};

use crate::glass;

/// Note which items of a list are new since the last frame, so their rows can
/// grow in with [`intro`]. Returns the items that have gone.
///
/// Everything present the first time a list is seen counts as already there,
/// so a restored session or a page being opened appears at once rather than
/// unfolding row by row.
pub(super) fn note_items<T>(
    ctx: &Context,
    list: Id,
    items: impl IntoIterator<Item = T, IntoIter: Clone>,
) -> Vec<T>
where
    T: Hash + Eq + Copy + std::fmt::Debug + Send + Sync + 'static,
{
    let known_id = list.with("known");
    let known = ctx.data(|data| data.get_temp::<Arc<[T]>>(known_id));
    let items = items.into_iter();
    // Tab and download IDs are unique. On an ordinary repaint compare them
    // in place, without building a fresh hash table for every open tab.
    if let Some(previous) = &known
        && items.clone().eq(previous.iter().copied())
    {
        return Vec::new();
    }
    let current: Arc<[T]> = items.collect();
    let mut gone = Vec::new();
    if let Some(known) = known {
        let mut previous: HashSet<_> = known.iter().copied().collect();
        let now = ctx.input(|input| input.time);
        ctx.data_mut(|data| {
            for &item in current.iter() {
                if !previous.remove(&item) {
                    data.insert_temp(intro_id(list, item), now);
                }
            }
            // A hidden row may disappear without ever drawing its intro.
            for item in previous {
                data.remove::<f64>(intro_id(list, item));
                gone.push(item);
            }
        });
    }
    ctx.data_mut(|data| data.insert_temp(known_id, current));
    gone
}

pub(super) fn intro_id(list: Id, item: impl Hash + std::fmt::Debug) -> Id {
    list.with(("intro", item))
}

/// How far a row noted by [`note_items`] has grown in, eased, from 0 to 1.
pub(super) fn intro(ctx: &Context, id: Id, duration: f32) -> f32 {
    let Some(started) = ctx.data(|data| data.get_temp::<f64>(id)) else {
        return 1.0;
    };
    let t = if duration > 0.0 {
        ((ctx.input(|input| input.time) - started) / f64::from(duration)).clamp(0.0, 1.0)
    } else {
        1.0
    };
    if t >= 1.0 {
        ctx.data_mut(|data| data.remove::<f64>(id));
    } else {
        ctx.request_repaint();
    }
    glass::ease_out(t as f32)
}

/// How far to draw a row from its laid-out place, so a row whose place in the
/// list changed slides there instead of jumping.
///
/// `place` is measured from the top of the list's content, which moves with
/// scrolling, so scrolling never reads as motion. A row seen for the first
/// time starts where it is.
pub(super) fn slide(ctx: &Context, id: Id, place: f32, duration: f32) -> f32 {
    let shown = ctx.animate_value_with_time(id, place, duration);
    if (shown - place).abs() > 0.5 {
        shown - place
    } else {
        0.0
    }
}

/// Keep the active marker's velocity when a second tab switch interrupts
/// the first. Only the marker needs a track, never every row in the list.
pub(super) fn active_marker(ctx: &Context, id: Id, place: f32, duration: f32) -> f32 {
    use rune_motion::{Spring, SpringTrack};

    let now = ctx.input(|i| i.time);
    let (shown, _, moving) = ctx.data_mut(|data| {
        let track = data.get_temp_mut_or_insert_with(id, || SpringTrack::at_rest(place));
        if duration <= 0.0 {
            *track = SpringTrack::at_rest(place);
        } else if track.target() != place {
            track.retarget(now, place, Spring::try_new(duration, 0.0), 0.25);
        }
        track.sample_and_settle(now)
    });
    if moving {
        ctx.request_repaint();
    }
    shown - place
}

/// How far a row that has gone has faded out, from 0 to 1, or `None` once it
/// has finished.
pub(super) fn outro(ctx: &Context, started: f64, duration: f32) -> Option<f32> {
    if duration <= 0.0 {
        return None;
    }
    let t = ((ctx.input(|input| input.time) - started) / f64::from(duration)) as f32;
    if t >= 1.0 {
        return None;
    }
    ctx.request_repaint();
    Some(glass::ease_out(t.max(0.0)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rows_grow_in_only_after_the_first_sight_of_a_list() {
        let ctx = Context::default();
        let list = Id::unique("test_list");
        let gone = note_items(&ctx, list, [1_u64, 2]);
        assert!(gone.is_empty());
        // Present from the start: shown at once.
        assert_eq!(intro(&ctx, intro_id(list, 1_u64), 0.2), 1.0);

        let gone = note_items(&ctx, list, [2_u64, 3]);
        assert_eq!(gone, vec![1]);
        // Added since: starts from nothing.
        assert!(intro(&ctx, intro_id(list, 3_u64), 0.2) < 1.0);
        assert_eq!(intro(&ctx, intro_id(list, 2_u64), 0.2), 1.0);
    }

    #[test]
    fn repaint_and_reorder_keep_rows_and_drop_unseen_intros_on_close() {
        let ctx = Context::default();
        let list = Id::unique("hidden_rows");
        let timestamp = |item: u64| ctx.data(|data| data.get_temp::<f64>(intro_id(list, item)));
        note_items(&ctx, list, [1_u64, 2]);
        note_items(&ctx, list, [1_u64, 2, 3]);
        let started = timestamp(3);
        assert!(started.is_some());
        for order in [[1_u64, 2, 3], [3, 1, 2]] {
            assert!(note_items(&ctx, list, order).is_empty());
            assert_eq!(timestamp(1), None);
            assert_eq!(timestamp(3), started);
        }
        assert_eq!(note_items(&ctx, list, [1_u64, 2]), vec![3]);
        assert_eq!(timestamp(3), None);
    }

    #[test]
    fn marker_can_reverse_mid_flight_and_settles_without_drift() {
        let ctx = Context::default();
        let id = Id::unique("marker");
        let sample = |time, place, duration| {
            let input = egui::RawInput {
                time: Some(time),
                ..Default::default()
            };
            let mut shown = 0.0;
            let mut output = ctx.run_ui(input, |ui| {
                shown = place + active_marker(ui.ctx(), id, place, duration);
            });
            output.textures_delta.clear();
            shown
        };
        assert_eq!(sample(0.0, 0., 0.2), 0.);
        assert_eq!(sample(0.1, 80., 0.2), 0.);
        let mid = sample(0.15, 80., 0.2);
        assert!(mid > 0. && mid < 80.);
        assert!((sample(0.15, 0., 0.2) - mid).abs() < 0.001);
        assert_eq!(sample(1.0, 0., 0.2), 0.);
        assert_eq!(sample(1.1, 80., 0.2), 0.);
        assert_eq!(sample(1.15, 80., 0.0), 80.);
        assert_eq!(sample(1.2, 80., 0.2), 80.);
    }

    #[test]
    fn reduce_motion_settles_at_once() {
        let ctx = Context::default();
        let list = Id::unique("test_list_reduced");
        note_items(&ctx, list, [1_u64]);
        note_items(&ctx, list, [1_u64, 2]);
        assert_eq!(intro(&ctx, intro_id(list, 2_u64), 0.0), 1.0);
        assert_eq!(outro(&ctx, 0.0, 0.0), None);
        assert_eq!(slide(&ctx, list.with("place"), 40.0, 0.0), 0.0);
    }
}
