//! Bridge for browser chrome drawn by egui over an AppKit material.
//!
//! Egui owns layout, hit testing, focus, and accessibility. Its overlay ink
//! is painted into a transparent buffer and displayed as the AppKit glass
//! view's content. The window's original framebuffer stays intact beneath
//! the glass, so AppKit samples the actual page and chrome as they move.
//!
//! On Windows, with Mica or Acrylic behind the window, a surface instead
//! erases the framebuffer under itself before its ink is drawn, so the
//! window's own system material shows through it.

use egui::{Context, InnerResponse, Rect, Ui};

use crate::theme::{CORNERS, Tier};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Role {
    Menu,
    Panel,
    Sidebar,
    DockedSidebar,
    Dialog,
    Status,
    Tooltip,
    Field,
    Tab,
    Pill,
    SearchPill,
    DashboardCard,
    DashboardControl,
    DashboardDragPreview,
}

impl Role {
    pub(crate) fn radius(self) -> u8 {
        let tier = match self {
            Self::Menu => Tier::Menu,
            Self::Panel | Self::Sidebar => Tier::Floating,
            Self::DockedSidebar => return 0,
            Self::Dialog => Tier::Dialog,
            Self::Status | Self::Tooltip => Tier::Tooltip,
            Self::Field => Tier::Field,
            Self::Tab => Tier::Row,
            Self::Pill => Tier::Pill,
            Self::SearchPill => Tier::Hero,
            Self::DashboardCard | Self::DashboardDragPreview => Tier::Tile,
            // A card one row high, which is a capsule where there are any.
            #[cfg(not(target_os = "windows"))]
            Self::DashboardControl => Tier::Pill,
            #[cfg(target_os = "windows")]
            Self::DashboardControl => Tier::Tile,
        };
        CORNERS.of(tier)
    }

    /// The window owns the left corners. Extend the material and its
    /// lighting past that edge, leaving the capture and hit area unchanged.
    pub(crate) fn paint_rect(self, rect: Rect) -> Rect {
        if self == Self::Sidebar {
            rect.with_min_x(rect.left() - f32::from(self.radius()))
        } else {
            rect
        }
    }

    #[cfg(target_os = "macos")]
    fn is_sidebar(self) -> bool {
        matches!(self, Self::Sidebar | Self::DockedSidebar)
    }

    /// The wash of the window's own ground under the ink of a surface that
    /// floats over the page: a menu, a card, a dialog, a notification or a
    /// tooltip. On macOS these are glass, which blurs the page beneath. An
    /// effect view in the window does not blur the page, so a busy page
    /// showed sharp through a menu and competed with its items; plain clear
    /// glass let it through too. On Windows they show what is behind the
    /// window, and a vivid wallpaper left a dialog's small print unreadable.
    #[cfg(any(target_os = "macos", target_os = "windows"))]
    fn wash(self, ctx: &Context) -> Option<egui::Color32> {
        let floats = matches!(
            self,
            Self::Menu | Self::Panel | Self::Dialog | Self::Status | Self::Tooltip
        );
        floats.then(|| {
            if ctx.theme() == egui::Theme::Dark {
                egui::Color32::from_rgba_unmultiplied(28, 28, 31, 168)
            } else {
                egui::Color32::from_rgba_unmultiplied(250, 250, 252, 178)
            }
        })
    }
}

pub(crate) struct Surface {
    /// How much of a native surface is there, its ink included.
    opacity: f32,
    /// The pointer's light falls on its edge. A page of Heion's own lights
    /// what it draws itself.
    lit: bool,
    #[cfg(target_os = "macos")]
    capture: Option<macos::Capture>,
    #[cfg(target_os = "windows")]
    capture: Option<windows::Capture>,
}

impl Surface {
    pub(crate) fn begin(ui: &Ui) -> Self {
        Self::begin_if(ui, true)
    }

    /// A surface of a page of Heion's own, whose glass goes with what is
    /// behind the page and not with the browser's. On the Mac it is the
    /// system's, which takes in the page under it. On Windows the system's is
    /// a hole through to what is behind the window, where the page's own
    /// background would be missing, so there it draws itself.
    pub(crate) fn begin_page(ui: &Ui, liquid: bool) -> Self {
        let mut surface = Self::begin_if(ui, liquid && cfg!(target_os = "macos"));
        surface.lit = false;
        surface
    }

    pub(crate) fn begin_if(ui: &Ui, capture: bool) -> Self {
        let capture = capture && !crate::shot::draws_glass();
        let _ = (ui, capture);
        Self {
            opacity: 1.0,
            lit: true,
            #[cfg(target_os = "macos")]
            capture: if capture {
                macos::Capture::begin(ui)
            } else {
                None
            },
            #[cfg(target_os = "windows")]
            capture: if capture {
                windows::Capture::begin(ui)
            } else {
                None
            },
        }
    }

    /// Fade a native surface as a whole, for one that is arriving. Anything
    /// else is drawn by egui, whose own opacity fades it.
    pub(crate) fn fade(mut self, opacity: f32) -> Self {
        self.opacity = opacity;
        self
    }

    pub(crate) fn is_native(&self) -> bool {
        #[cfg(any(target_os = "macos", target_os = "windows"))]
        {
            self.capture.is_some()
        }
        #[cfg(not(any(target_os = "macos", target_os = "windows")))]
        {
            false
        }
    }

    pub(crate) fn text_edit<'a>(&self, edit: egui::TextEdit<'a>) -> egui::TextEdit<'a> {
        if self.is_native() {
            edit.background_color(egui::Color32::TRANSPARENT)
        } else {
            edit
        }
    }

    /// Leave the edge to whoever draws the surface.
    pub(crate) fn unlit(mut self) -> Self {
        self.lit = false;
        self
    }

    pub(crate) fn finish(self, ui: &Ui, rect: Rect, role: Role) {
        self.finish_on(ui.painter(), rect, role);
    }

    fn finish_on(self, painter: &egui::Painter, rect: Rect, role: Role) {
        if self.lit && self.is_native() && !matches!(role, Role::Tooltip | Role::DockedSidebar) {
            let radius = f32::from(role.radius()).min(rect.size().min_elem() * 0.5);
            let dark = painter.ctx().theme() == egui::Theme::Dark;
            crate::rim::touch(painter, role.paint_rect(rect), radius, dark);
        }
        #[cfg(any(target_os = "macos", target_os = "windows"))]
        if let Some(capture) = self.capture {
            capture.finish(painter, rect, role, self.opacity);
        }
    }
}

