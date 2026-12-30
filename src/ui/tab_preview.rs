//! The card a tab shows when the pointer rests on it: a picture of its page
//! as it last looked, and where the tab stands.

use std::time::Instant;

use super::*;

/// How long the pointer rests on a tab before its card shows.
const DELAY: f64 = 0.55;
/// After one card, moving to the next tab shows its card at once, for this
/// long.
const WARM: f64 = 0.6;

/// What a tab's card says, gathered cheaply each frame; the words are made
/// only when the card shows.
#[derive(Clone, Copy)]
pub(super) struct Preview<'a> {
    pub(super) title: &'a str,
    pub(super) url: &'a str,
    /// The page as it last looked, when Heion has a picture of it.
    pub(super) picture: Option<egui::TextureId>,
    pub(super) glyph: Option<Icon>,
    pub(super) state: tabs_page::State,
    pub(super) last_seen: Option<Instant>,
    pub(super) in_split: bool,
}

/// Show the card for the row `response` belongs to, if the pointer has
/// rested there long enough. Draws nothing while anything is dragged or a
/// button is held.
pub(super) fn show(
    ui: &Ui,
    response: &egui::Response,
    palette: &Palette,
    favicon: Option<&crate::favicons::SiteIcon>,
    preview: &Preview<'_>,
) {
    let ctx = ui.ctx();
    if !response.hovered()
        || ctx.input(|input| input.pointer.any_down())
        || ctx.dragged_id().is_some()
        || egui::Popup::is_any_open(ctx)
    {
        return;
    }
    let id = Id::unique("heion_tab_preview");
    let intro = id.with("intro");
    let now = ctx.input(|input| input.time);
    let frame = ctx.cumulative_frame_nr();
    // A row scrolled out of view stops calling show. A gap in frames therefore
    // ends the hover even when the pointer never moved.
    let ready_at = ctx.data_mut(|data| {
        let warm = data
            .get_temp::<f64>(id.with("shown"))
            .is_some_and(|shown| now - shown < WARM);
        let ready_at = match data.get_temp::<(Id, u64, f64)>(id) {
            Some((row, last, ready)) if row == response.id && last + 1 >= frame => ready,
            _ if warm => {
                data.remove::<f64>(intro);
                now
            },
            _ => {
                data.insert_temp(intro, now + DELAY);
                now + DELAY
            },
        };
        data.insert_temp(id, (response.id, frame, ready_at));
        ready_at
    });
    if now < ready_at {
        ctx.request_repaint_after(std::time::Duration::from_secs_f64(ready_at - now));
        return;
    }
    ctx.data_mut(|data| data.insert_temp(id.with("shown"), now));
    let reveal = motion::intro(ctx, intro, palette.material.animation.min(0.18));

    let screen = ctx.content_rect();
    let row = response.rect;
    let picture_height = if preview.picture.is_some() {
        (TAB_PREVIEW_WIDTH * super::TAB_PICTURE_ASPECT).round()
    } else {
        0.
    };
    let height = picture_height + 92.0;
    // Beside the sidebar, on whichever side has room.
    let x = if row.right() + 12.0 + TAB_PREVIEW_WIDTH <= screen.right() - 8.0 {
        row.right() + 12.0
    } else {
        row.left() - 12.0 - TAB_PREVIEW_WIDTH
    };
    let y = (row.top() - 6.0).clamp(
        screen.top() + 8.0,
        (screen.bottom() - height - 8.0).max(8.0),
    );
    let card = Rect::from_min_size(pos2(x, y), vec2(TAB_PREVIEW_WIDTH, height));
    let drawn = Rect::from_center_size(card.center(), card.size() * (0.96 + 0.04 * reveal))
        .translate(vec2(0.0, 4.0 * (1.0 - reveal)));

    egui::Area::new(id.with("card"))
        .order(egui::Order::Tooltip)
        .fade_in(false)
        .fixed_pos(drawn.min)
        .constrain(false)
        .interactable(false)
        .show(ctx, |ui| {
            ui.set_clip_rect(drawn.expand(glass::room(palette.radius(Tier::Floating))));
            ui.multiply_opacity(reveal);
            let surface = crate::overlay_glass::Surface::begin(ui);
            let reach = palette.reaching(frame::PANEL_REACH);
            if !surface.is_native() {
                glass::paint(
                    ui.painter(),
                    drawn,
                    &reach,
                    Glass::of(Surface::Menu)
                        .radius(Tier::Floating)
                        .opaque(palette.bg)
                        .border(palette.border),
                );
            }
            let ink = if surface.is_native() {
                *palette
            } else {
                reach.over(drawn)
            };
            ui.set_clip_rect(drawn);
            paint_card(ui, drawn, &ink, favicon, preview);
            surface.finish(ui, drawn, crate::overlay_glass::Role::Panel);
            ui.advance_cursor_after_rect(drawn);
        });
}

