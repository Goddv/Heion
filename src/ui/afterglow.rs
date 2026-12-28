//! Shared light for the sidebar, command results and internal pages.
//! These are paint passes in existing surfaces, with no new hit targets.
use super::*;

fn tinted(p: &Palette) -> bool {
    p.translucency.is_translucent() && p.appearance.base != theme::Base::Basic
}

/// Follow the continuous background during the system appearance transition.
/// The binary dark flag switches halfway through.
pub(super) fn daylight(p: &Palette) -> f32 {
    egui::remap_clamp(f32::from(p.bg.g()), 48.0..=210.0, 0.0..=1.0)
}

fn tones(p: &Palette) -> [Color32; 3] {
    let light = daylight(p);
    // Keep the middle quiet behind text. Daylight needs less colour to
    // preserve contrast. The palette already resolves system and Space accents.
    let strength = 1.0 - 0.4 * light;
    [
        theme::mix(p.surface, p.accent, 0.14 * strength),
        theme::mix(p.bg, p.accent, 0.035 * strength),
        theme::mix(p.bg, p.accent, 0.24 * strength),
    ]
}

/// The docked sidebar and frame occupy one material. Use window coordinates
/// even for the parts that have to be repainted after a webview blit.
pub(super) struct WindowWash {
    bounds: Rect,
    colors: [Color32; 4],
}

impl WindowWash {
    const STOPS: [f32; 4] = [0.0, 0.46, 0.64, 1.0];

    pub(super) fn new(p: &Palette, bounds: Rect, presence: f32) -> Option<Self> {
        if !tinted(p) || !bounds.is_positive() || presence <= 0.0 {
            return None;
        }
        let [top, middle, bottom] = tones(p);
        let colors = [top, middle, middle, bottom].map(|c| c.gamma_multiply(0.78 * presence));
        Some(Self { bounds, colors })
    }

    pub(super) fn at(&self, y: f32) -> Color32 {
        let t = ((y - self.bounds.top()) / self.bounds.height()).clamp(0.0, 1.0);
        let i = Self::STOPS[1..3].partition_point(|&stop| t > stop);
        let fraction = egui::remap(t, Self::STOPS[i]..=Self::STOPS[i + 1], 0.0..=1.0);
        self.colors[i].lerp_to_gamma(self.colors[i + 1], fraction)
    }

    // Keep the colour stops between the curved caps, even on a short
    // panel. The docked window needs only the original four rows.
    fn mesh(&self, radius: f32) -> Mesh {
        const STEPS: usize = 16;
        let rect = self.bounds;
        let r = radius.min(rect.size().min_elem() * 0.5);
        let mut samples = [0.0; Self::STOPS.len() + 2 * STEPS];
        let (stops, arcs) = samples.split_at_mut(Self::STOPS.len());
        stops.copy_from_slice(&Self::STOPS.map(|t| rect.top() + rect.height() * t));
        let rows = if r > 0.0 {
            for (step, pair) in arcs.as_chunks_mut::<2>().0.iter_mut().enumerate() {
                let angle = std::f32::consts::FRAC_PI_2 * (step + 1) as f32 / STEPS as f32;
                let dy = r * (1.0 - angle.cos());
                pair[0] = rect.top() + dy;
                pair[1] = rect.bottom() - dy;
            }
            samples.sort_unstable_by(f32::total_cmp);
            &samples[..]
        } else {
            &stops[..]
        };
        let mut mesh = Mesh::default();
        for (i, &y) in rows.iter().enumerate() {
            let dy = (r - (y - rect.top()).min(rect.bottom() - y)).max(0.0);
            let inset = r - (r * r - dy * dy).max(0.0).sqrt();
            let tint = self.at(y);
            mesh.colored_vertex(pos2(rect.left() + inset, y), tint);
            mesh.colored_vertex(pos2(rect.right() - inset, y), tint);
            if i > 0 {
                let b = i as u32 * 2;
                mesh.add_triangle(b - 2, b - 1, b);
                mesh.add_triangle(b, b - 1, b + 1);
            }
        }
        mesh
    }
}