pub(crate) fn text_field(ui: &mut Ui, edit: egui::TextEdit<'_>) -> egui::text_edit::TextEditOutput {
    let surface = Surface::begin(ui);
    // Drawn like the search field in Settings: the field fill, lightened over
    // glass so the glass still shows, the text centred in a field as tall as
    // a button.
    let fill = ui.visuals().extreme_bg_color;
    let edit = edit
        .align(egui::Align2::LEFT_CENTER)
        .margin(egui::Margin::symmetric(12, 6));
    let edit = if surface.is_native() {
        edit.background_color(fill.gamma_multiply(0.6))
    } else {
        edit
    };
    let output = edit.show(ui);
    let rect = output.response.rect;
    crate::widgets::outline_field(ui, &output.response, rect);
    surface.unlit().finish(ui, rect, Role::Field);
    output
}

/// Give a fixed-height panel a scrollable body while leaving its header and
/// actions outside the scrolling region.
pub(crate) fn scroll_body<R>(ui: &mut Ui, rect: Rect, add: impl FnOnce(&mut Ui) -> R) -> R {
    let mut body = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(rect)
            .layout(egui::Layout::top_down(egui::Align::Min)),
    );
    body.set_clip_rect(ui.clip_rect().intersect(rect));
    egui::ScrollArea::vertical()
        .max_height(rect.height().max(0.0))
        .auto_shrink([false, false])
        .show(&mut body, add)
        .inner
}

pub(crate) fn row_label(ui: &Ui, rect: Rect, label: &str, font: egui::FontId, ink: egui::Color32) {
    let mut job = egui::text::LayoutJob::simple_singleline(label.to_owned(), font, ink);
    job.wrap = egui::text::TextWrapping::truncate_at_width(rect.width().max(0.0));
    let galley = ui.painter().layout_job(job);
    ui.painter().galley(
        egui::pos2(rect.left(), rect.center().y - galley.size().y * 0.5),
        galley,
        ink,
    );
}

const MENU_MARGIN: i8 = 8;

fn menu_style(style: &mut egui::Style) {
    egui::containers::menu::menu_style(style);
    style.spacing.menu_margin = egui::Margin::same(MENU_MARGIN);
    style.spacing.button_padding = egui::vec2(8.0, 3.0);
    style.visuals.window_fill = egui::Color32::TRANSPARENT;
    style.visuals.window_stroke = egui::Stroke::NONE;
    style.visuals.popup_shadow = egui::epaint::Shadow::NONE;
    style.visuals.menu_corner_radius = egui::CornerRadius::same(Role::Menu.radius());
    style.wrap_mode = Some(egui::TextWrapMode::Truncate);
}

pub(crate) fn tooltip(
    response: egui::Response,
    palette: &crate::theme::Palette,
    label: impl Into<String>,
) -> egui::Response {
    use egui::{Align2, FontId, Frame, RectAlign, Shape, Stroke, StrokeKind, Tooltip, vec2};

    let mut tip = Tooltip::for_enabled(&response).gap(7.0);
    let id = response.id.with("glass-tooltip-start");
    let ctx = &response.ctx;
    if !tip.popup.is_open() {
        ctx.data_mut(|data| data.remove_temp::<f64>(id));
        return response;
    }
    let now = ctx.input(|input| input.time);
    let started = ctx.data_mut(|data| *data.get_temp_mut_or_insert_with(id, || now));
    let duration = f64::from(palette.material.animation.min(0.18));
    let progress = if duration > 0.0 {
        crate::glass::ease_out(((now - started) / duration).clamp(0.0, 1.0) as f32)
    } else {
        1.0
    };
    if progress < 1.0 {
        ctx.request_repaint();
    }

    let label = label.into();
    let galley = ctx.fonts_mut(|fonts| {
        fonts.layout(
            label.clone(),
            FontId::proportional(12.5),
            palette.text,
            220.0,
        )
    });
    let size = galley.size() + vec2(20.0, 10.0);
    tip = tip.width(size.x).accessible_name(label);
    tip.popup = tip.popup.align(RectAlign::TOP).frame(Frame::NONE);
    tip.show(|ui| {
        let (_, end) = ui.allocate_space(size);
        let start = response.rect.shrink(2.0);
        let rect = Rect::from_min_max(
            start.min.lerp(end.min, progress),
            start.max.lerp(end.max, progress),
        );
        let surface = Surface::begin(ui);
        let radius = Role::Tooltip.radius();
        let painter = ui.painter();
        if !surface.is_native() {
            painter.add(Shape::rect_filled(rect, radius, palette.surface));
            painter.rect_stroke(
                rect,
                radius,
                Stroke::new(1.0, palette.border),
                StrokeKind::Inside,
            );
        }
        let origin = Align2::CENTER_CENTER
            .align_size_within_rect(galley.size(), rect)
            .min;
        painter
            .with_clip_rect(rect)
            .galley_with_override_text_color(origin, galley, palette.text.gamma_multiply(progress));
        surface.finish(ui, rect, Role::Tooltip);
    });
    response
}

fn enabled(ctx: &Context) -> bool {
    let _ = ctx;
    #[cfg(target_os = "macos")]
    {
        macos::enabled(ctx)
    }
    #[cfg(target_os = "windows")]
    {
        windows::enabled(ctx)
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        false
    }
}

/// The Area's final response includes the frame and any scrollbars.
#[derive(Default)]
struct MenuSurface(Option<(Surface, egui::Painter, egui::Id, Rect)>);

impl MenuSurface {
    fn draw<R>(&mut self, ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
        let surface = Surface::begin(ui);
        let result = add(ui);
        if surface.is_native() {
            self.0 = Some((
                surface,
                ui.painter().clone(),
                ui.layer_id().id,
                ui.min_rect().expand(f32::from(MENU_MARGIN)),
            ));
        }
        result
    }

    fn finish(self, ctx: &Context, rect: Option<Rect>) {
        if let Some((surface, painter, id, measured)) = self.0 {
            let rect = rect
                .or_else(|| ctx.read_response(id).map(|response| response.rect))
                .filter(|rect| rect.is_finite() && rect.is_positive())
                .unwrap_or(measured);
            surface.finish_on(&painter, rect, Role::Menu);
        }
    }
}

pub(crate) fn popup<R>(
    popup: egui::Popup<'_>,
    ctx: &Context,
    add: impl FnOnce(&mut Ui) -> R,
) -> Option<InnerResponse<R>> {
    if !enabled(ctx) {
        let shown = popup.show(add);
        if let Some(shown) = &shown {
            light_menu(ctx, &shown.response);
        }
        return shown;
    }
    let mut surface = MenuSurface::default();
    let result = popup.style(menu_style).show(|ui| surface.draw(ui, add));
    surface.finish(ctx, result.as_ref().map(|shown| shown.response.rect));
    result
}

