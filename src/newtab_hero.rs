//! What the new tab page is built round: a clock large enough to read across
//! a room, the date and a greeting, and where they and the cards go.
//!
//! There are three arrangements. The page is one centred column, with the
//! cards along its foot. Over the fjord that column stands in the open sky, set
//! plainly, and the land keeps below it. Over the wave, where there is room,
//! the clock and the search field stand on the left and the cards gather on
//! the right, over the hills.

use egui::epaint::text::VariationCoords;
use egui::text::{LayoutJob, TextFormat};
use egui::{Color32, FontFamily, FontId, Galley, Id, Pos2, Rect, Ui, Vec2, pos2, vec2};
use std::sync::Arc;

use crate::glass;
use crate::l10n::text as tr;
use crate::scene::{Look, Moment};
use crate::theme::Palette;

/// The family the clock is set in, registered with the rest of the fonts.
pub(crate) const CLOCK_FAMILY: &str = "clock";

/// The line under the clock.
pub(crate) const DATE: f32 = 22.0;
/// Between the clock and the date.
const UNDER_CLOCK: f32 = 10.0;
/// Between the date and the search field.
const UNDER_DATE: f32 = 26.0;
pub(crate) const SEARCH: f32 = 54.0;
/// How much of its own size the clock takes up the page. Digits have no
/// descenders, so a line of them is shorter than a line of text.
const CLOCK_LINE: f32 = 0.80;

/// Where things go on a page of one column, down from the top.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Plan {
    /// The clock's type size.
    pub clock: f32,
    /// Between the header and the clock.
    pub above: f32,
    /// Between the search field and the cards.
    pub below: f32,
    /// How far down the page the planet's edge comes.
    pub rim: f32,
}

/// The least there is above the clock, and below the search field.
const ABOVE: f32 = 12.0;
const BELOW: f32 = 24.0;

impl Plan {
    /// Lay out a page `room` high, with `header` at its top and `cards` of
    /// height at its foot. What is left over goes above the clock and, more
    /// of it, below the search field, where the scene shows. A short page
    /// makes the clock smaller first, and then scrolls.
    pub fn new(room: f32, width: f32, header: f32, cards: f32) -> Self {
        let wanted = clock_size(width.min(room * 1.5) * 0.142, 72.0, 200.0);
        let (clock, spare) = Self::fitted(room, header, cards, wanted);
        let above = ABOVE + spare * 0.40;
        let below = BELOW + spare * 0.60;
        let search_foot = header + above + hero_height(clock);
        let rim = if cards > 0.0 {
            search_foot + (below * 0.46).clamp(20.0, 150.0)
        } else {
            search_foot + (below * 0.42).clamp(20.0, 220.0)
        };
        Self {
            clock,
            above,
            below,
            rim,
        }
    }

    /// The same for a page with a landscape across its lower half: the words
    /// stand in the sky, their middle about a third of the way down.
    pub fn over_land(room: f32, width: f32, header: f32, cards: f32) -> Self {
        const MIDDLE: f32 = 0.34;
        const UNDER_SEARCH: f32 = 28.0;
        let wanted = clock_size((width * 0.14).min(room * 0.17), 72.0, 176.0);
        let (clock, spare) = Self::fitted(room, header, cards, wanted);
        let hero = hero_height(clock);
        let above = (room * MIDDLE - hero * 0.5 - header).clamp(ABOVE, ABOVE + spare);
        Self {
            clock,
            above,
            below: ABOVE + spare + BELOW - above,
            rim: header + above + hero + UNDER_SEARCH,
        }
    }

    /// The clock at `wanted`, or as near it as there is room for, and the
    /// height that leaves over.
    fn fitted(room: f32, header: f32, cards: f32, wanted: f32) -> (f32, f32) {
        let rest = header + ABOVE + UNDER_CLOCK + DATE + UNDER_DATE + SEARCH + BELOW + cards;
        let fits = ((room - rest) / CLOCK_LINE).max(56.0);
        let clock = clock_size(wanted.min(fits), 56.0, 200.0);
        // A point is kept back: each part is rounded on its own as it is laid
        // out, and a page a hair too tall would grow a scroll bar.
        let spare = (room - rest - clock * CLOCK_LINE - 1.0).max(0.0);
        (clock, spare)
    }
}

/// A clock no larger than `size`, in steps. Every size of digit is kept in the
/// font atlas, so dragging the window's edge must not ask for each one.
fn clock_size(size: f32, least: f32, most: f32) -> f32 {
    ((size / 8.0).floor() * 8.0).clamp(least, most)
}