pub(super) fn chrome(painter: &egui::Painter, p: &Palette, rect: Rect, radius: u8, presence: f32) {
    if let Some(wash) = WindowWash::new(p, rect, presence) {
        painter.add(Shape::mesh(wash.mesh(f32::from(radius))));
    }
}

/// Use the same curve as the stroke, including where the platform clamps
/// a short row to a capsule. A linear colour field needs no interior vertices.
fn wash(rect: Rect, radius: f32, from: Color32, to: Color32) -> Shape {
    let mut mesh = Mesh::default();
    for (i, (at, _)) in glass::outline(rect, radius, 6).into_iter().enumerate() {
        let t = (at.x - rect.left()) / rect.width().max(1.0);
        mesh.colored_vertex(at, from.lerp_to_gamma(to, t.clamp(0.0, 1.0)));
        if i >= 2 {
            mesh.add_triangle(0, i as u32 - 1, i as u32);
        }
    }
    Shape::mesh(mesh)
}

pub(super) fn page(painter: &egui::Painter, rect: Rect, p: &Palette) {
    if tinted(p) && rect.is_positive() {
        let [top, middle, bottom] = tones(p);
        let corners = theme::content_corners(p);
        if corners != CornerRadius::same(corners.nw) {
            // Flush seams and native title rows can have square corners
            // on just one side. Preserve all four corners of their mask.
            painter.rect_filled(rect, corners, theme::mix(middle, top, 0.30));
            return;
        }
        painter.add(wash(
            rect,
            f32::from(corners.nw),
            theme::mix(middle, top, 0.45),
            theme::mix(middle, bottom, 0.4),
        ));
    }
}

fn plate(ui: &Ui, rect: Rect, p: &Palette, t: f32) {
    if !rect.is_positive() || t <= 0.0 {
        return;
    }
    let painter = ui.painter();
    let radius = p.corner(Tier::Row);
    let edge = theme::mix(p.accent_ink(), p.text, 0.30);
    if p.translucency == theme::Translucency::LiquidGlass {
        let a = theme::mix(p.accent, edge, 0.33);
        let b = theme::mix(p.accent, p.surface, 0.4);
        let alpha = if p.dark { 0.23 } else { 0.17 };
        painter.add(wash(
            rect,
            p.rounding(Tier::Row, rect),
            a.gamma_multiply(alpha * t),
            b.gamma_multiply(0.16 * t),
        ));
        painter.rect_stroke(
            rect,
            radius,
            Stroke::new(
                1.0,
                theme::mix(p.text, p.accent, 0.5).gamma_multiply(0.22 * t),
            ),
            StrokeKind::Inside,
        );
    } else {
        painter.extend(glass::shapes(
            rect,
            p,
            Glass::tier(Tier::Row)
                .strength(t * 0.95)
                .glow(t * 0.75)
                .tint(p.active)
                .no_shadow(),
        ));
    }
}

fn beam(ui: &Ui, rect: Rect, p: &Palette, t: f32, offset: f32) {
    let edge = theme::mix(p.accent_ink(), p.text, 0.30);
    let painter = ui.painter();
    let centre = pos2(rect.left() + 4.0, rect.center().y + offset);
    let bar = Rect::from_center_size(centre, vec2(2.5, (16.0 + offset.abs().min(8.0)) * t));
    if p.translucency.is_translucent() {
        painter.rect_filled(bar.expand(1.5), 3, edge.gamma_multiply(0.14 * t));
    }
    painter.rect_filled(bar, 2, edge.gamma_multiply(t));
}

pub(super) fn selection(ui: &Ui, rect: Rect, p: &Palette, t: f32) {
    plate(ui, rect, p, t);
    beam(ui, rect, p, t, 0.0);
}

/// Exactly one light follows the active tab. Its path lives in scroll
/// coordinates, so scrolling never pulls it away from its row. The second
/// split pane keeps a dim, stationary marker of its own.
pub(super) fn tab(ui: &Ui, rect: Rect, p: &Palette, t: f32, style: &TabRowStyle<'_>) {
    plate(ui, rect, p, t);
    if style.selected {
        let origin = ui
            .ctx()
            .data(|d| d.get_temp::<f32>(spaces::tab_list_origin_id()))
            .unwrap_or_default();
        let id = Id::unique(("active_tab_light", style.workspace, style.folder));
        let offset = motion::slide(ui.ctx(), id, rect.center().y - origin, p.material.animation);
        // Long jumps can cross a heading, or span several screens. Limit
        // travel to the neighbouring three rows.
        let reach = 3.0 * rect.height();
        let offset = offset.clamp(-reach, reach) * (1.0 - t);
        beam(ui, rect, p, 1.0, offset);
    } else if style.split == TabSplit::Beside {
        beam(ui, rect, p, t, 0.0);
    }
}