/// The pointer's light on the edge of a menu egui drew.
fn light_menu(ctx: &Context, menu: &egui::Response) {
    let style = ctx.global_style();
    crate::rim::touch(
        &ctx.layer_painter(menu.layer_id),
        menu.rect,
        f32::from(style.visuals.menu_corner_radius.nw),
        style.visuals.dark_mode,
    );
}

pub(crate) fn context_menu(response: &egui::Response, add: impl FnOnce(&mut Ui)) {
    popup(egui::Popup::context_menu(response), &response.ctx, add);
}

pub(crate) fn submenu(ui: &mut Ui, label: impl Into<egui::WidgetText>, add: impl FnOnce(&mut Ui)) {
    let mut surface = MenuSurface::default();
    ui.menu_button(label.into(), |ui| surface.draw(ui, add));
    surface.finish(ui.ctx(), None);
}

pub(crate) trait ComboBoxGlassExt {
    fn show_glass<R>(self, ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R)
    -> InnerResponse<Option<R>>;
}

impl ComboBoxGlassExt for egui::ComboBox<'_> {
    fn show_glass<R>(
        self,
        ui: &mut Ui,
        add: impl FnOnce(&mut Ui) -> R,
    ) -> InnerResponse<Option<R>> {
        let response = if enabled(ui.ctx()) {
            let mut surface = MenuSurface::default();
            let response = self
                .popup_style(menu_style.into())
                .show_ui(ui, |ui| surface.draw(ui, add));
            surface.finish(ui.ctx(), None);
            response
        } else {
            self.show_ui(ui, add)
        };
        crate::widgets::outline(
            ui,
            response.response.rect,
            f32::from(Role::Field.radius()),
            0.0,
        );
        response
    }
}

#[cfg(target_os = "macos")]
pub(crate) use macos::GlassOverlays;
#[cfg(target_os = "windows")]
pub(crate) use windows::prepare as prepare_windows;

/// Windows: a surface is a hole in the framebuffer through to the window's
/// Mica or Acrylic, with its ink drawn over the hole.
#[cfg(target_os = "windows")]
mod windows {
    use std::sync::{Arc, Mutex};

    use egui::{Color32, Id, Rect, Shape, Stroke, StrokeKind, Ui};
    use egui_glow::CallbackFn;

    use super::Role;
    use crate::backdrop::Eraser;

    fn eraser_id() -> Id {
        Id::unique("heion_windows_system_material")
    }

    /// Start a frame: with an eraser while the window has a system material
    /// behind it, and without one otherwise, when surfaces draw themselves.
    pub(crate) fn prepare(ctx: &egui::Context, eraser: Option<Arc<Mutex<Eraser>>>) {
        ctx.data_mut(|data| match eraser {
            Some(eraser) => {
                data.insert_temp(eraser_id(), eraser);
            },
            None => data.remove::<Arc<Mutex<Eraser>>>(eraser_id()),
        });
    }

    pub(super) fn enabled(ctx: &egui::Context) -> bool {
        ctx.data(|data| data.get_temp::<Arc<Mutex<Eraser>>>(eraser_id()).is_some())
    }

    pub(super) struct Capture {
        eraser: Arc<Mutex<Eraser>>,
        start: egui::layers::ShapeIdx,
        wash: egui::layers::ShapeIdx,
    }

    impl Capture {
        pub(super) fn begin(ui: &Ui) -> Option<Self> {
            if !ui.is_visible() || ui.is_sizing_pass() {
                return None;
            }
            let eraser = ui
                .ctx()
                .data(|data| data.get_temp::<Arc<Mutex<Eraser>>>(eraser_id()))?;
            // Marks where the surface starts in its layer, so the hole is
            // made under the surface's ink and over whatever came before.
            Some(Self {
                eraser,
                start: ui.painter().add(Shape::Noop),
                wash: ui.painter().add(Shape::Noop),
            })
        }

        pub(super) fn finish(self, painter: &egui::Painter, rect: Rect, role: Role, opacity: f32) {
            let ctx = painter.ctx();
            let screen = ctx.content_rect();
            // Surfaces inside a scrolling list or a field stop at its edge;
            // floating ones may reach anywhere in the window.
            let clip = match role {
                Role::Field
                | Role::Tab
                | Role::SearchPill
                | Role::DashboardCard
                | Role::DashboardControl
                | Role::DashboardDragPreview => painter.clip_rect(),
                _ => screen,
            };
            let visible = rect.intersect(screen).intersect(clip);
            if !visible.is_positive() || !visible.is_finite() {
                return;
            }
            let rect = role.paint_rect(rect);
            let radius = f32::from(role.radius());
            // A field or a pinned tab belongs to what it stands on, so it
            // keeps most of the tint there: bare material turned it into a
            // block in the wallpaper's colour.
            let share = opacity
                * match role {
                    Role::Field | Role::Tab => 0.3,
                    _ => 1.0,
                };
            let eraser = self.eraser;
            painter.set(
                self.start,
                egui::PaintCallback {
                    rect,
                    callback: Arc::new(CallbackFn::new(move |info, painter| {
                        let view = info.viewport_in_pixels();
                        let clip = info.clip_rect_in_pixels();
                        let Ok(mut eraser) = eraser.lock() else {
                            return;
                        };
                        eraser.erase_rounded_rect(
                            painter.gl(),
                            [
                                view.left_px,
                                view.from_bottom_px,
                                view.width_px,
                                view.height_px,
                            ],
                            radius * info.pixels_per_point,
                            [
                                clip.left_px,
                                clip.from_bottom_px,
                                clip.width_px,
                                clip.height_px,
                            ],
                            share,
                        );
                    })),
                },
            );
            if let Some(wash) = role.wash(ctx) {
                // The outline of a menu egui draws, as light on a pale wash
                // is no edge. Both belong to the material and are there with
                // it at once, while the ink over them may still be fading in.
                let edge = ctx.global_style().visuals.window_stroke;
                ctx.layer_painter(painter.layer_id())
                    .with_clip_rect(painter.clip_rect())
                    .set(
                        self.wash,
                        egui::epaint::RectShape::new(
                            rect,
                            radius,
                            wash.gamma_multiply(opacity),
                            Stroke::new(edge.width, edge.color.gamma_multiply(opacity)),
                            StrokeKind::Inside,
                        ),
                    );
            } else if !matches!(role, Role::DockedSidebar | Role::Tab) {
                // Fluent's edge: a hairline of light. A docked sidebar meets
                // the window's own edge, and a tab row sits inside the
                // sidebar's, so neither takes one.
                painter.with_clip_rect(clip).rect_stroke(
                    rect,
                    radius,
                    Stroke::new(1.0, Color32::from_white_alpha(22)),
                    StrokeKind::Inside,
                );
            }
        }
    }
}