/// From the top of the clock to the foot of the search field.
pub(crate) fn hero_height(clock: f32) -> f32 {
    clock * CLOCK_LINE + UNDER_CLOCK + DATE + UNDER_DATE + SEARCH
}

/// How the clock and what is with it are drawn.
#[derive(Clone, Copy)]
pub(crate) struct Style {
    pub ink: Color32,
    /// Drawn behind the ink over a picture that could be any colour.
    pub shade: Option<Color32>,
    /// The light the digits give off.
    pub glow: Option<Color32>,
    pub weight: f32,
    /// Set from the left edge rather than in the middle.
    pub left: bool,
    /// The digits close together, and under them the date alone, as it is
    /// written.
    pub plain: bool,
}

/// The clock, the date and the greeting. Returns where the search field goes.
pub(crate) fn draw(ui: &Ui, rect: Rect, size: f32, style: Style, moment: &Moment) -> Rect {
    let now = jiff::ZonedDateTime::now();
    ui.ctx()
        .request_repaint_after(std::time::Duration::from_secs((60 - now.second()) as u64));
    let line = Rect::from_min_size(rect.min, vec2(rect.width(), size * CLOCK_LINE));
    digits(
        ui,
        line,
        &now.strftime("%H:%M").to_string(),
        size,
        style,
        moment,
    );
    let date = Rect::from_min_size(
        pos2(rect.left(), line.bottom() + UNDER_CLOCK),
        vec2(rect.width(), DATE),
    );
    caption(ui, date, &now, style, moment);
    Rect::from_min_size(
        pos2(rect.left(), date.bottom() + UNDER_DATE),
        vec2(rect.width(), SEARCH),
    )
}

/// Set `text` in the clock's face at `weight`, for a face that has weights.
pub(crate) fn thin(
    painter: &egui::Painter,
    text: &str,
    size: f32,
    weight: f32,
    ink: Color32,
) -> Arc<Galley> {
    painter.layout_job(set_thin(text, size, weight, ink))
}

/// The same as text to lay out, for a label.
pub(crate) fn set_thin(text: &str, size: f32, weight: f32, ink: Color32) -> LayoutJob {
    LayoutJob::single_section(
        text.to_owned(),
        TextFormat {
            font_id: FontId::new(size, FontFamily::Name(CLOCK_FAMILY.into())),
            color: ink,
            coords: VariationCoords::new([(b"wght", weight), (b"opsz", 96.0)]),
            ..Default::default()
        },
    )
}

/// A word in the clock's face about `centre`, each letter as far into focus as
/// `shown` says.
pub(crate) fn word(
    ui: &Ui,
    centre: Pos2,
    text: &str,
    size: f32,
    style: Style,
    shown: impl Fn(usize) -> f32,
) {
    let spacing = size * 0.045;
    let widths: Vec<f32> = text
        .chars()
        .map(|each| {
            let each = each.encode_utf8(&mut [0; 4]).to_owned();
            thin(ui.painter(), &each, size, style.weight, style.ink)
                .size()
                .x
                + spacing
        })
        .collect();
    let mut x = centre.x - widths.iter().sum::<f32>() * 0.5;
    for (index, (each, width)) in text.chars().zip(widths).enumerate() {
        let slot = Rect::from_center_size(pos2(x + width * 0.5, centre.y), vec2(width, size));
        x += width;
        let there = shown(index);
        if there > 0.0 {
            let soft = 1.0 - there;
            glyph(ui, slot, each, size, style, there, soft, size * 0.13 * soft);
        }
    }
}

/// The time being shown, the time before it, and when it changed.
type Turn = (String, String, f64);

/// How long a digit takes to give way to the next.
const TURN: f64 = 0.7;