fn paint_card(
    ui: &Ui,
    card: Rect,
    palette: &Palette,
    favicon: Option<&crate::favicons::SiteIcon>,
    preview: &Preview<'_>,
) {
    let painter = ui.painter();
    let inset = 8.0;
    let left = card.left() + inset + 4.;
    let right = card.right() - inset - 4.;
    let top = card.top() + inset;
    let (text_x, mut y) = if let Some(texture) = preview.picture {
        let picture = Rect::from_min_max(
            card.min + vec2(inset, inset),
            pos2(card.right() - inset, card.bottom() - 92.),
        );
        let corner = palette.corner(Tier::Row);
        painter.add(
            egui::epaint::RectShape::filled(picture, corner, Color32::WHITE)
                .with_texture(texture, Rect::from_min_max(pos2(0., 0.), pos2(1., 1.))),
        );
        painter.rect_stroke(
            picture,
            corner,
            Stroke::new(1., palette.border),
            StrokeKind::Inside,
        );
        (left, picture.bottom() + 9.)
    } else {
        // With no captured page, show a compact identity beside the title.
        let tile = Rect::from_min_size(pos2(left, top + 2.), vec2(38., 38.));
        if let Some(icon) = favicon {
            painter.rect_filled(
                tile,
                palette.rounding(Tier::Row, tile),
                palette.surface_hover,
            );
            icon.paint(painter, tile.shrink(8.), palette.dark, 1.);
        } else {
            settings_page::icon_tile(painter, tile, preview.glyph.unwrap_or(Icon::Globe), palette);
        }
        (tile.right() + 10., top + 3.)
    };
    let text_width = right - text_x;
    let mut title = egui::text::LayoutJob::simple(
        preview.title.to_owned(),
        FontId::proportional(13.5),
        palette.text,
        text_width,
    );
    title.wrap.max_rows = 1;
    title.wrap.break_anywhere = false;
    title.wrap.overflow_character = Some('…');
    let title = painter.layout_job(title);
    painter.galley(pos2(text_x, y), title.clone(), palette.text);
    y += title.size().y + 2.0;
    let mut place = egui::text::LayoutJob::simple_singleline(
        place_of(preview.url),
        FontId::proportional(12.0),
        palette.text_muted,
    );
    place.wrap = egui::text::TextWrapping::truncate_at_width(text_width);
    let place = painter.layout_job(place);
    painter.galley(pos2(text_x, y), place.clone(), palette.text_muted);
    y += place.size().y + 9.0;

    // Where the tab stands, as small chips.
    let mut facts: Vec<(Color32, String)> = vec![(
        state_tint(preview.state, palette),
        preview.state.label().to_owned(),
    )];
    if preview.in_split {
        facts.push((palette.accent_ink(), tr("tab-preview-in-split").to_owned()));
    }
    if preview.state != tabs_page::State::Front {
        facts.push((palette.text_muted, seen(preview.last_seen)));
    }
    let mut x = left;
    for (tint, label) in facts {
        let text = painter.layout_no_wrap(label, FontId::proportional(11.5), palette.text);
        let chip = Rect::from_min_size(pos2(x, y), vec2(text.size().x + 22.0, 20.0));
        if chip.right() > card.right() - inset {
            break;
        }
        painter.rect_filled(
            chip,
            palette.rounding(Tier::Pill, chip),
            palette.surface_hover,
        );
        painter.circle_filled(pos2(chip.min.x + 9.0, chip.center().y), 3.0, tint);
        painter.galley(
            pos2(chip.min.x + 16.0, chip.center().y - text.size().y / 2.0),
            text,
            palette.text,
        );
        x = chip.right() + 6.0;
    }
}

fn state_tint(state: tabs_page::State, palette: &Palette) -> Color32 {
    match state {
        tabs_page::State::Front | tabs_page::State::Playing => palette.accent_ink(),
        tabs_page::State::Awake => palette.success,
        tabs_page::State::Asleep | tabs_page::State::Heion => palette.text_muted,
    }
}

/// The host a tab is on, without `www.`, or its address for one of Heion's
/// own pages.
fn place_of(url: &str) -> String {
    if url.starts_with("heion://") {
        return url.to_owned();
    }
    url::Url::parse(url)
        .ok()
        .and_then(|url| {
            url.host_str()
                .map(|host| host.trim_start_matches("www.").to_owned())
        })
        .unwrap_or_else(|| url.to_owned())
}

/// "Seen 5 min ago", or that the tab has not been opened since launch.
fn seen(at: Option<Instant>) -> String {
    let Some(at) = at else {
        return tr("tabs-seen-never").to_owned();
    };
    let minutes = at.elapsed().as_secs() / 60;
    if minutes == 0 {
        tr("tabs-seen-now").to_owned()
    } else if minutes < 60 {
        crate::l10n::message("tabs-seen-minutes", [("count", (minutes as i64).into())])
    } else {
        crate::l10n::message(
            "tabs-seen-hours",
            [("count", ((minutes / 60) as i64).into())],
        )
    }
}

#[cfg(test)]
mod tests {
    use super::place_of;

    #[test]
    fn a_card_names_the_host_without_www() {
        assert_eq!(place_of("https://www.example.com/a?b"), "example.com");
        assert_eq!(place_of("about:blank"), "about:blank");
    }
}
