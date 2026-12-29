//! The chrome behind everything, and the frame around the content card.
//!
//! The chrome background, the card's shadow and outline, and the
//! antialiased masks that round the corners of a page the engine blitted as a
//! square. None of it reads `ChromeContext`: every function here takes a
//! `Palette` and a handful of numbers, which is what made this the first part
//! of `ui.rs` worth lifting out of it.

use egui::epaint::Mesh;
use egui::{Color32, CornerRadius, Frame, Margin, Rect, Shape, Stroke, StrokeKind, Ui, pos2, vec2};

use crate::glass::{self};
use crate::rim::{self, Light};
use crate::theme::{self, Palette, Tier};

/// The built-in pages' column on an ordinary window.
pub(crate) const BUILTIN_COLUMN: f32 = 760.0;
/// The widest the column grows on a large window. Past this a line of text is
/// too long to read in one sweep.
const BUILTIN_COLUMN_MAX: f32 = 960.0;

/// How wide the column is with `available` points to sit in: the ordinary
/// width, growing by half of whatever room there is beyond it, up to the
/// widest, and never wider than the room.
pub(crate) fn builtin_column(available: f32) -> f32 {
    (BUILTIN_COLUMN + (available - BUILTIN_COLUMN).max(0.0) * 0.5)
        .min(BUILTIN_COLUMN_MAX)
        .min(available)
        .max(0.0)
}

pub(crate) fn paint_builtin_page(root: &Ui, rect: Rect, palette: &Palette) {
    let colour = if palette.dark {
        palette.bg
    } else {
        // Deep enough that the white cards on it stand out.
        theme::mix(Color32::WHITE, palette.bg, 0.80)
    };
    let painter = root.ctx().layer_painter(egui::LayerId::background());
    painter.rect_filled(rect, theme::content_corners(palette), colour);
    super::afterglow::page(&painter, rect, palette);
}

/// How much of the pointer's light falls into a card of a built-in page,
/// which is there to be read.
const INTO_CARD: f32 = 0.5;

/// A card of a built-in page: a pane of the page's glass, with the base just
/// showing through, or a flat one under Solid.
pub(crate) fn builtin_card(palette: &Palette) -> Frame {
    let colour = match (palette.dark, palette.translucency.is_translucent()) {
        (true, true) => Color32::WHITE.gamma_multiply(0.055),
        (true, false) => theme::mix(palette.bg, Color32::WHITE, 0.055),
        (false, true) => Color32::WHITE.gamma_multiply(0.80),
        (false, false) => Color32::WHITE,
    };
    Frame::NONE
        .fill(colour)
        .stroke(Stroke::new(1.0, palette.hairline()))
        .corner_radius(palette.corner(Tier::Panel))
        .inner_margin(Margin::same(18))
}

/// Show `add` on a card, under the pointer's light.
pub(crate) fn show_card<R>(
    ui: &mut Ui,
    palette: &Palette,
    card: Frame,
    add: impl FnOnce(&mut Ui) -> R,
) -> egui::InnerResponse<R> {
    // The light that falls into the card is under what stands on it, and how
    // large the card is comes out only once it has been filled.
    let mut below = None;
    let shown = card.show(ui, |ui| {
        below = Some(ui.painter().add(Shape::Noop));
        add(ui)
    });
    let rect = shown.response.rect;
    let radius = f32::from(card.corner_radius.nw);
    let light = Light::of(ui.painter(), palette.dark);
    if let Some(below) = below
        && let Some(mesh) = light.on(INTO_CARD).falling(ui.painter(), rect, radius)
    {
        ui.painter().set(below, mesh);
    }
    light.over(ui.painter(), rect, radius, 0.0);
    shown
}