fn digits(ui: &Ui, line: Rect, time: &str, size: f32, style: Style, moment: &Moment) {
    let painter = ui.painter();
    let id = Id::unique("newtab_clock_turn");
    let clock = ui.input(|input| input.time);
    let moving = moment.presence > 0.0
        || moment.intro < crate::scene::SETTLED
        || moment.time != Moment::STILL.time;
    let (shown, before, since) = ui.ctx().data_mut(|data| {
        let turn = data.get_temp_mut_or_insert_with::<Turn>(id, || {
            (time.to_owned(), time.to_owned(), f64::NEG_INFINITY)
        });
        if turn.0 != time {
            *turn = (
                time.to_owned(),
                std::mem::take(&mut turn.0),
                if moving { clock } else { f64::NEG_INFINITY },
            );
        }
        turn.clone()
    });
    let turned = ((clock - since) / TURN).clamp(0.0, 1.0) as f32;
    if turned < 1.0 {
        ui.ctx().request_repaint();
    }

    // Every digit gets the same room, so the time does not shuffle about as
    // it changes. A colon gets its own.
    let spacing = size
        * match style.weight {
            _ if style.plain => -0.03,
            weight if weight < 400.0 => 0.035,
            _ => -0.02,
        };
    let wide = |text: &str| thin(painter, text, size, style.weight, style.ink).size().x + spacing;
    let digit = ["0", "2", "4", "8"]
        .into_iter()
        .map(wide)
        .fold(0.0, f32::max);
    let colon = wide(":");
    let room = |each: char| if each == ':' { colon } else { digit };
    let total: f32 = time.chars().map(room).sum();
    let mut x = if style.left {
        line.left() - size * 0.045
    } else {
        line.center().x - total * 0.5
    };
    let middle = line.center().y;
    for (index, each) in shown.chars().enumerate() {
        let slot =
            Rect::from_center_size(pos2(x + room(each) * 0.5, middle), vec2(room(each), size));
        x += room(each);
        let entered = moment.enter(0.15 + index as f32 * 0.075, 1.15);
        if entered <= 0.0 {
            continue;
        }
        let old = before.chars().nth(index).unwrap_or(each);
        if turned < 1.0 && old != each {
            let t = glass::ease_out(turned);
            let travel = size * 0.42;
            glyph(ui, slot, old, size, style, 1.0 - t, t * 0.7, -travel * t);
            glyph(ui, slot, each, size, style, t, 1.0 - t, travel * (1.0 - t));
        } else {
            glyph(
                ui,
                slot,
                each,
                size,
                style,
                entered,
                1.0 - entered,
                size * 0.13 * (1.0 - entered),
            );
        }
    }
}

/// One digit in the middle of `slot`: `there` of the way to opaque, `soft` of
/// the way out of focus, and `down` from its place.
#[expect(clippy::too_many_arguments)]
fn glyph(
    ui: &Ui,
    slot: Rect,
    each: char,
    size: f32,
    style: Style,
    there: f32,
    soft: f32,
    down: f32,
) {
    let galley = thin(
        ui.painter(),
        each.encode_utf8(&mut [0; 4]),
        size,
        style.weight,
        style.ink,
    );
    // A colon is made for small letters. Between digits it goes up a little,
    // to the middle of them.
    let up = if style.plain && each == ':' {
        size * 0.075
    } else {
        0.0
    };
    let at = slot.center() - galley.size() * 0.5 + vec2(0.0, down - up);
    let ring = |painter: &egui::Painter, radius: f32, ink: Color32| {
        const COPIES: usize = 12;
        for copy in 0..COPIES {
            let angle = (copy as f32 + 0.5) / COPIES as f32 * std::f32::consts::TAU;
            painter.galley_with_override_text_color(
                at + vec2(angle.cos(), angle.sin()) * radius,
                galley.clone(),
                ink,
            );
        }
    };
    let mut painter = ui.painter().clone();
    painter.multiply_opacity(there);
    // How much of the blur there is. It thins out as it closes, and the light
    // comes up under it, so the last of the one is not a jump to the other.
    let blurred = (soft / 0.3).min(1.0);
    if soft > 0.0 {
        // Out of focus: the digit laid over itself in a ring, which closes.
        let part = style.ink.gamma_multiply(0.09 * blurred);
        ring(&painter, size * 0.075 * soft, part);
        ring(&painter, size * 0.034 * soft, part);
    }
    if blurred < 1.0
        && let Some(glow) = style.glow
    {
        for (radius, amount) in [
            (0.012, 0.030),
            (0.030, 0.022),
            (0.056, 0.013),
            (0.088, 0.008),
        ] {
            let amount = amount * (1.0 - blurred);
            ring(&painter, size * radius, glow.gamma_multiply(amount));
        }
    }
    if let Some(shade) = style.shade {
        if style.plain {
            // A soft edge against the fjord sky, without darkening its clouds.
            painter.galley_with_override_text_color(
                at + vec2(0.0, 1.5),
                galley.clone(),
                shade.gamma_multiply(0.28),
            );
        } else {
            // Photographs can be white right under the clock.
            ring(&painter, 1.2, shade.gamma_multiply(0.19));
            ring(&painter, 5.0, shade.gamma_multiply(0.04));
        }
    }
    painter.multiply_opacity((1.0 - soft * 1.6).max(0.0));
    let galley = if style.shade.is_some() || style.weight >= 400.0 {
        galley
    } else {
        // Keep the soft lighting on the digits without losing their lower strokes.
        lit_from_above(galley, size, style.ink, 0.18)
    };
    painter.galley(at, galley, style.ink);
}