pub(super) fn marker(ui: &Ui, center: egui::Pos2, colour: Color32, p: &Palette) {
    let painter = ui.painter();
    if p.translucency.is_translucent() {
        for (size, alpha) in [(10.5, 0.06), (8.0, 0.12)] {
            painter.circle_filled(center, size, colour.gamma_multiply(alpha));
        }
    }
    painter.circle_filled(center, 5.5, colour);
    painter.circle_stroke(center, 5.5, Stroke::new(0.8, p.text.gamma_multiply(0.26)));
    painter.circle_filled(center - vec2(1.6, 2.1), 1.8, Color32::from_white_alpha(126));
}

/// A narrow keycap, aligned to the end of its row.
pub(super) fn shortcut(ui: &Ui, rect: Rect, p: &Palette, shortcut: &str) -> f32 {
    let painter = ui.painter();
    let text = painter.layout_no_wrap(
        shortcut.to_owned(),
        FontId::proportional(11.0),
        p.text_muted,
    );
    let w = text.size().x + 11.0;
    let key = keycap(painter, rect, p, w);
    painter.galley(key.center() - text.size() * 0.5, text, p.text_muted);
    w
}

fn keycap(painter: &egui::Painter, rect: Rect, p: &Palette, w: f32) -> Rect {
    let key = Rect::from_center_size(pos2(rect.right() - w / 2.0, rect.center().y), vec2(w, 19.0));
    let radius = p.rounding(Tier::Control, key);
    painter.rect_filled(key, radius, p.text.gamma_multiply(0.04));
    painter.rect_stroke(
        key,
        radius,
        Stroke::new(1.0, p.text.gamma_multiply(0.14)),
        StrokeKind::Inside,
    );
    key
}