/// A card that is all drawn by hand, at `rect`.
pub(crate) fn paint_card(ui: &Ui, rect: Rect, radius: CornerRadius, palette: &Palette) {
    let card = builtin_card(palette);
    ui.painter()
        .rect(rect, radius, card.fill, card.stroke, StrokeKind::Inside);
    let light = Light::of(ui.painter(), palette.dark);
    light
        .on(INTO_CARD)
        .fill(ui.painter(), rect, f32::from(radius.nw));
    light.over(ui.painter(), rect, f32::from(radius.nw), 0.0);
}

pub(crate) fn builtin_page_rect(content: Rect, controls_room: f32) -> Rect {
    let inset = (content.width() * 0.035).clamp(20.0, 36.0);
    Rect::from_min_max(
        pos2(content.left() + inset, content.top() + controls_room + 22.0),
        pos2(content.right() - inset, content.bottom() - 10.0),
    )
}

// Keep the full hit target of an expanded scrollbar outside the cards.
// The small bleed on the other side lets focus rings and outlines paint.
pub(super) fn builtin_clip(column: Rect) -> Rect {
    column
        .with_min_x(column.left() - 9.0)
        .with_max_x(column.right() + 16.0)
}

/// Give the scrollbar the outer margin, even when it floats. Changing the
/// size of a page or hovering its scrollbar must not reflow the column.
pub(super) fn builtin_scroll<R>(
    ui: &mut Ui,
    scroll: egui::ScrollArea,
    add: impl FnOnce(&mut Ui) -> R,
) -> egui::scroll_area::ScrollAreaOutput<R> {
    let column = ui.available_rect_before_wrap();
    let right = builtin_clip(column).right().min(ui.clip_rect().right());
    let mut pane = ui.new_child(egui::UiBuilder::new().max_rect(column.with_max_x(right)));
    let style = ui.spacing().scroll;
    let width = column
        .width()
        .min(right - column.left() - style.bar_width - style.bar_outer_margin - 5.0);
    scroll.auto_shrink([false, false]).show(&mut pane, |ui| {
        ui.set_width(width.max(0.0).min(ui.available_width()));
        add(ui)
    })
}

pub(crate) fn centre_builtin_column(rect: Rect) -> Rect {
    let inset = ((rect.width() - builtin_column(rect.width())) * 0.5).max(0.0);
    rect.shrink2(vec2(inset, 0.0))
}

pub(crate) fn snap_rect(rect: Rect, pixels_per_point: f32) -> Rect {
    let snap = |value: f32| (value * pixels_per_point).round() / pixels_per_point;
    Rect::from_min_max(
        pos2(snap(rect.min.x), snap(rect.min.y)),
        pos2(snap(rect.max.x), snap(rect.max.y)),
    )
}

pub(crate) fn new_tab_fills_native_window(root: &Ui, page: Rect) -> bool {
    // Page geometry is snapped to the pixel grid. Account for the rounding
    // at fractional UI scales before deciding who owns the window corners.
    cfg!(target_os = "macos")
        && page
            .expand(0.5 / root.pixels_per_point())
            .contains_rect(root.ctx().content_rect())
}