/// `galley` with that much of it sunk into the sky at its foot, as if lit from
/// above.
fn lit_from_above(mut galley: Arc<Galley>, size: f32, ink: Color32, sunk: f32) -> Arc<Galley> {
    let middle = galley.size().y * 0.5;
    for row in &mut Arc::make_mut(&mut galley).rows {
        let top = row.pos.y;
        for vertex in &mut Arc::make_mut(&mut row.row).visuals.mesh.vertices {
            let down = (top + vertex.pos.y - middle) / (size * 0.74) + 0.5;
            vertex.color = ink.gamma_multiply(1.0 - sunk * down.clamp(0.0, 1.0));
        }
    }
    galley
}

fn caption(ui: &Ui, rect: Rect, now: &jiff::ZonedDateTime, style: Style, moment: &Moment) {
    let shown = moment.enter(0.45, 1.0);
    if shown <= 0.0 {
        return;
    }
    let mut painter = ui.painter().clone();
    painter.multiply_opacity(shown);
    let set = |text: String, size: f32, spacing: f32, ink: Color32| {
        painter.layout_job(LayoutJob::single_section(
            text,
            TextFormat {
                font_id: FontId::proportional(size),
                color: ink,
                extra_letter_spacing: spacing,
                ..Default::default()
            },
        ))
    };
    let written = crate::newtab::calendar_date(now);
    let y = rect.center().y + 8.0 * (1.0 - shown);
    let put = |x: f32, galley: Arc<Galley>| {
        let at = pos2(x, y - galley.size().y * 0.5);
        if let Some(shade) = style.shade {
            for offset in [
                vec2(1.0, 0.0),
                vec2(-1.0, 0.0),
                vec2(0.0, 1.0),
                vec2(0.0, -1.0),
            ] {
                painter.galley_with_override_text_color(
                    at + offset,
                    galley.clone(),
                    shade.gamma_multiply(if style.plain { 0.22 } else { 0.62 }),
                );
            }
        }
        painter.galley(at, galley, style.ink);
    };
    if style.plain {
        let date = set(sentence(&written), 17.0, 0.0, style.ink);
        put(rect.center().x - date.size().x * 0.5, date);
        return;
    }
    let greeting = tr(match now.hour() {
        4..12 => "newtab-good-morning",
        12..18 => "newtab-good-afternoon",
        _ => "newtab-good-evening",
    });
    let date = set(written.to_uppercase(), 12.5, 1.1, style.ink);
    let hello = set(greeting.to_owned(), 14.0, 0.0, style.ink);
    const GAP: f32 = 13.0;
    let both = date.size().x + 2.0 * GAP + hello.size().x;
    let fits = both <= rect.width();
    let total = if fits { both } else { date.size().x };
    let mut x = if style.left {
        rect.left() + 2.0
    } else {
        rect.center().x - total * 0.5
    };
    let width = date.size().x;
    put(x, date);
    if fits {
        x += width + GAP;
        put(x + GAP, hello);
        let dot = style.glow.unwrap_or(style.ink);
        painter.circle_filled(pos2(x, y), 2.0, dot);
    }
}

/// `words` as a line begins. Some languages write the days of the week small.
fn sentence(words: &str) -> String {
    let mut letters = words.chars();
    letters
        .next()
        .map(|first| first.to_uppercase().chain(letters).collect())
        .unwrap_or_default()
}

/// How the cards stand off the grid they are placed on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Stand {
    Level,
    /// Along the curve of the planet they are over.
    Curve,
    /// Two columns, the right one lower.
    Stagger,
}

/// How much lower the right column stands in [`Stand::Stagger`].
pub(crate) const STAGGER: f32 = 46.0;
/// How much of the planet's own curve the cards take.
const CURVE: f32 = 0.42;

impl Stand {
    /// How far down to draw a card at `card`, on a board whose middle is
    /// `middle` across, on a page of `page` size.
    pub fn offset(self, card: Rect, middle: f32, page: Vec2, light: bool) -> f32 {
        match self {
            Self::Level => 0.0,
            Self::Curve => Look::drop(page, card.center().x - middle, light) * CURVE,
            Self::Stagger if card.center().x > middle => STAGGER,
            Self::Stagger => 0.0,
        }
    }
}