#[cfg(target_os = "macos")]
mod macos {
    use std::sync::{Arc, Mutex};

    use super::Role;
    use egui::{Id, PaintCallbackInfo, Rect, Shape, Ui};
    use egui_glow::CallbackFn;
    use glow::HasContext as _;
    use objc2::rc::Retained;
    use objc2::runtime::AnyObject;
    use objc2::{AnyThread, MainThreadMarker, MainThreadOnly, define_class, runtime::AnyClass};
    use objc2_app_kit::{
        NSGlassEffectContainerView, NSGlassEffectView, NSView, NSVisualEffectBlendingMode,
        NSVisualEffectMaterial, NSVisualEffectState, NSVisualEffectView, NSWindowOrderingMode,
    };
    use objc2_foundation::{NSDictionary, NSNumber, NSPoint, NSRect, NSSize};
    use objc2_io_surface::{
        IOSurface, IOSurfacePropertyKeyBytesPerElement, IOSurfacePropertyKeyHeight,
        IOSurfacePropertyKeyPixelFormat, IOSurfacePropertyKeyWidth,
    };
    use objc2_quartz_core::CALayer;
    use winit::raw_window_handle::HasWindowHandle;

    define_class!(
        #[unsafe(super(NSView))]
        #[thread_kind = MainThreadOnly]
        #[name = "HeionGlassOverlayHost"]
        #[ivars = ()]
        struct Host;

        impl Host {
            #[unsafe(method(hitTest:))]
            fn hit_test(&self, _point: NSPoint) -> *mut NSView {
                // The window's egui view handles all interaction.
                std::ptr::null_mut()
            }

            #[unsafe(method(isAccessibilityHidden))]
            fn is_accessibility_hidden(&self) -> bool {
                // AccessKit supplies the interactive UI to assistive technology.
                true
            }
        }
    );

    enum Effect {
        Glass(Retained<NSGlassEffectView>),
        Frost(Retained<NSVisualEffectView>),
        Plain(Retained<NSView>),
    }

    impl Role {
        fn is_content(self) -> bool {
            matches!(
                self,
                Self::DashboardCard
                    | Self::DashboardControl
                    | Self::DashboardDragPreview
                    | Self::SearchPill
                    | Self::Field
            )
        }

        fn frost(self) -> Option<NSVisualEffectMaterial> {
            match self {
                Self::Field | Self::Tab => Some(NSVisualEffectMaterial::Popover),
                _ => None,
            }
        }
    }

    impl Effect {
        fn new(role: Role, mtm: MainThreadMarker) -> Option<Self> {
            if role == Role::DashboardDragPreview {
                // The outline is transparent ink positioned above the cards
                // in the same AppKit plane. It has no glass effect of its own.
                return Some(Self::Plain(NSView::initWithFrame(
                    NSView::alloc(mtm),
                    NSRect::ZERO,
                )));
            }
            if let Some(material) = role.frost() {
                let frost =
                    NSVisualEffectView::initWithFrame(NSVisualEffectView::alloc(mtm), NSRect::ZERO);
                frost.setMaterial(material);
                frost.setBlendingMode(NSVisualEffectBlendingMode::WithinWindow);
                // Fields and tabs sample the same material as the window,
                // including when AppKit dims the window controls.
                frost.setState(NSVisualEffectState::Active);
                frost.setWantsLayer(true);
                Some(Self::Frost(frost))
            } else {
                crate::vibrancy::new_glass_view().map(Self::Glass)
            }
        }

        fn view(&self) -> &NSView {
            match self {
                Self::Glass(view) => view,
                Self::Frost(view) => view,
                Self::Plain(view) => view,
            }
        }

        fn set_radius(&self, radius: f64) {
            match self {
                Self::Glass(view) => {
                    if view.cornerRadius() != radius {
                        view.setCornerRadius(radius);
                    }
                },
                Self::Frost(view) => {
                    if let Some(layer) = view.layer()
                        && layer.cornerRadius() != radius
                    {
                        layer.setCornerRadius(radius);
                        layer.setMasksToBounds(true);
                    }
                },
                Self::Plain(_) => {},
            }
        }
    }

    struct Material {
        effect: Effect,
        role: Role,
    }

    impl Material {
        fn new(role: Role, mtm: MainThreadMarker) -> Option<Self> {
            let effect = Effect::new(role, mtm)?;
            Some(Self { effect, role })
        }

        fn place(&mut self, frame: NSRect, zoom: f64) {
            let radius = (f64::from(self.role.radius()) * zoom)
                .min(frame.size.width.min(frame.size.height) / 2.0);
            self.effect.set_radius(radius);
            if self.effect.view().frame() != frame {
                self.effect.view().setFrame(frame);
            }
        }
    }

    struct Layer {
        root: Retained<NSView>,
        material: Material,
        content: Retained<NSView>,
        ink: Retained<NSView>,
        ink_layer: Retained<CALayer>,
        decorations: Vec<Material>,
    }

    pub(crate) struct GlassOverlays {
        content: Retained<NSView>,
        host: Retained<Host>,
        container: Retained<NSGlassEffectContainerView>,
        surfaces: Retained<NSView>,
        underlays: Retained<NSView>,
        sidebar: Layer,
        layers: Vec<Option<Layer>>,
        renderer: Arc<Mutex<Renderer>>,
    }

    impl GlassOverlays {
        pub(crate) fn install(window: &impl HasWindowHandle) -> Option<Self> {
            let mtm = MainThreadMarker::new()?;
            crate::vibrancy::glass_class()?;
            let content = crate::vibrancy::content_view(window)?;
            let allocated = Host::alloc(mtm).set_ivars(());
            // SAFETY: Host inherits NSView's designated initializer, with its ivars set.
            let host: Retained<Host> =
                unsafe { objc2::msg_send![super(allocated), initWithFrame: content.frame()] };
            host.setHidden(true);
            host.setClipsToBounds(true);
            let class = AnyClass::get(c"NSGlassEffectContainerView")?;
            // SAFETY: the class exists on this OS and AppKit views are
            // allocated on the main thread.
            let container: Retained<NSGlassEffectContainerView> =
                unsafe { objc2::msg_send![class, new] };
            let surfaces = NSView::initWithFrame(NSView::alloc(mtm), host.bounds());
            container.setContentView(Some(&surfaces));
            let underlays = NSView::initWithFrame(NSView::alloc(mtm), host.bounds());
            let sidebar = Layer::new(Role::Sidebar, mtm)?;
            sidebar.root.setHidden(true);
            // AppKit can elevate and merge glass in the popup container.
            // Keep the sidebar in its own permanent plane between content
            // controls and popups so changes to either cannot reorder it.
            host.addSubview(&underlays);
            host.addSubview_positioned_relativeTo(
                &sidebar.root,
                NSWindowOrderingMode::Above,
                Some(&underlays),
            );
            host.addSubview_positioned_relativeTo(
                &container,
                NSWindowOrderingMode::Above,
                Some(&sidebar.root),
            );
            Some(Self {
                content,
                host,
                container,
                surfaces,
                underlays,
                sidebar,
                layers: Vec::new(),
                renderer: Default::default(),
            })
        }