/// Smoothstep falloff for a soft gradient.
fn gradient_falloff(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// A vertical gradient with an eased (non-linear) colour ramp, emitted as a
/// stack of strips so the curve is actually followed.
pub(crate) fn eased_gradient(painter: &egui::Painter, rect: Rect, top: Color32, bottom: Color32) {
    // NOTE: interpolate in PREMULTIPLIED space, alpha included. `theme::mix`
    // returns an opaque colour, so using it here would make the strip fully
    // opaque with darkened (already premultiplied) RGB — a black band.
    const STRIPS: usize = 32;
    let mut mesh = Mesh::default();
    for strip in 0..=STRIPS {
        let t = strip as f32 / STRIPS as f32;
        let color = top.lerp_to_gamma(bottom, gradient_falloff(t));
        let y = rect.min.y + rect.height() * t;
        mesh.colored_vertex(pos2(rect.min.x, y), color);
        mesh.colored_vertex(pos2(rect.max.x, y), color);
    }
    for strip in 0..STRIPS as u32 {
        let base = strip * 2;
        mesh.add_triangle(base, base + 1, base + 3);
        mesh.add_triangle(base, base + 3, base + 2);
    }
    painter.add(Shape::mesh(mesh));
}

/// Keep dark ink legible over a dark desktop in light mode. Basic has
/// no gradient above this layer, so it needs more of its own plain grey.
/// Windows materials already follow the theme.
pub fn window_chrome_tint(
    palette: &Palette,
    window_glass: bool,
    material: crate::settings::SidebarMaterial,
) -> f32 {
    match (window_glass, material.is_glass()) {
        (true, clear) if cfg!(target_os = "macos") && !palette.dark => {
            if palette.appearance.base == theme::Base::Basic {
                if clear { 0.70 } else { 0.82 }
            } else {
                0.36
            }
        },
        // Liquid Glass carries the chrome. Paint only a trace of the theme.
        (true, true) => 0.04,
        (true, false) => 0.12,
        (false, true) => palette.chrome_tint().clamp(0.2, 1.0),
        (false, false) => 1.0,
    }
}

/// Paint the chrome background beneath the page and sidebar.
pub(crate) fn paint_chrome_base(root: &Ui, palette: &Palette, opacity: f32, presence: f32) {
    let window = root.ctx().content_rect();
    let painter = root.ctx().layer_painter(egui::LayerId::background());
    if opacity > 0.0 {
        painter.rect_filled(
            window,
            CornerRadius::ZERO,
            palette.bg.gamma_multiply(opacity),
        );
    }
    super::afterglow::chrome(&painter, palette, window, 0, presence);
}

/// Compute the inset card rect. Full Page mode leaves the top edge clear.
pub(crate) fn paint_content_backdrop(root: &Ui, outer: Rect, palette: &Palette, top: f32) -> Rect {
    // The chrome background is painted once for the entire window.
    // The card's shadow is NOT painted here: the webview blit overwrites the
    // whole square content rect, which would erase the shadow inside the
    // rounded corners and leave square unshadowed patches. It is painted as
    // a ring in `finish_content_frame`, after the corner masks.
    let margin = theme::content_margin(palette);
    let inset = Rect::from_min_max(
        pos2(outer.min.x + margin, outer.min.y + top),
        outer.max - vec2(margin, margin),
    );
    snap_rect(inset, root.pixels_per_point())
}

/// Draw the rounded-corner masks and border over the (square) webview blit.
/// Must run after the blit callback is registered on the background layer.
/// The masks are oversized by a pixel so no sliver of the square blit can
/// peek out at fractional DPI. `mask_corners` is false for internal pages
/// whose fill is already rounded — masking there double-paints the corners.
/// How far a floating panel may hang off the page and still frost against it.
///
/// A hover card drops out of a sidebar button, and there can be a good
/// stretch of chrome between it and the page — so the card sat
/// entirely above the page, found nothing to frost against, and came out flat
/// while everything below it was glass. Generous on purpose: these panels
/// belong to the page they are opened over, and the sampler clamps, so what a
/// distant one gets is the page's own edge carried up to it.
pub const PANEL_REACH: f32 = 400.0;

/// Describe the shadow spread relative to its default size.
pub(crate) fn spread_note(amount: f32) -> String {
    if (amount - 1.0).abs() < 0.02 {
        crate::l10n::text("settings-frame-spread-default").to_owned()
    } else {
        crate::l10n::message(
            "settings-frame-spread-percent",
            [("percent", (amount * 100.0).round().into())],
        )
    }
}

/// A soft shadow outside the content card's silhouette.
pub(crate) fn paint_card_shadow(
    painter: &egui::Painter,
    rect: Rect,
    corners: CornerRadius,
    palette: &Palette,
    amount: f32,
) {
    painter.add(glass::shadow(
        rect,
        corners,
        palette.shadow.gamma_multiply((0.9 * amount).min(1.0)),
        9.0 * amount,
        glass::Inner::Outside,
    ));
}

/// How the content card's square corners get rounded off.
///
/// Which of these applies is not a style choice — it is what the window can
/// actually do. Cutting a corner away and painting the chrome back over the
/// hole gives a perfect match, because it is the same paint on the same
/// backdrop as the chrome beside it; but an erased pixel is only a hole where
/// the window composites with alpha and something sits behind it. On an opaque
/// window the destination-out pass takes the colour with it and leaves black.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Corners {
    /// Internally rounded content, or a cut that directly reveals native chrome.
    NoMask,
    /// Cut out of the framebuffer. Paint the chrome back at its own tint.
    Cut,
    /// Nothing could be cut, so the page's square corner is still there and
    /// has to be hidden. Opaque, because that is what hiding means.
    Masked,
}