/// The ink for the clock and the date in the fjord's sky: white at night, a
/// deep blue by day. It turns with the sky, so it can be read on the way.
pub(crate) fn sky_ink(day: f32) -> Color32 {
    crate::theme::mix(
        Color32::from_rgb(251, 252, 255),
        Color32::from_rgb(19, 34, 54),
        // Only cross through grey as the sky itself passes through dusk.
        ((day - 0.4) / 0.2).clamp(0.0, 1.0),
    )
}

/// The ink for text on the bare page.
pub(crate) fn bare_ink(palette: &Palette, picture: bool) -> Color32 {
    if picture {
        // Over a picture that takes no notice of the theme.
        palette.ink_on(Color32::BLACK).0
    } else {
        palette.text
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_roomy_page_puts_the_rim_between_the_search_field_and_the_cards() {
        for (room, width, cards) in [(760.0, 1040.0, 200.0), (980.0, 1320.0, 250.0)] {
            let plan = Plan::new(room, width, 40.0, cards);
            let search = 40.0 + plan.above + hero_height(plan.clock);
            let top = search + plan.below;
            let spare = room - top - cards;
            assert!(
                (0.5..1.5).contains(&spare),
                "the cards stand at the foot, and nothing has to scroll: {spare}"
            );
            assert!(
                plan.rim > search + 15.0 && plan.rim < top - 15.0,
                "{plan:?}"
            );
        }
    }

    #[test]
    fn over_land_the_words_stand_a_third_of_the_way_down() {
        for (room, width) in [(860.0, 1080.0), (1300.0, 1320.0), (836.0, 480.0)] {
            for cards in [0.0, 170.0] {
                let plan = Plan::over_land(room, width, 40.0, cards);
                let hero = hero_height(plan.clock);
                let middle = 40.0 + plan.above + hero * 0.5;
                assert!((middle / room - 0.34).abs() < 0.01, "{plan:?} in {room}");
                let used = 40.0 + plan.above + hero + plan.below + cards;
                assert!((0.5..1.5).contains(&(room - used)), "{plan:?} in {room}");
                assert!(plan.rim > middle + hero * 0.5);
            }
        }
    }

    #[test]
    fn over_land_a_short_page_packs_and_nothing_overlaps() {
        for (room, width, cards) in [(520.0, 1000.0, 170.0), (400.0, 1000.0, 0.0)] {
            let plan = Plan::over_land(room, width, 40.0, cards);
            assert!(plan.clock >= 56.0 && plan.clock <= 88.0, "{plan:?}");
            assert!(plan.above >= 12.0 && plan.below >= 24.0, "{plan:?}");
        }
        // Too short for all of it, the page scrolls from the top.
        let plan = Plan::over_land(300.0, 1000.0, 40.0, 200.0);
        assert_eq!((plan.clock, plan.above, plan.below), (56.0, 12.0, 24.0));
    }

    #[test]
    fn a_date_starts_with_a_capital_in_every_language() {
        assert_eq!(
            sentence("понедельник, 28 декабря"),
            "Понедельник, 28 декабря"
        );
        assert_eq!(sentence("été"), "Été");
        assert_eq!(sentence("12月28日 月曜日"), "12月28日 月曜日");
        assert_eq!(sentence(""), "");
    }

    #[test]
    fn a_short_page_shrinks_the_clock_and_keeps_its_gaps() {
        let tall = Plan::new(900.0, 1040.0, 40.0, 200.0);
        let short = Plan::new(420.0, 1040.0, 40.0, 200.0);
        assert!(short.clock < tall.clock);
        assert!(short.clock >= 56.0);
        assert!(short.above >= 12.0 && short.below >= 24.0);
    }

    #[test]
    fn a_curve_drops_the_outer_cards_alike() {
        let page = vec2(1200.0, 800.0);
        let card = |x: f32| Rect::from_center_size(pos2(x, 600.0), vec2(240.0, 160.0));
        let at = |x: f32| Stand::Curve.offset(card(x), 600.0, page, false);
        assert!((at(200.0) - at(1000.0)).abs() < 0.01);
        assert!(at(200.0) > at(470.0));
        assert_eq!(Stand::Level.offset(card(200.0), 600.0, page, false), 0.0);
    }
}