        /// Start a frame and expose its renderer to popup builders during layout.
        pub(crate) fn prepare(&self, ctx: &egui::Context, size: [u32; 2], enabled: bool) -> bool {
            let mut renderer = self.renderer.lock().unwrap();
            renderer.active = 0;
            let ready = enabled && renderer.failed_size != Some(size);
            ctx.data_mut(|data| {
                if ready {
                    data.insert_temp(renderer_id(), self.renderer.clone());
                } else {
                    data.remove::<Arc<Mutex<Renderer>>>(renderer_id());
                }
            });
            ready
        }

        /// Publish in the same Core Animation transaction as the page surface.
        pub(crate) fn present(&mut self, ctx: &egui::Context) {
            let renderer = self.renderer.clone();
            let mut renderer = renderer.lock().unwrap();
            if std::mem::take(&mut renderer.repaint) {
                ctx.request_repaint();
            }
            let count = renderer.active;
            // SAFETY: the retained content view is accessed on the main thread.
            let Some(parent) = (unsafe { self.content.superview() }) else {
                return;
            };
            // SAFETY: the retained overlay host lives on the main thread.
            if unsafe { self.host.superview() }.as_deref() != Some(&*parent) {
                parent.addSubview_positioned_relativeTo(
                    &self.host,
                    NSWindowOrderingMode::Above,
                    Some(&self.content),
                );
            }
            let host_frame = self.content.frame();
            if self.host.frame() != host_frame {
                self.host.setFrame(host_frame);
            }
            let bounds = self.host.bounds();
            if self.container.frame() != bounds {
                self.container.setFrame(bounds);
                self.surfaces.setFrame(self.container.bounds());
                self.underlays.setFrame(bounds);
            }
            if self.host.isHidden() {
                self.host.setHidden(false);
            }

            let mtm = self.host.mtm();
            let zoom = f64::from(ctx.zoom_factor());
            let mut index = 0;
            let mut sidebar_visible = false;
            for frame in &mut renderer.frames[..count] {
                let layer = if frame.role.is_sidebar() {
                    sidebar_visible = true;
                    log::trace!(
                        target: "heion::sidebar",
                        "presenting sidebar at {:.2}..{:.2} ({:?})",
                        frame.material_rect().left(),
                        frame.material_rect().right(),
                        frame.role,
                    );
                    &mut self.sidebar
                } else {
                    if index == self.layers.len() {
                        self.layers.push(None);
                    }
                    let slot = &mut self.layers[index];
                    index += 1;
                    if slot
                        .as_ref()
                        .is_none_or(|layer| layer.material.role != frame.role)
                    {
                        let Some(layer) = Layer::new(frame.role, mtm) else {
                            continue;
                        };
                        let parent = if frame.role.is_content() {
                            &self.underlays
                        } else {
                            &self.surfaces
                        };
                        let previous = slot.as_ref().filter(|layer| {
                            layer.material.role.is_content() == frame.role.is_content()
                        });
                        parent.addSubview_positioned_relativeTo(
                            &layer.root,
                            NSWindowOrderingMode::Above,
                            previous.map(|layer| &*layer.root),
                        );
                        if let Some(previous) = slot.replace(layer) {
                            previous.root.removeFromSuperview();
                        }
                    }
                    slot.as_mut().unwrap()
                };
                layer.update(frame, bounds, zoom, mtm);
            }
            // Stack each plane's surfaces in the order egui painted them. A
            // layer is made when its slot changes role and was placed against
            // the slot's old layer, so over time a field or a tab made later
            // could end up above a menu painted after it, and cover it.
            for (parent, content) in [(&self.underlays, true), (&self.surfaces, false)] {
                let mut previous: Option<&NSView> = None;
                for layer in self.layers[..index]
                    .iter()
                    .flatten()
                    .filter(|layer| layer.material.role.is_content() == content)
                {
                    let subviews = parent.subviews();
                    let order: Vec<*const NSView> = subviews
                        .iter()
                        .map(|view| &*view as *const NSView)
                        .collect();
                    let at = order
                        .iter()
                        .position(|&view| std::ptr::eq(view, &*layer.root));
                    let wanted = previous.map_or(Some(0), |previous| {
                        order
                            .iter()
                            .position(|&view| std::ptr::eq(view, previous))
                            .map(|at| at + 1)
                    });
                    if at != wanted {
                        match previous {
                            Some(previous) => parent.addSubview_positioned_relativeTo(
                                &layer.root,
                                NSWindowOrderingMode::Above,
                                Some(previous),
                            ),
                            None => parent.addSubview_positioned_relativeTo(
                                &layer.root,
                                NSWindowOrderingMode::Below,
                                None,
                            ),
                        }
                    }
                    previous = Some(&layer.root);
                }
            }
            for layer in self.layers.iter().skip(index).flatten() {
                if !layer.root.isHidden() {
                    layer.root.setHidden(true);
                }
            }
            if !sidebar_visible && !self.sidebar.root.isHidden() {
                // Park the view and its shadow outside the clip. Keeping the
                // view attached avoids rebuilding its effect on the reveal.
                let frame = self.sidebar.root.frame();
                let parked = NSPoint::new(bounds.min().x - frame.size.width - 64.0, frame.origin.y);
                if frame.origin != parked {
                    self.sidebar.root.setFrameOrigin(parked);
                }
            }
        }

        pub(crate) fn destroy(&self, gl: &glow::Context) {
            self.renderer.lock().unwrap().destroy(gl);
        }
    }