/// The macOS and Linux default UI fonts don't always have a return glyph.
pub(super) fn return_key(ui: &Ui, rect: Rect, p: &Palette) -> f32 {
    let painter = ui.painter();
    let w = 24.;
    let c = keycap(painter, rect, p, w).center();
    let stroke = Stroke::new(1.25, p.text_muted);
    painter.add(Shape::line(
        vec![c + vec2(5., -4.), c + vec2(5., 1.), c + vec2(-5., 1.)],
        stroke,
    ));
    painter.add(Shape::line(
        vec![c + vec2(-2., -2.), c + vec2(-5., 1.), c + vec2(-2., 4.)],
        stroke,
    ));
    w
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn chrome_respects_the_plain_base_and_fades_without_a_midpoint_flash() {
        let resolve = |mode| {
            theme::resolve(
                mode,
                true,
                theme::AccentColor::Blue,
                &theme::Appearance::default(),
            )
        };
        let dark = resolve(theme::ThemeMode::Dark);
        let light = resolve(theme::ThemeMode::Light);
        let mut plain = dark;
        plain.appearance.base = theme::Base::Basic;
        assert!(!tinted(&plain));
        let before = tones(&theme::lerp(&dark, &light, 0.499));
        let after = tones(&theme::lerp(&dark, &light, 0.501));
        for (a, b) in before.into_iter().zip(after) {
            assert!(
                a.to_array()
                    .into_iter()
                    .zip(b.to_array())
                    .all(|(x, y)| x.abs_diff(y) <= 4)
            );
        }
    }

    #[test]
    fn corner_samples_follow_the_full_width_wash_as_the_sidebar_moves() {
        let bounds = Rect::from_min_size(pos2(7.0, 23.0), vec2(1120.0, 760.0));
        for mode in [theme::ThemeMode::Light, theme::ThemeMode::Dark] {
            let mut p = theme::resolve(
                mode,
                true,
                theme::AccentColor::Blue,
                &theme::Appearance::default(),
            );
            p.appearance.base = theme::Base::Neutral;
            p.translucency = theme::Translucency::LiquidGlass;
            assert!(WindowWash::new(&p, bounds, 0.0).is_none());
            for presence in [0.25, 0.5, 1.0] {
                let wash = WindowWash::new(&p, bounds, presence).unwrap();
                let mesh = wash.mesh(0.0);
                assert!(mesh.is_valid());
                assert_eq!(mesh.vertices.len(), 8);
                for pair in mesh.vertices.as_chunks::<2>().0 {
                    assert_eq!(pair[0].pos.x, bounds.left());
                    assert_eq!(pair[1].pos.x, bounds.right());
                    assert_eq!(pair[0].color, pair[1].color);
                    assert_eq!(wash.at(pair[0].pos.y), pair[0].color);
                }
                assert_eq!(wash.at(bounds.top() - 1.5), wash.colors[0]);
                assert_eq!(wash.at(bounds.bottom() + 1.5), wash.colors[3]);
                assert_eq!(wash.at(bounds.center().y), wash.colors[1]);
            }
            p.translucency = theme::Translucency::Solid;
            assert!(WindowWash::new(&p, bounds, 1.0).is_none());
        }
    }

    #[test]
    fn sidebar_wash_follows_the_glass_throughout_the_slide() {
        let p = theme::resolve(
            theme::ThemeMode::Dark,
            true,
            theme::AccentColor::Mint,
            &theme::Appearance::default(),
        )
        .with_translucency(theme::Translucency::LiquidGlass);
        let radius = crate::overlay_glass::Role::Sidebar.radius();
        for offset in [0.0, -117.5, -244.0] {
            for height in [800.0, 27.0] {
                let rect = Rect::from_min_size(pos2(offset, 0.0), vec2(248.0, height));
                let panel = crate::overlay_glass::Role::Sidebar.paint_rect(rect);
                let wash = WindowWash::new(&p, panel, 1.0).unwrap();
                let mesh = wash.mesh(f32::from(radius));
                assert!(mesh.is_valid());
                let r = f32::from(radius).min(height * 0.5);
                let core = panel.shrink(r);
                for v in &mesh.vertices {
                    assert!(core.distance_to_pos(v.pos) <= r + 0.001);
                    assert_eq!(v.color, wash.at(v.pos.y));
                }
                // Bleed off the left window edge. Leave both outer corners clear.
                assert!(mesh.vertices[0].pos.x <= rect.left());
                assert_eq!(mesh.vertices[1].pos.x, rect.right() - r);
                assert_eq!(mesh.vertices.last().unwrap().pos.x, rect.right() - r);
                assert!(mesh.vertices.iter().any(|v| v.pos.x == rect.right()));
            }
        }
    }

    #[test]
    fn all_glass_stops_follow_the_live_accent_in_both_themes() {
        for dark in [false, true] {
            let resolve = |accent| {
                theme::resolve(
                    theme::ThemeMode::Auto,
                    dark,
                    accent,
                    &theme::Appearance::default(),
                )
            };
            let red = resolve(theme::AccentColor::Custom(230, 40, 40));
            let blue = resolve(theme::AccentColor::Custom(40, 40, 230));
            for (warm, cool) in tones(&red).into_iter().zip(tones(&blue)) {
                assert!(warm.r() > warm.b() && cool.b() > cool.r());
                assert_eq!(warm.a(), cool.a());
            }
        }
    }

    #[test]
    fn curved_fill_stays_inside_short_rows() {
        for size in [vec2(210.0, 34.0), vec2(24.0, 14.0), vec2(1.0, 1.0)] {
            let rect = Rect::from_min_size(pos2(0.0, 5.0), size);
            let Shape::Mesh(mesh) = wash(rect, 24.0, Color32::RED, Color32::BLUE) else {
                panic!()
            };
            assert!(mesh.is_valid());
            assert!(
                mesh.vertices
                    .iter()
                    .all(|v| rect.expand(0.001).contains(v.pos))
            );
            assert!(mesh.vertices.iter().any(|v| v.color == Color32::BLUE));
            assert!(mesh.vertices.iter().any(|v| v.color == Color32::RED));
        }
    }
}