/// What Appearance says the card should look like.
///
/// Bundled rather than passed as four positional arguments. `border` used to
/// sit between two `f32`s and next to two `Option`s, and transposing any of
/// them changed the render with nothing to complain about.
#[derive(Clone, Copy)]
pub struct CardFrame {
    /// The window erases the card's lower corners itself, so they get no mask.
    #[cfg(all(unix, not(target_os = "macos")))]
    pub window_cuts_lower: bool,
    /// The same backing tint as the surround, for the cut webview corners.
    pub backdrop_tint: f32,
    pub sidebar_presence: f32,
    pub border: bool,
    /// Spread, when the card casts a shadow.
    pub shadow: Option<f32>,
}

pub fn finish_content_frame(
    root: &Ui,
    content_rect: Rect,
    palette: &Palette,
    corners_style: Corners,
    frame: CardFrame,
) {
    let CardFrame {
        #[cfg(all(unix, not(target_os = "macos")))]
        window_cuts_lower,
        backdrop_tint,
        sidebar_presence,
        border,
        shadow,
    } = frame;
    let painter = root.ctx().layer_painter(egui::LayerId::background());
    // Clip the antialiased corner masks to the edges of the webview blit.
    let fan_painter = painter.with_clip_rect(content_rect);
    let radius = theme::content_radius(palette);
    let pad = 1.5;

    // One arc segment per physical pixel, so the facets are sub-pixel and the
    // curve cannot look polygonal on a Retina display.
    // Matched to the eraser's tessellation in backdrop.rs — where the two
    // polygons disagree, the mask's hard mesh edge overhangs the cut's
    // feathered one and the difference reads as facets along the curve.
    let segments = ((radius * root.pixels_per_point() * 2.0).ceil() as usize).clamp(16, 192);
    // One radius per corner, in the same order the framebuffer eraser walks
    // them. They are not all equal once the seam closes: the card is flush
    // against the sidebar then, its left corners are square, and a mask over a
    // corner that was never cut is a chrome-coloured notch on the page.
    let [nw, ne, se, sw] = theme::content_corner_radii(palette);
    // (radius, corner, arc center, start angle, outward direction)
    let corners = [
        (
            nw,
            content_rect.left_top(),
            pos2(content_rect.left() + nw, content_rect.top() + nw),
            std::f32::consts::PI,
            vec2(-1.0, -1.0),
        ),
        (
            ne,
            content_rect.right_top(),
            pos2(content_rect.right() - ne, content_rect.top() + ne),
            1.5 * std::f32::consts::PI,
            vec2(1.0, -1.0),
        ),
        (
            se,
            content_rect.right_bottom(),
            pos2(content_rect.right() - se, content_rect.bottom() - se),
            0.0,
            vec2(1.0, 1.0),
        ),
        (
            sw,
            content_rect.left_bottom(),
            pos2(content_rect.left() + sw, content_rect.bottom() - sw),
            0.5 * std::f32::consts::PI,
            vec2(-1.0, 1.0),
        ),
    ];
    // The corners have been cut out of the framebuffer by now, page and chrome
    // both, so what these masks land on is transparency — and the chrome's own
    // tint over transparency is exactly what the chrome beside the card is.
    // They were opaque before, standing in for a colour they could not know,
    // and every corner showed the difference.
    // Below and beside the card the neighbour is the bare chrome — this one
    // tint over the system's backdrop, which a mask can now match exactly,
    // because the corner beneath it has been cut away and it is the same paint
    // on the same backdrop.
    //
    // Above the card it is the rest of the chrome, which is frosted rather
    // than opaque — so there was never an opaque neighbour
    // for an opaque mask to match, and the top masks read as dark notches
    // against it. This comment used to say the opposite, and that a hole in the
    // top of the window would show what is behind the window rather than the
    // backdrop; the effect view is installed on the frame view and autoresizes
    // with it, so it covers the top as well as the bottom. Checked by cutting
    // the top corners and painting nothing back: the notch shows the frosted
    // backdrop, same as below.

    // All four corner masks in ONE mesh: independent triangles each get their
    // own antialiased edges, and the AA seams between adjacent fan triangles
    // let the page underneath shine through as hairlines. A single mesh with
    // shared vertices has no interior seams.
    //
    // Meshes are not antialiased at all, though, so the arc where the mask
    // meets the page is a hard, stair-stepped edge. Each arc is therefore
    // retraced afterwards with a stroked line — which epaint *does*
    // antialias — in the same colour, feathering the boundary.
    if corners_style != Corners::NoMask {
        // A cut corner reveals the same backing as the rest of the window.
        // On an opaque surface the mask must cover the page completely.
        let opacity = if corners_style == Corners::Cut {
            backdrop_tint
        } else {
            1.0
        };
        let base_color = palette.bg.gamma_multiply(opacity);
        let wash =
            super::afterglow::WindowWash::new(palette, root.ctx().content_rect(), sidebar_presence);
        let fill = |y| {
            wash.as_ref()
                .map_or(base_color, |w| base_color.blend(w.at(y)))
        };
        let mut mesh = Mesh::default();
        let mut arc_edges: Vec<(Vec<egui::Pos2>, Color32)> = Vec::new();
        for (radius, corner, center, start_angle, outward) in corners {
            if radius <= 0.5 {
                continue;
            }
            #[cfg(all(unix, not(target_os = "macos")))]
            if window_cuts_lower && outward.y > 0.0 {
                continue;
            }
            let corner_out = corner + outward * pad;
            let mut arc: Vec<egui::Pos2> = (0..=segments)
                .map(|segment| {
                    let angle = start_angle
                        + (segment as f32 / segments as f32) * 0.5 * std::f32::consts::PI;
                    pos2(
                        center.x + radius * angle.cos(),
                        center.y + radius * angle.sin(),
                    )
                })
                .collect();
            // Push the arc endpoints outward past the rect edges, so the fan
            // overlaps the border area instead of stopping exactly at it.
            let first = arc.first_mut().expect("arc has points");
            if (first.x - corner.x).abs() < (first.y - corner.y).abs() {
                first.x += outward.x * pad;
            } else {
                first.y += outward.y * pad;
            }
            let last = arc.last_mut().expect("arc has points");
            if (last.x - corner.x).abs() < (last.y - corner.y).abs() {
                last.x += outward.x * pad;
            } else {
                last.y += outward.y * pad;
            }

            let base = mesh.vertices.len() as u32;
            mesh.colored_vertex(corner_out, fill(corner_out.y));
            for point in &arc {
                mesh.colored_vertex(*point, fill(point.y));
            }
            for segment in 0..segments as u32 {
                mesh.add_triangle(base, base + 1 + segment, base + 2 + segment);
            }
            // The true arc, endpoints not pushed out, for the AA pass.
            let true_arc: Vec<egui::Pos2> = (0..=segments)
                .map(|segment| {
                    let angle = start_angle
                        + (segment as f32 / segments as f32) * 0.5 * std::f32::consts::PI;
                    pos2(
                        center.x + radius * angle.cos(),
                        center.y + radius * angle.sin(),
                    )
                })
                .collect();

            arc_edges.push((true_arc, fill((center.y + corner.y) * 0.5)));
        }
        fan_painter.add(Shape::mesh(mesh));
        // Feather just the arc edge. A wider stroke clips into the page.
        let hairline = 1.0 / root.pixels_per_point();
        for (arc, colour) in arc_edges {
            fan_painter.add(Shape::line(arc, Stroke::new(hairline, colour)));
        }
    }

    // Drawn AFTER the corner masks: filling it beforehand works on internal
    // pages but not on web pages, where the blit wipes the square content rect
    // and leaves unshadowed patches in the corners.
    // The rim and shadow must follow the same four corners as the page mask.
    let frame_corners = theme::content_corners(palette);
    if let Some(amount) = shadow {
        paint_card_shadow(&painter, content_rect, frame_corners, palette, amount);
    }

    // The outline also antialiases the hard edges of the corner meshes.
    if border {
        let stroke = if palette.translucency == theme::Translucency::LiquidGlass {
            Stroke::new(1.0_f32, palette.border)
        } else {
            Stroke::new(1.2_f32, theme::mix(palette.border, palette.accent, 0.55))
        };
        painter.rect_stroke(content_rect, frame_corners, stroke, StrokeKind::Middle);
        rim::touch(&painter, content_rect, frame_corners, palette.dark);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{RawInput, ScrollArea, UiBuilder, scroll_area::ScrollBarVisibility};

    #[cfg(target_os = "macos")]
    #[test]
    fn plain_light_glass_keeps_a_light_ground_over_black() {
        use crate::settings::SidebarMaterial;
        let appearance = theme::Appearance {
            base: theme::Base::Basic,
            ..theme::Preset::LiquidGlass.appearance()
        };
        let plain = theme::resolve(
            theme::ThemeMode::Light,
            false,
            theme::AccentColor::Sky,
            &appearance,
        );
        let clear = window_chrome_tint(&plain, true, SidebarMaterial::Glass);
        let frosted = window_chrome_tint(&plain, true, SidebarMaterial::Solid);
        let backing = plain.bg.gamma_multiply(clear);
        assert!(backing.r() >= 160);
        assert_eq!(backing.r(), backing.g());
        assert_eq!(backing.r(), backing.b());
        assert!(clear < frosted && frosted < 1.0);
    }

    #[test]
    fn scrollbar_hit_area_clears_both_edges_of_the_card() {
        let ctx = egui::Context::default();
        for width in [320.0, 960.0, 1440.0] {
            for visible in [
                ScrollBarVisibility::AlwaysVisible,
                ScrollBarVisibility::AlwaysHidden,
            ] {
                let content = Rect::from_min_size(egui::Pos2::ZERO, vec2(width, 480.0));
                let column = centre_builtin_column(builtin_page_rect(content, 0.0));
                let input = RawInput {
                    screen_rect: Some(content),
                    ..Default::default()
                };
                let mut out = ctx.run_ui(input, |root| {
                    let mut pane = root.new_child(UiBuilder::new().max_rect(column));
                    pane.shrink_clip_rect(builtin_clip(column));
                    let bar = pane.spacing().scroll;
                    let scroll = ScrollArea::vertical().scroll_bar_visibility(visible);
                    let shown = builtin_scroll(&mut pane, scroll, |ui| {
                        let (card, _) = ui.allocate_exact_size(
                            vec2(ui.available_width(), 900.0),
                            egui::Sense::hover(),
                        );
                        assert!(ui.clip_rect().left() <= card.left());
                        assert!(ui.clip_rect().right() >= card.right());
                        card
                    });
                    let right = pane.clip_rect().right() - bar.bar_outer_margin;
                    assert!(right <= content.right());
                    assert!(shown.inner.right() + 4.0 <= right - bar.bar_width);
                    assert!((shown.inner.width() - column.width()).abs() < 1.0);
                });
                out.textures_delta.clear();
            }
        }
    }
}