    impl Layer {
        fn new(role: Role, mtm: MainThreadMarker) -> Option<Self> {
            let root = NSView::initWithFrame(NSView::alloc(mtm), NSRect::ZERO);
            let material = Material::new(role, mtm)?;
            root.addSubview(material.effect.view());
            let content = NSView::initWithFrame(NSView::alloc(mtm), NSRect::ZERO);
            if role.is_sidebar() {
                // Keep the ink and its frosted controls in the same plane
                // while the backdrop switches between docked and floating.
                root.addSubview(&content);
            } else {
                match &material.effect {
                    Effect::Glass(view) => view.setContentView(Some(&content)),
                    Effect::Frost(view) => view.addSubview(&content),
                    Effect::Plain(view) => view.addSubview(&content),
                }
            }
            let ink = NSView::initWithFrame(NSView::alloc(mtm), NSRect::ZERO);
            let ink_layer = CALayer::new();
            ink.setLayer(Some(&ink_layer));
            ink.setWantsLayer(true);
            content.addSubview(&ink);
            Some(Self {
                root,
                material,
                content,
                ink,
                ink_layer,
                decorations: Vec::new(),
            })
        }

        fn update(&mut self, frame: &Frame, bounds: NSRect, zoom: f64, mtm: MainThreadMarker) {
            let rect = frame.material_rect();
            let size = NSSize::new(
                f64::from(rect.width()) * zoom,
                f64::from(rect.height()) * zoom,
            );
            // The window owns the left corners. Move the full panel past the
            // edge instead of resizing the visible slice on each frame.
            let bleed = if frame.role == Role::Sidebar {
                f64::from(frame.role.radius()) * zoom + 2.0
            } else {
                0.0
            };
            let local = NSRect::new(
                NSPoint::new(
                    bounds.min().x + f64::from(rect.left()) * zoom - bleed,
                    bounds.max().y - f64::from(rect.bottom()) * zoom,
                ),
                NSSize::new(size.width + bleed, size.height),
            );
            if self.root.frame() != local {
                self.root.setFrame(local);
            }
            let opacity = f64::from(frame.opacity);
            if self.root.alphaValue() != opacity {
                self.root.setAlphaValue(opacity);
            }
            let material_frame = NSRect::new(NSPoint::ZERO, local.size);
            let effect = self.material.effect.view();
            let show_material = frame.role != Role::DockedSidebar;
            if effect.isHidden() == show_material {
                effect.setHidden(!show_material);
            }
            if show_material {
                self.material.place(material_frame, zoom);
            }
            if self.content.frame() != material_frame {
                self.content.setFrame(material_frame);
            }
            let relative_rect = |part: Rect| {
                NSRect::new(
                    NSPoint::new(
                        f64::from(part.left() - rect.left()) * zoom + bleed,
                        f64::from(rect.bottom() - part.bottom()) * zoom,
                    ),
                    NSSize::new(
                        f64::from(part.width()) * zoom,
                        f64::from(part.height()) * zoom,
                    ),
                )
            };
            // The sidebar's backing stays full width as the host clips it
            // against the window edge. Only its visible strip is painted.
            let ink_frame = relative_rect(rect);
            if self.ink.frame() != ink_frame {
                self.ink.setFrame(ink_frame);
            }
            let contents = frame
                .ink
                .contents()
                .map(|surface| -> &AnyObject { surface });
            // SAFETY: CALayer retains the IOSurface and composites its GPU
            // contents directly. The renderer does not reuse it while in use.
            unsafe { self.ink_layer.setContents(contents) };
            for (index, &(rect, role)) in frame.decorations.iter().enumerate() {
                if self
                    .decorations
                    .get(index)
                    .is_none_or(|material| material.role != role)
                {
                    let Some(material) = Material::new(role, mtm) else {
                        break;
                    };
                    self.content.addSubview_positioned_relativeTo(
                        material.effect.view(),
                        NSWindowOrderingMode::Below,
                        Some(&self.ink),
                    );
                    if index == self.decorations.len() {
                        self.decorations.push(material);
                    } else {
                        self.decorations[index].effect.view().removeFromSuperview();
                        self.decorations[index] = material;
                    }
                }
                let material = &mut self.decorations[index];
                material.place(relative_rect(rect), zoom);
                if material.effect.view().isHidden() {
                    material.effect.view().setHidden(false);
                }
            }
            for material in self.decorations.iter().skip(frame.decorations.len()) {
                let view = material.effect.view();
                if !view.isHidden() {
                    view.setHidden(true);
                }
            }
            if self.root.isHidden() {
                self.root.setHidden(false);
            }
        }
    }

    fn renderer_id() -> Id {
        Id::unique("heion_appkit_glass_overlays")
    }

    /// The modal layer that last drew itself as native glass.
    fn native_modal_id() -> Id {
        Id::unique("heion_appkit_glass_native_modal")
    }

    pub(super) fn enabled(ctx: &egui::Context) -> bool {
        ctx.data(|data| {
            data.get_temp::<Arc<Mutex<Renderer>>>(renderer_id())
                .is_some()
        })
    }

    pub(super) struct Capture {
        renderer: Arc<Mutex<Renderer>>,
        start: egui::layers::ShapeIdx,
        /// Under the ink: the frost of a surface that floats over the page.
        wash: egui::layers::ShapeIdx,
    }

    impl Capture {
        pub(super) fn begin(ui: &Ui) -> Option<Self> {
            if !ui.is_visible() || ui.is_sizing_pass() {
                return None;
            }
            // Native glass sits above everything egui paints, a dialog
            // included. Under an open dialog a surface is drawn flat, so the
            // dialog covers it the way it covers the rest of the page.
            //
            // A dialog that is native glass itself, the command bar, is the
            // exception: it is presented above the surfaces beneath it, so
            // they keep their glass. Drawn flat, the sidebar was a faint tint
            // with the page sharp through it whenever the address was edited.
            let ctx = ui.ctx();
            let layer = ui.layer_id();
            let modal = ctx.memory(egui::Memory::top_modal_layer);
            let native_modal = ctx.data(|data| data.get_temp::<egui::LayerId>(native_modal_id()));
            let under_modal = modal.is_some_and(|modal| {
                // egui keeps the stacking within an order private, so
                // anything at the dialog's order but not the dialog
                // counts as beneath it.
                modal != layer && layer.order <= modal.order && native_modal != Some(modal)
            });
            if under_modal {
                return None;
            }
            let renderer = ctx.data(|data| data.get_temp::<Arc<Mutex<Renderer>>>(renderer_id()))?;
            if modal == Some(layer) {
                // Read on the next frame, as the modal layer itself is.
                ctx.data_mut(|data| data.insert_temp(native_modal_id(), layer));
            }
            Some(Self {
                renderer,
                start: ui.painter().add(Shape::Noop),
                wash: ui.painter().add(Shape::Noop),
            })
        }

        pub(super) fn finish(self, painter: &egui::Painter, rect: Rect, role: Role, opacity: f32) {
            let ctx = painter.ctx();
            let screen = ctx.content_rect();
            let surface_width = rect.width();
            let clip = match role {
                Role::Field
                | Role::Tab
                | Role::SearchPill
                | Role::DashboardCard
                | Role::DashboardControl
                | Role::DashboardDragPreview => painter.clip_rect(),
                _ => screen,
            };
            let rect = rect.intersect(screen).intersect(clip);
            if !rect.is_positive() || !rect.is_finite() {
                return;
            }
            let renderer = self.renderer.clone();
            let painter = ctx.layer_painter(painter.layer_id()).with_clip_rect(screen);
            if let Some(wash) = role.wash(ctx) {
                painter.set(
                    self.wash,
                    Shape::rect_filled(rect, f32::from(role.radius()), wash),
                );
            }
            // The marker inherits the same layer and placement as the
            // overlay. The normal egui paint order then determines stacking.
            painter.set(
                self.start,
                egui::PaintCallback {
                    rect,
                    callback: Arc::new(CallbackFn::new(move |info, painter| {
                        renderer.lock().unwrap().begin(info, painter.gl());
                    })),
                },
            );
            painter.add(egui::PaintCallback {
                rect,
                callback: Arc::new(CallbackFn::new(move |info, painter| {
                    self.renderer.lock().unwrap().end(
                        info,
                        painter.gl(),
                        role,
                        surface_width,
                        opacity,
                    );
                })),
            });
        }
    }

    struct Frame {
        rect: Rect,
        role: Role,
        surface_width: f32,
        opacity: f32,
        decorations: Vec<(Rect, Role)>,
        ink: Ink,
    }

    impl Frame {
        fn material_rect(&self) -> Rect {
            if self.role == Role::Sidebar {
                self.rect.with_min_x(self.rect.right() - self.surface_width)
            } else {
                self.rect
            }
        }
    }

    #[derive(Default)]
    struct Ink {
        size: [i32; 2],
        buffers: Vec<InkBuffer>,
        current: Option<usize>,
    }

    impl Ink {
        fn contents(&self) -> Option<&Retained<IOSurface>> {
            self.current.map(|index| &self.buffers[index].surface)
        }

        fn copy(
            &mut self,
            gl: &glow::Context,
            source: glow::Framebuffer,
            origin: [i32; 2],
            size: [i32; 2],
            full_width: i32,
        ) -> Option<bool> {
            let [width, height] = size;
            let buffer_size = [full_width, height];
            if self.size != buffer_size {
                self.destroy(gl);
                self.size = buffer_size;
            }
            let index = self.buffers.iter().enumerate().position(|(index, buffer)| {
                Some(index) != self.current && !buffer.surface.isInUse()
            });
            let index = match index {
                Some(index) => index,
                None if self.buffers.len() < 3 => {
                    self.buffers.push(InkBuffer::new(gl, buffer_size)?);
                    self.buffers.len() - 1
                },
                // Keep the last complete image if WindowServer is still
                // using the other two buffers. The next frame can retry.
                None => return Some(false),
            };
            let [x, y] = origin;
            let left = full_width - width;
            // SAFETY: both FBOs are complete and belong to the current GL
            // context. The destination is sized to the source rectangle.
            unsafe {
                gl.disable(glow::SCISSOR_TEST);
                gl.bind_framebuffer(glow::READ_FRAMEBUFFER, Some(source));
                gl.bind_framebuffer(
                    glow::DRAW_FRAMEBUFFER,
                    Some(self.buffers[index].framebuffer),
                );
                // Core Animation reads IOSurface rows from the top down.
                gl.blit_framebuffer(
                    x,
                    y,
                    x + width,
                    y + height,
                    left,
                    height,
                    full_width,
                    0,
                    glow::COLOR_BUFFER_BIT,
                    glow::NEAREST,
                );
            }
            self.current = Some(index);
            Some(true)
        }

        fn destroy(&mut self, gl: &glow::Context) {
            self.current = None;
            for buffer in self.buffers.drain(..) {
                // SAFETY: these names belong to the current context. A
                // published IOSurface remains retained by its CALayer.
                unsafe {
                    gl.delete_framebuffer(buffer.framebuffer);
                    gl.delete_texture(buffer.texture);
                }
            }
        }
    }

    struct InkBuffer {
        surface: Retained<IOSurface>,
        framebuffer: glow::Framebuffer,
        texture: glow::Texture,
    }

    impl InkBuffer {
        fn new(gl: &glow::Context, [width, height]: [i32; 2]) -> Option<Self> {
            let pixel_format = u32::from_be_bytes(*b"BGRA");
            let width_value = NSNumber::new_i32(width);
            let height_value = NSNumber::new_i32(height);
            let bytes_per_element = NSNumber::new_i32(4);
            let format = NSNumber::new_u32(pixel_format);
            // SAFETY: Apple's immutable keys describe a single-plane BGRA surface.
            let properties = unsafe {
                NSDictionary::<_, AnyObject>::from_slices(
                    &[
                        IOSurfacePropertyKeyWidth,
                        IOSurfacePropertyKeyHeight,
                        IOSurfacePropertyKeyBytesPerElement,
                        IOSurfacePropertyKeyPixelFormat,
                    ],
                    &[&width_value, &height_value, &bytes_per_element, &format],
                )
            };
            let surface = IOSurface::initWithProperties(IOSurface::alloc(), &properties)?;
            // SAFETY: the main thread has a current CGL context. IOSurface is
            // toll-free bridged to IOSurfaceRef and retained with the texture.
            unsafe {
                let context = cgl::CGLGetCurrentContext();
                if context.is_null() {
                    return None;
                }
                let framebuffer = gl.create_framebuffer().ok()?;
                let Ok(texture) = gl.create_texture() else {
                    gl.delete_framebuffer(framebuffer);
                    return None;
                };
                let previous_texture = gl.get_parameter_texture(glow::TEXTURE_BINDING_RECTANGLE);
                gl.bind_texture(glow::TEXTURE_RECTANGLE, Some(texture));
                let result = cgl::CGLTexImageIOSurface2D(
                    context,
                    glow::TEXTURE_RECTANGLE,
                    glow::RGBA,
                    width,
                    height,
                    glow::BGRA,
                    glow::UNSIGNED_INT_8_8_8_8_REV,
                    Retained::as_ptr(&surface) as cgl::IOSurfaceRef,
                    0,
                );
                gl.bind_texture(glow::TEXTURE_RECTANGLE, previous_texture);
                let previous_draw = gl.get_parameter_framebuffer(glow::DRAW_FRAMEBUFFER_BINDING);
                gl.bind_framebuffer(glow::DRAW_FRAMEBUFFER, Some(framebuffer));
                gl.framebuffer_texture_2d(
                    glow::DRAW_FRAMEBUFFER,
                    glow::COLOR_ATTACHMENT0,
                    glow::TEXTURE_RECTANGLE,
                    Some(texture),
                    0,
                );
                let complete = gl.check_framebuffer_status(glow::DRAW_FRAMEBUFFER)
                    == glow::FRAMEBUFFER_COMPLETE;
                gl.bind_framebuffer(glow::DRAW_FRAMEBUFFER, previous_draw);
                if result != cgl::kCGLNoError || !complete {
                    gl.delete_framebuffer(framebuffer);
                    gl.delete_texture(texture);
                    return None;
                }
                Some(Self {
                    surface,
                    framebuffer,
                    texture,
                })
            }
        }
    }

    #[cfg(test)]
    #[test]
    fn sidebar_keeps_its_material_width_during_reveal() {
        let mut frame = Frame {
            rect: Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(12.0, 800.0)),
            role: Role::Sidebar,
            surface_width: 248.0,
            opacity: 1.0,
            decorations: Vec::new(),
            ink: Ink::default(),
        };
        assert_eq!(frame.material_rect().left(), -236.0);
        assert_eq!(frame.material_rect().right(), 12.0);
        frame.rect = frame.rect.with_max_x(248.0);
        assert_eq!(frame.material_rect(), frame.rect);
    }

    #[derive(Default)]
    struct Renderer {
        target: Option<crate::compositor::ColorTarget>,
        size: [u32; 2],
        previous: Option<(Option<glow::Framebuffer>, Option<glow::Framebuffer>)>,
        nested: usize,
        decorations: Vec<(Rect, Role)>,
        frames: Vec<Frame>,
        active: usize,
        failed_size: Option<[u32; 2]>,
        repaint: bool,
    }

    impl Renderer {
        fn prepare(&mut self, gl: &glow::Context, size: [u32; 2]) -> bool {
            if size.contains(&0) {
                return false;
            }
            if self.size == size && self.target.is_some() {
                return true;
            }
            self.destroy(gl);
            let Some(target) = crate::compositor::ColorTarget::new(gl, size) else {
                return false;
            };
            self.target = Some(target);
            self.size = size;
            true
        }

        fn begin(&mut self, info: PaintCallbackInfo, gl: &glow::Context) {
            if self.previous.is_some() {
                // A material inside a captured overlay shares its foreground
                // buffer. Its AppKit background is placed beneath that ink.
                self.nested += 1;
                return;
            }
            let size = info.screen_size_px;
            if self.failed_size == Some(size) {
                return;
            }
            if !self.prepare(gl, size) {
                self.failed_size = Some(size);
                self.repaint = true;
                return;
            }
            self.failed_size = None;
            let Some(target) = &self.target else {
                return;
            };
            // SAFETY: this is the current context's complete framebuffer.
            // egui re-establishes its scissor, viewport and blend state after the callback.
            unsafe {
                self.previous = Some((
                    gl.get_parameter_framebuffer(glow::DRAW_FRAMEBUFFER_BINDING),
                    gl.get_parameter_framebuffer(glow::READ_FRAMEBUFFER_BINDING),
                ));
                gl.bind_framebuffer(glow::FRAMEBUFFER, Some(target.framebuffer));
                let viewport = info.viewport_in_pixels();
                gl.enable(glow::SCISSOR_TEST);
                gl.scissor(
                    viewport.left_px,
                    viewport.from_bottom_px,
                    viewport.width_px,
                    viewport.height_px,
                );
                gl.clear_color(0.0, 0.0, 0.0, 0.0);
                gl.clear(glow::COLOR_BUFFER_BIT);
            }
        }

        fn end(
            &mut self,
            info: PaintCallbackInfo,
            gl: &glow::Context,
            role: Role,
            surface_width: f32,
            opacity: f32,
        ) {
            if self.nested > 0 {
                self.nested -= 1;
                self.decorations.push((info.viewport, role));
                return;
            }
            let Some((draw, read)) = self.previous.take() else {
                return;
            };
            let viewport = info.viewport_in_pixels();
            let size = [viewport.width_px, viewport.height_px];
            let full_width = if role == Role::Sidebar {
                ((surface_width * info.pixels_per_point).round() as i32).max(size[0])
            } else {
                size[0]
            };
            let frame = if self.active == self.frames.len() {
                self.frames.push(Frame {
                    rect: Rect::NOTHING,
                    role,
                    surface_width,
                    opacity,
                    decorations: Vec::new(),
                    ink: Ink::default(),
                });
                self.frames.last_mut().unwrap()
            } else {
                &mut self.frames[self.active]
            };
            let copied = self.target.as_ref().and_then(|target| {
                if size.iter().any(|&dimension| dimension <= 0) {
                    return Some(false);
                }
                frame.ink.copy(
                    gl,
                    target.framebuffer,
                    [viewport.left_px, viewport.from_bottom_px],
                    size,
                    full_width,
                )
            });
            // SAFETY: restore the window's framebuffer bindings before
            // egui resumes painting.
            unsafe {
                gl.bind_framebuffer(glow::DRAW_FRAMEBUFFER, draw);
                gl.bind_framebuffer(glow::READ_FRAMEBUFFER, read);
            }
            let Some(copied) = copied else {
                self.failed_size = Some(self.size);
                self.repaint = true;
                self.decorations.clear();
                return;
            };
            if size.iter().any(|&dimension| dimension <= 0) {
                self.decorations.clear();
                return;
            }
            self.repaint |= !copied;
            self.decorations.retain_mut(|(rect, _)| {
                *rect = rect.intersect(info.viewport);
                rect.is_positive()
            });
            std::mem::swap(&mut frame.decorations, &mut self.decorations);
            self.decorations.clear();
            let scale = info.pixels_per_point;
            frame.rect = Rect::from_min_size(
                egui::pos2(
                    viewport.left_px as f32 / scale,
                    viewport.top_px as f32 / scale,
                ),
                egui::vec2(size[0] as f32 / scale, size[1] as f32 / scale),
            );
            frame.role = role;
            frame.surface_width = surface_width;
            frame.opacity = opacity;
            self.active += 1;
        }

        fn destroy(&mut self, gl: &glow::Context) {
            for frame in &mut self.frames {
                frame.ink.destroy(gl);
            }
            if let Some(target) = self.target.take() {
                target.destroy(gl);
            }
        }
    }
}
