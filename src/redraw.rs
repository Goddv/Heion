//! Composing and presenting a frame, the theme crossfade, favicons, and the window's own look.

use super::*;

/// Resolve the UI and egui's built-in widgets from the same speed. Changing
/// the system preference must leave the saved speed intact.
pub(super) fn effective_appearance(
    mut appearance: theme::Appearance,
    reduce_motion: bool,
) -> theme::Appearance {
    if reduce_motion {
        appearance.motion = 0.0;
    }
    appearance
}

/// The gap between the panes of Split View, in points.
const SPLIT_GAP: f32 = 8.0;

/// Split View, as laid out for one frame.
struct Split {
    /// The tab in the pane beside the active one, and its page.
    other: crate::state::TabId,
    webview: WebView,
    /// The whole page area, then the active page's pane and the other's.
    full: egui::Rect,
    mine: egui::Rect,
    theirs: egui::Rect,
}

/// The two panes of Split View in `full`, first then second, `gap` apart:
/// side by side, or one above the other, the first taking `ratio` of the
/// room. Whole points, so neither pane's edge falls between pixels.
fn split_panes(
    full: egui::Rect,
    layout: crate::state::SplitLayout,
    gap: f32,
) -> (egui::Rect, egui::Rect) {
    let layout = layout.with_ratio(layout.ratio);
    if layout.stacked {
        let room = (full.height() - gap).max(2.0);
        let first = (room * layout.ratio).round().clamp(1.0, room - 1.0);
        (
            egui::Rect::from_min_max(full.min, egui::pos2(full.max.x, full.min.y + first)),
            egui::Rect::from_min_max(egui::pos2(full.min.x, full.min.y + first + gap), full.max),
        )
    } else {
        let room = (full.width() - gap).max(2.0);
        let first = (room * layout.ratio).round().clamp(1.0, room - 1.0);
        (
            egui::Rect::from_min_max(full.min, egui::pos2(full.min.x + first, full.max.y)),
            egui::Rect::from_min_max(egui::pos2(full.min.x + first + gap, full.min.y), full.max),
        )
    }
}

/// The handle between the panes: drag to share the room differently,
/// double-click to halve it, and a menu for the rest.
fn split_divider(
    root: &mut egui::Ui,
    palette: &theme::Palette,
    full: egui::Rect,
    (first, second): (egui::Rect, egui::Rect),
    layout: &mut crate::state::SplitLayout,
    actions: &mut Vec<UiAction>,
) {
    let stacked = layout.stacked;
    let gap = if stacked {
        egui::Rect::from_min_max(
            egui::pos2(full.min.x, first.max.y),
            egui::pos2(full.max.x, second.min.y),
        )
    } else {
        egui::Rect::from_min_max(
            egui::pos2(first.max.x, full.min.y),
            egui::pos2(second.min.x, full.max.y),
        )
    };
    let id = egui::Id::unique("heion_split_divider");
    let response = root
        .interact(gap, id, egui::Sense::click_and_drag())
        .on_hover_cursor(if stacked {
            egui::CursorIcon::ResizeRow
        } else {
            egui::CursorIcon::ResizeColumn
        });
    if response.dragged()
        && let Some(pointer) = response.interact_pointer_pos()
    {
        let ratio = if stacked {
            (pointer.y - full.min.y - gap.height() / 2.0) / (full.height() - gap.height())
        } else {
            (pointer.x - full.min.x - gap.width() / 2.0) / (full.width() - gap.width())
        };
        *layout = layout.with_ratio(ratio);
    }
    if response.double_clicked() {
        *layout = layout.with_ratio(0.5);
    }
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::Role::Slider, true, crate::l10n::text("split-divider"))
    });
    let active = response.hovered() || response.dragged();
    let grow = root
        .ctx()
        .animate_bool_with_time(id.with("grow"), active, 0.12);
    let length = 28.0 + 16.0 * grow;
    let handle = if stacked {
        egui::Rect::from_center_size(gap.center(), egui::vec2(length, 4.0))
    } else {
        egui::Rect::from_center_size(gap.center(), egui::vec2(4.0, length))
    };
    let colour = if response.dragged() {
        palette.accent
    } else {
        palette.text_muted.gamma_multiply(0.45 + 0.4 * grow)
    };
    root.painter()
        .rect_filled(handle, egui::CornerRadius::same(2), colour);
    crate::overlay_glass::context_menu(&response, |ui| {
        if ui
            .radio(!stacked, crate::l10n::text("split-side-by-side"))
            .clicked()
        {
            actions.push(UiAction::StackSplit(false));
            ui.close();
        }
        if ui
            .radio(stacked, crate::l10n::text("split-stacked"))
            .clicked()
        {
            actions.push(UiAction::StackSplit(true));
            ui.close();
        }
        ui.separator();
        if ui.button(crate::l10n::text("split-swap")).clicked() {
            actions.push(UiAction::SwapSplit);
            ui.close();
        }
        if ui.button(crate::l10n::text("split-even")).clicked() {
            *layout = layout.with_ratio(0.5);
            ui.close();
        }
        if ui
            .button(crate::l10n::text("sidebar-close-split-view"))
            .clicked()
        {
            actions.push(UiAction::EndSplit);
            ui.close();
        }
    });
}

impl RunningApp {
    /// A focused field was noted: ask the engine which document holds it,
    /// then that document whether it is a sign-in field, before offering
    /// anything under it. Run after each engine turn and each frame, so it
    /// does not wait on a redraw.
    pub(super) fn check_login_field(&self) {
        let state = self.state.clone();
        let webview_of = |id: servo::WebViewId| {
            state
                .browser
                .borrow()
                .workspaces
                .iter()
                .flat_map(|space| &space.tabs)
                .find_map(|tab| tab.webview.clone().filter(|webview| webview.id() == id))
        };
        let login_field = state.controls.borrow_mut().take_login_field_check();
        if let Some((id, control)) = login_field {
            match webview_of(id) {
                // First which document holds the field, the page's or a
                // frame's: the logins on offer are those saved for that
                // document's own host.
                Some(webview) => {
                    let proxy = self.animation_waker.0.clone();
                    let state = std::rc::Rc::downgrade(&state);
                    let page = webview.clone();
                    webview.frames(move |frames| {
                        let Some(state) = state.upgrade() else {
                            return;
                        };
                        let document = control.document();
                        let located = frames
                            .iter()
                            .find(|frame| frame.id == document)
                            .and_then(|frame| crate::app::fill_host(&frame.url))
                            .is_some_and(|host| {
                                let logins = state.vault.borrow().all_for_fill(&host);
                                state
                                    .controls
                                    .borrow_mut()
                                    .locate_login_field(control, document, host, logins)
                            });
                        if !located {
                            state
                                .controls
                                .borrow_mut()
                                .login_field_checked(control, None);
                            return;
                        }
                        page.evaluate_javascript_in_frame(
                            document,
                            crate::passwords::focused_sign_in_field_script(),
                            move |result| {
                                let _ = proxy.send_event(crate::WakerEvent::LoginFieldChecked {
                                    control,
                                    field: crate::passwords::sign_in_field(&result),
                                });
                            },
                        );
                    });
                },
                None => state
                    .controls
                    .borrow_mut()
                    .login_field_checked(control, None),
            }
        }
    }

    pub(super) fn redraw(&mut self) {
        let state = self.state.clone();
        let window_size = state.window.inner_size();
        if window_size.width == 0
            || window_size.height == 0
            || state.rendering_context.make_current().is_err()
        {
            return;
        }
        let gl = state.window_rendering_context.glow_gl_api();
        // Whether the window's corners are rounded this frame, decided before
        // anything is laid out against them.
        #[cfg(all(unix, not(target_os = "macos")))]
        let window_rounded = self.window_shadow.is_some()
            && !state.window.is_maximized()
            && state.window.fullscreen().is_none();
        #[cfg(all(unix, not(target_os = "macos")))]
        theme::set_linux_window_rounded(window_rounded);

        // One reading of the clock for the whole frame. What gets drawn and
        // what gets scheduled have to agree about what time it is, or a toast
        // that falls due between the two is painted and then never woken for.
        let frame_now = std::time::Instant::now();

        // Adopt popups, drop script-closed tabs, refresh tab titles/urls.
        state.sync();
        self.sleep_idle_tabs(frame_now);

        let changed_icons = state.favicons_dirty.take();
        if !changed_icons.is_empty() {
            self.refresh_favicons(changed_icons);
        }

        // Read once, before anything borrows the browser: the accent follows
        // the space when the reader has asked it to.
        {
            let browser = self.state.browser.borrow();
            self.space_colour =
                browser.space_colour(browser.active_workspace, self.settings.space_colour);
        }
        // A Space's colour can move the accent without any setting changing —
        // switching Spaces, or the first Space's colour picked at setup — and
        // egui's own widgets, the combo boxes and text fields, are styled from
        // it too, so they have to be restyled when it does.
        let accent = self.accent();
        if accent != self.applied_theme.1 {
            self.applied_theme.1 = accent;
            self.start_theme_fade();
        }

        let showing = state
            .browser
            .borrow()
            .active_tab()
            .map(|tab| (tab.id, tab.kind));
        // First run stands in front of the start page's backdrop, whatever tab
        // is waiting behind it, so the window has that backdrop's glass.
        let new_tab = !self.settings.seen_setup || matches!(showing, Some((_, TabKind::NewTab)));
        let start_page = self.settings.new_tab_background;
        let photo_tab = showing
            .filter(|(_, kind)| *kind == TabKind::NewTab && self.settings.new_tab_show_widgets)
            .map(|(id, _)| id);
        self.photo_refresh.show(photo_tab);
        if photo_tab.is_some() {
            self.photo_refresh.start(
                &self.settings.new_tab_custom_widgets,
                self.animation_waker.0.clone(),
            );
        }

        #[cfg(target_os = "macos")]
        let (reduce_transparency, reduce_motion) = vibrancy::accessibility_preferences();
        #[cfg(target_os = "macos")]
        self.update_reduced_motion(reduce_motion);
        let palette = self.palette();
        #[cfg(target_os = "macos")]
        macos_appearance::sync_dock_icon(palette.dark);
        #[cfg(target_os = "macos")]
        let (palette, native_available, window_glass) = {
            let palette = if reduce_transparency {
                palette.with_translucency(theme::Translucency::Solid)
            } else {
                palette
            };
            let native_available = self._vibrancy.is_some() && !reduce_transparency;
            let window_glass = native_available
                && palette.translucency == theme::Translucency::LiquidGlass
                && self
                    ._vibrancy
                    .as_ref()
                    .is_some_and(vibrancy::Vibrancy::has_window_glass);
            (palette, native_available, window_glass)
        };
        // A window with a system backdrop takes the Mac's paths in Windows'
        // materials: Mica where the Mac is frosted, and under Liquid Glass
        // the chrome paints only a trace of its colour over Mica or Acrylic,
        // as the sidebar switch says. The window has one backdrop, so the New
        // Tab background does not choose it: a frosted New Tab shows the
        // window's material through it, and the sidebar keeps the one picked
        // in Settings on every page.
        #[cfg(target_os = "windows")]
        let (native_available, reduce_transparency, window_glass) = {
            if self.translucent_window {
                windows_backdrop::apply(
                    &state.window,
                    palette.translucency,
                    self.settings.sidebar_material,
                );
            }
            let window_glass =
                self.translucent_window && palette.translucency == theme::Translucency::LiquidGlass;
            (self.translucent_window, false, window_glass)
        };
        #[cfg(not(any(target_os = "macos", target_os = "windows")))]
        let (native_available, reduce_transparency, window_glass) = (false, false, false);
        let window_material = self
            .settings
            .sidebar_material
            .material(native_available, window_glass);
        let page_material = start_page.material(window_material, reduce_transparency);
        let new_tab_native_backdrop =
            new_tab && start_page.uses_window_backdrop() && page_material.is_translucent();
        #[cfg(target_os = "macos")]
        let (window_controls, fullscreen) =
            self._vibrancy.as_ref().map_or((None, false), |backdrop| {
                backdrop.window_controls(self.egui_glow.egui_ctx.zoom_factor())
            });
        // The desktop's start-side buttons take the chrome's window-control
        // space at the top left; its end-side ones sit at the top right.
        #[cfg(not(target_os = "macos"))]
        let (start_buttons, end_buttons) = window_buttons::buttons();
        #[cfg(not(target_os = "macos"))]
        let window_width_points = state.window.inner_size().width as f32
            / (state.window.scale_factor() as f32 * self.egui_glow.egui_ctx.zoom_factor());
        #[cfg(not(target_os = "macos"))]
        let window_controls = window_buttons::rect(
            &state.window,
            start_buttons.len(),
            false,
            window_width_points,
        );
        #[cfg(not(target_os = "macos"))]
        let end_controls =
            window_buttons::rect(&state.window, end_buttons.len(), true, window_width_points);
        #[cfg(not(target_os = "macos"))]
        let palette = palette.below_row(
            matches!(showing, Some((_, TabKind::Web)))
                && ui::window_row(
                    window_controls.is_some(),
                    end_controls.is_some(),
                    f32::from(self.settings.layout.is_sidebar()),
                ) > 0.0,
        );
        if self.theme_fade.is_some() {
            // egui's own style has to follow the crossfade frame by frame:
            // stock widgets take their colors from there rather than from the
            // palette we hand to `draw`.
            theme::apply(&self.egui_glow.egui_ctx, &palette);
            let done = self
                .theme_fade
                .as_ref()
                .is_some_and(|(_, started)| started.elapsed() >= THEME_FADE);
            if done {
                self.theme_fade = None;
            } else {
                self.request_animation_frame();
            }
        }
        let active_webview = state.active_webview();
        let page_fullscreen = state.page_is_fullscreen();
        let device_pixels_per_css_pixel = active_webview.as_ref().map_or(1.0, |view| {
            view.page_zoom() * view.hidpi_scale_factor().get() * view.pinch_zoom()
        });
        let offscreen = state.rendering_context.clone();
        self.sync_find();
        let find_page = self.state.active_webview().map(|webview| webview.id());
        let find_open = self.find_showing(find_page);
        let mut find_command = None;
        let mut ui_output = None;

        #[cfg(target_os = "macos")]
        let native_overlays = self.glass_overlays.as_ref().is_some_and(|overlays| {
            let size = state.window.inner_size();
            // Over a start page made of glass everything is: what egui paints
            // is under the system's glass, so a menu of another material
            // would come out beneath the page's own cards.
            let enabled = palette.translucency == theme::Translucency::LiquidGlass
                || (new_tab
                    && native_available
                    && page_material == theme::Translucency::LiquidGlass);
            let enabled = enabled && !shot::draws_glass();
            overlays.prepare(&self.egui_glow.egui_ctx, [size.width, size.height], enabled)
        });
        #[cfg(not(target_os = "macos"))]
        let native_overlays = false;
        // Floating surfaces show the window's Mica or Acrylic through them,
        // as the Mac's show Liquid Glass.
        #[cfg(target_os = "windows")]
        overlay_glass::prepare_windows(
            &self.egui_glow.egui_ctx,
            self.translucent_window.then(|| self.corner_eraser.clone()),
        );

        // Native overlays sample the live webpage directly. The software
        // copy still supplies portable overlays and the new-tab materials.
        let frosting = !native_overlays
            && !new_tab_native_backdrop
            && (palette.translucency.is_translucent()
                || (new_tab && page_material.is_translucent()))
            && matches!(showing, Some((_, TabKind::NewTab | TabKind::Web)));
        let page_changed = self.frosted_for != showing;
        self.frosted_for = showing;
        if (page_changed || !frosting)
            && let Ok(mut backdrop) = self.page_backdrop.lock()
        {
            self.page_backdrop_texture = None;
            backdrop.forget(self.egui_glow.painter.gl());
        }
        // Consume the last frame's copy. On the GPU it is a texture that is
        // redrawn in place, so this hands back the same one each time, with
        // the newest lightness map.
        if frosting && let Ok(mut backdrop) = self.page_backdrop.lock() {
            backdrop.set_ground(palette.bg);
            if let Some(copy) = backdrop.take(&mut self.egui_glow.painter, palette.bg) {
                self.page_backdrop_texture = Some(match copy {
                    backdrop::Copy::Texture { id, luma } => theme::Frost::native(
                        id,
                        luma.unwrap_or([0; theme::LUMA_CELLS * theme::LUMA_CELLS]),
                    ),
                    backdrop::Copy::Image(image) => theme::Frost::upload(
                        &self.egui_glow.egui_ctx,
                        "heion-page-backdrop",
                        image,
                        egui::TextureOptions::LINEAR,
                    ),
                });
            }
            // The copy is made, and only its lightness map is still on its
            // way back from the GPU. Nothing else may ask for a frame, so ask.
            if backdrop.waiting() {
                state.window.request_redraw();
            }
        }
        let eraser = self.corner_eraser.clone();
        let translucent_window = self.translucent_window;
        // Defer the copy until the paint callback has the page's pixels.
        let capture = (frosting
            && self
                .page_backdrop
                .lock()
                .is_ok_and(|backdrop| backdrop.due()))
        .then(|| self.page_backdrop.clone());
        let palette = match &self.page_backdrop_texture {
            Some(frost) => palette.with_backdrop(Some(theme::Backdrop {
                texture: frost.id(),
                luma: frost.luma(),
                rect: self.page_rect_points,
                reach: 0.0,
                uv: egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                alpha: 1.0,
            })),
            _ => palette,
        };

        // Keep standard controls and their popups on the same appearance as
        // Heion's custom-painted chrome, even when the user overrides the OS.
        let widget_theme = if palette.dark {
            egui::Theme::Dark
        } else {
            egui::Theme::Light
        };
        if self.egui_glow.egui_ctx.theme() != widget_theme {
            self.egui_glow.egui_ctx.set_theme(widget_theme);
        }
        #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
        if let Some(tab) = self.widget_composer.tab
            && !state
                .browser
                .borrow()
                .active_tab()
                .is_some_and(|active| active.id == tab && active.kind == TabKind::NewTab)
        {
            self.close_widget_composer();
        }
        let pull_progress = self.visible_pull_progress(frame_now);
        #[cfg(servo_tooltip)]
        let page_cursor = self.cursor;
        state.sync_accessibility();
        let mut grafted = None;
        if let Some(shot) = &self.shot {
            let input = self.egui_glow.egui_winit.egui_input_mut();
            input.events.extend(shot.hand());
        }
        self.egui_glow.run(&state.window, |root| {
            #[cfg(servo_tooltip)]
            let page_pointer = page_cursor
                .map(|point| egui::pos2(point.x as f32, point.y as f32) / root.pixels_per_point());
            let settings = &mut self.settings;
            let page_zoom = state
                .active_webview()
                .map_or(1.0, |view| view.page_zoom() * view.pinch_zoom());
            let mut browser = state.browser.borrow_mut();
            let mut controls = state.controls.borrow_mut();
            controls.set_active(active_webview.as_ref().map(WebView::id));
            let mut library = state.library.borrow_mut();
            let mut vault = state.vault.borrow_mut();
            let site_permissions = state.site_permissions.borrow();
            let protocol_handlers = state.protocol_handlers.borrow();
            let site_compat = state.site_compat.borrow();
            // Cloned rather than borrowed across the pass: `ui.rs` holds four
            // `RefMut`s already, and a fifth live borrow is one more way to
            // meet the panic in `AppState::sync`.
            let status = state.status_text.borrow().clone();
            // The lock's panel reads this rather than asking the site itself:
            // the chrome starts no handshake and holds no lock on the cache.
            // Only for the Tabs page, which shows it, and at most once a
            // second: the figure is a system call.
            let memory_footprint = if browser
                .active_tab()
                .is_some_and(|tab| tab.kind == TabKind::Tabs)
            {
                let mut fresh = self.memory_footprint.filter(|(read, _)| {
                    frame_now.duration_since(*read) < std::time::Duration::from_secs(1)
                });
                let (_, bytes) =
                    *fresh.get_or_insert_with(|| (frame_now, crate::process_memory::footprint()));
                self.memory_footprint = fresh;
                bytes
            } else {
                None
            };
            let certificate = browser
                .active_tab()
                .and_then(|tab| crate::site_security::site(&tab.url))
                .and_then(|(host, port)| crate::site_security::known(&host, port));
            // Same reason: a snapshot rather than a `Ref` held across the pass.
            // Time is read here, once, rather than by the chrome — `ui.rs`
            // reads no clock, and the wake that brings us here was scheduled
            // off `next_deadline` below.
            let (toasts, toast_count, toasts_open) = {
                let held = state.toasts.borrow();
                // `frame_now` rather than a fresh reading: the wake scheduled
                // further down must agree with what was drawn here. Two
                // readings straddle the whole draw pass and the engine's paint,
                // so a toast that expires in between is painted and then never
                // woken for — and sits over the page until unrelated input.
                (held.view(frame_now), held.count(), held.is_open())
            };
            state.profiles.borrow_mut().refresh();
            let profiles = state.profiles.borrow();
            let quiet = browser
                .active_tab()
                .and_then(|tab| tab.webview.as_ref())
                .and_then(|webview| {
                    let web = webview
                        .url()
                        .is_some_and(|url| matches!(url.scheme(), "http" | "https"));
                    web.then(|| state.quiet.borrow().contains(&webview.id()))
                });
            let downloads = self
                .downloads
                .list(browser.workspaces[browser.active_workspace].private);
            let mut chrome = ui::ChromeContext {
                devtools: ui::DevtoolsView {
                    launched: state.developer_tools,
                    port: state.devtools.port.get(),
                    failed: state.devtools.failed.get(),
                    asking: state.devtools.request.borrow().is_some(),
                },
                quiet,
                profiles: &profiles,
                page_fullscreen,
                browser: &mut browser,
                controls: &mut controls,
                library: &mut library,
                vault: &mut vault,
                site_permissions: &site_permissions,
                protocol_handlers: &protocol_handlers,
                site_compat: &site_compat,
                tab_previews: self.tab_previews.ids(),
                settings,
                palette,
                window_controls,
                #[cfg(not(target_os = "macos"))]
                end_window_controls: end_controls,
                #[cfg(target_os = "macos")]
                end_window_controls: None,
                sidebar_presence: 0.0,
                device_pixels_per_css_pixel,
                #[cfg(servo_tooltip)]
                page_pointer,
                native_glass: ui::NativeGlass {
                    vibrancy_available: native_available,
                    reduce_transparency,
                    window_backdrop: window_glass,
                    new_tab_backdrop: new_tab_native_backdrop,
                    ..Default::default()
                },
                favicons: &self.favicons,
                saved_favicons: &self.saved_favicons,
                wallpaper: &self.wallpaper,
                #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
                widget_composer: &mut self.widget_composer,
                downloads,
                updates: &self.update_snapshot,
                capture: capture.clone(),
                crossing: self.crossing.as_ref(),
                status: status.as_deref(),
                notifications: crate::notifications::View {
                    visible: &toasts,
                    count: toast_count,
                    open: toasts_open,
                },
                certificate,
                memory_footprint,
                page_zoom,
            };
            let mut output = ui::draw(root, &mut chrome);
            let sidebar_presence = chrome.sidebar_presence;
            // UI knows the actual titlebar height after deciding whether
            // navigation fits. Carry that decision into the webview masks.
            #[cfg(not(target_os = "macos"))]
            let palette = chrome.palette;
            // Split View: the page area holds two panes side by side. The
            // engine paints both into the one context, each at its own
            // place; the active page takes its pane as the content area, so
            // input, find and every overlay follow it.
            let split = if output.settings_open || page_fullscreen || active_webview.is_none() {
                None
            } else {
                browser.split_beside().and_then(|(other, active_first)| {
                    let webview = browser.tab(other)?.webview.clone()?;
                    let full = output.content_rect;
                    let mut layout = browser.split_layout;
                    let panes = split_panes(full, layout, SPLIT_GAP);
                    split_divider(
                        root,
                        &palette,
                        full,
                        panes,
                        &mut layout,
                        &mut output.actions,
                    );
                    if layout != browser.split_layout {
                        browser.split_layout = layout;
                    }
                    let (first, second) = split_panes(full, layout, SPLIT_GAP);
                    let (mine, theirs) = if active_first {
                        (first, second)
                    } else {
                        (second, first)
                    };
                    output.content_rect = mine;
                    output.webview_size = full.size();
                    Some(Split {
                        other,
                        webview,
                        full,
                        mine,
                        theirs,
                    })
                })
            };
            self.split_other = split.as_ref().map(|split| (split.theirs, split.other));
            #[cfg(not(target_os = "macos"))]
            {
                if let Some(rect) = window_controls {
                    window_buttons::show(
                        root.ctx(),
                        &state.window,
                        &start_buttons,
                        rect,
                        &palette,
                        self.controls_opacity.get(),
                        &state.quit_requested,
                    );
                }
                // Always shown, as GNOME keeps its close button in sight.
                if let Some(rect) = end_controls {
                    window_buttons::show(
                        root.ctx(),
                        &state.window,
                        &end_buttons,
                        rect,
                        &palette,
                        1.0,
                        &state.quit_requested,
                    );
                }
            }
            #[cfg(all(unix, not(target_os = "macos")))]
            if window_rounded {
                window_outline(root.ctx());
            }
            pull_refresh::paint(root, output.content_rect, &palette, pull_progress);
            if find_open && !output.settings_open {
                find_command = find::show(root, output.content_rect, &palette, &mut self.find);
            }
            // Check each pane before queuing a picture or a wake to take it.
            let preview = |tab| tab_previews::allowed(&browser, settings.tab_previews, tab);
            let preview_active = browser.active_tab.filter(|&tab| preview(tab));
            let preview_other = split.as_ref().filter(|pane| preview(pane.other));
            drop(browser);
            drop(controls);
            drop(library);
            drop(vault);

            let content_rect = output.content_rect;
            let scale = root.pixels_per_point();
            // Whether the page arrived as a blit, and so had its corners cut
            // out of the framebuffer. The masks that round them off are drawn
            // at the chrome's own tint now, which is right over the
            // transparency the cut leaves and wrong over anything else — an
            // internal page draws itself with rounded corners already, so
            // masking it would only lay a second tint over its own.
            let mut blitted = false;
            if !output.settings_open
                && let Some(webview) = &active_webview
            {
                let size = PhysicalSize::new(
                    (output.webview_size.x * scale).round().max(1.0) as u32,
                    (output.webview_size.y * scale).round().max(1.0) as u32,
                );
                let current_size = webview.size();
                let resized = size.width != current_size.width as u32
                    || size.height != current_size.height as u32;
                if resized {
                    // Also resizes the offscreen context, which must stay
                    // sized to exactly the content viewport.
                    webview.resize(size);
                }
                // Where each page sits in the shared context, in device
                // pixels: in Split View its pane, otherwise all of it.
                // Unchanged rects cost nothing.
                // A pane's offset into the page area and its size, in
                // device pixels.
                let pane_at = |full: egui::Rect, pane: egui::Rect| {
                    let offset = ((pane.min - full.min) * scale).round();
                    (
                        [offset.x.max(0.0) as i32, offset.y.max(0.0) as i32],
                        PhysicalSize::new(
                            (pane.width() * scale).round().max(1.0) as u32,
                            (pane.height() * scale).round().max(1.0) as u32,
                        ),
                    )
                };
                let place = |webview: &WebView, ([x, y], size): ([i32; 2], PhysicalSize<u32>)| {
                    webview.set_rect(servo::DevicePoint::new(x as f32, y as f32), size);
                };
                let page_at = match &split {
                    Some(split) => {
                        let mine = pane_at(split.full, split.mine);
                        place(webview, mine);
                        place(&split.webview, pane_at(split.full, split.theirs));
                        mine.0
                    },
                    None => {
                        webview.set_rect(servo::DevicePoint::origin(), size);
                        [0, 0]
                    },
                };
                let split_now = split.as_ref().map(|split| split.webview.id());
                let split_changed = self.split_painted != split_now;
                self.split_painted = split_now;
                // Keep the last page texture during chrome-only animation.
                let frame_ready = state.page_frame_ready.replace(false);
                if frame_ready
                    || resized
                    || split_changed
                    || self.painted_webview != Some(webview.id())
                {
                    // One paint draws every page on screen, both panes.
                    webview.paint();
                    self.painted_webview = Some(webview.id());
                }
                for tab in preview_active
                    .into_iter()
                    .chain(preview_other.map(|pane| pane.other))
                {
                    self.tab_previews.observe(tab, frame_ready);
                }

                // Blit the page under all chrome widgets. Only when a live
                // webview exists — otherwise the FBO holds a stale frame.
                offscreen.prepare_for_rendering();
                // SAFETY: Servo has bound the shared offscreen context's page FBO.
                // The page is copied during paint, before applying tab or resize actions.
                let page = unsafe { gl.get_parameter_framebuffer(glow::DRAW_FRAMEBUFFER_BINDING) };
                if let Some(page) = page {
                    // Pictures for the tabs' hover cards, of pages that have
                    // settled since they changed.
                    let height = size.height as i32;
                    let framebuffer_pane = |([x, y], pane): ([i32; 2], PhysicalSize<u32>)| {
                        [
                            x,
                            height - y - pane.height as i32,
                            x + pane.width as i32,
                            height - y,
                        ]
                    };
                    let pictured = preview_active
                        .map(|tab| {
                            let pane = match &split {
                                Some(split) => pane_at(split.full, split.mine),
                                None => ([0, 0], size),
                            };
                            (tab, framebuffer_pane(pane))
                        })
                        .into_iter()
                        .chain(preview_other.map(|split| {
                            (
                                split.other,
                                framebuffer_pane(pane_at(split.full, split.theirs)),
                            )
                        }));
                    for (tab, pane) in pictured {
                        // SAFETY: Servo has just painted this framebuffer,
                        // and its context is current.
                        unsafe { self.tab_previews.capture(&gl, tab, page, pane) };
                        if let Some(wait) = self.tab_previews.due_in(tab) {
                            root.ctx()
                                .request_repaint_after(wait + std::time::Duration::from_millis(16));
                        }
                    }
                    let panes = std::iter::once((content_rect, page_at)).chain(
                        split
                            .as_ref()
                            .map(|split| (split.theirs, pane_at(split.full, split.theirs).0)),
                    );
                    for (pane, [from_x, from_y]) in panes {
                        root.layer_painter(LayerId::background())
                            .add(egui::PaintCallback {
                                rect: pane,
                                callback: Arc::new(CallbackFn::new(move |info, painter| {
                                    let clip = info.viewport_in_pixels();
                                    let x = clip.left_px;
                                    let y = clip.from_bottom_px;
                                    let [left, bottom, right, top] = compositor::page_crop(
                                        size.height as i32 - from_y,
                                        clip.width_px,
                                        clip.height_px,
                                    );
                                    compositor::blit(
                                        painter.gl(),
                                        page,
                                        [left + from_x, bottom, right + from_x, top],
                                        [x, y, x + clip.width_px, y + clip.height_px],
                                    );
                                })),
                            });
                    }

                    // And immediately after it, while the page is the only
                    // thing on the framebuffer, take the blurred copy the
                    // chrome frosts itself against. Ordered here on
                    // purpose: a frame later and it would contain the
                    // cards, which would then be frosting against
                    // themselves.
                    // And the corners come out of it, so the chrome can
                    // be drawn back over transparency rather than over the
                    // page. Ordered after the copy so the copy is of the
                    // page as the engine drew it.
                    if let Some(capture) = &capture {
                        backdrop::capture_into(
                            &root.layer_painter(LayerId::background()),
                            content_rect,
                            capture,
                        );
                    }
                    // Only where a hole shows a backdrop. On an opaque window
                    // the destination-out pass takes the colour with it and
                    // leaves black, which is worse than the square corner it
                    // was cutting away — there, the mask below is drawn opaque
                    // over the page instead.
                    let panes = std::iter::once(content_rect)
                        .chain(split.as_ref().map(|split| split.theirs));
                    if translucent_window && !page_fullscreen {
                        for pane in panes {
                            backdrop::cut_corners_into(
                                &root.layer_painter(LayerId::background()),
                                pane,
                                // The eraser walks the framebuffer's own corners,
                                // whose origin is at the bottom left: south-west,
                                // south-east, north-west, north-east.
                                {
                                    let [nw, ne, se, sw] = theme::content_corner_radii(&palette);
                                    [sw, se, nw, ne]
                                },
                                &eraser,
                            );
                        }
                    }
                    blitted = true;
                }
            }
            // Rounded-corner masks and border, drawn over the blit.
            let new_tab_without_frame = new_tab_native_backdrop
                || (new_tab && ui::new_tab_fills_native_window(root, output.page_rect));
            // Where the card's round corners are the window's own, a rounded
            // Linux window erases them itself. An opaque mask there first
            // leaves its colour in the erase's antialiasing, a grey rim
            // round every corner. Below the window's top row that is only so
            // for the lower ones, and the upper two are masked.
            #[cfg(all(unix, not(target_os = "macos")))]
            let window_cuts_corners =
                window_rounded && (palette.fills_window || palette.appearance.seam.closes_gap());
            #[cfg(all(unix, not(target_os = "macos")))]
            let window_cuts_every_corner = window_cuts_corners && !palette.below_row;
            #[cfg(not(all(unix, not(target_os = "macos"))))]
            let window_cuts_every_corner = false;
            for pane in
                std::iter::once(content_rect).chain(split.as_ref().map(|split| split.theirs))
            {
                ui::finish_content_frame(
                    root,
                    pane,
                    &palette,
                    if !blitted || page_fullscreen || window_cuts_every_corner {
                        ui::Corners::NoMask
                    } else if translucent_window {
                        ui::Corners::Cut
                    } else {
                        ui::Corners::Masked
                    },
                    ui::CardFrame {
                        #[cfg(all(unix, not(target_os = "macos")))]
                        window_cuts_lower: window_cuts_corners,
                        sidebar_presence,
                        backdrop_tint: ui::window_chrome_tint(
                            &palette,
                            window_glass,
                            settings.sidebar_material,
                        ),
                        border: settings.content_border
                            && !new_tab_without_frame
                            && !page_fullscreen,
                        shadow: (settings.content_shadow
                            && !new_tab_without_frame
                            && !page_fullscreen)
                            .then_some(settings.content_shadow_amount),
                    },
                );
            }

            // In Split View, a ring in the accent marks the pane that has
            // the keyboard and the address bar.
            if split.is_some() {
                // Reuse the border's path. A fractional inset rounds in
                // opposite directions at the leading and trailing edges.
                root.layer_painter(LayerId::background()).rect_stroke(
                    content_rect,
                    theme::content_corners(&palette),
                    egui::Stroke::new(1.5, palette.accent.gamma_multiply(0.85)),
                    egui::StrokeKind::Inside,
                );
            }
            // The page's accessibility tree hangs from a node over the page,
            // which places its device-pixel bounds in the window.
            if let Some(webview) = &active_webview
                && let Some(tree_id) = webview.accesskit_tree_id()
                && !output.settings_open
            {
                let id = egui::Id::unique(("heion_page_accessibility", webview.id()));
                let rect = output.content_rect;
                root.interact(rect, id, egui::Sense::hover());
                let scale = f64::from(root.pixels_per_point()).recip();
                let built = root.ctx().accesskit_node_builder(id, |node| {
                    node.set_tree_id(tree_id);
                    node.set_transform(egui::accesskit::Affine::new([
                        scale,
                        0.0,
                        0.0,
                        scale,
                        f64::from(rect.min.x),
                        f64::from(rect.min.y),
                    ]));
                });
                grafted = built.map(|()| tree_id);
            }

            ui_output = Some(output);
        });
        // egui has handed AccessKit this pass's tree, graft included, so the
        // page's own updates can follow. Updates for any other tree belong to
        // a page no longer on screen, which nothing would graft: AccessKit
        // refuses those outright.
        let updates = std::mem::take(&mut *state.pending_accesskit_updates.borrow_mut());
        if let Some(adapter) = self.egui_glow.egui_winit.accesskit.as_mut() {
            for update in updates {
                if Some(update.tree_id) == grafted {
                    adapter.update_if_active(|| update);
                }
            }
        }

        use glow::HasContext as _;
        let size = [window_size.width, window_size.height];
        if self
            .composition
            .as_ref()
            .is_none_or(|frame| frame.size != size)
        {
            if let Some(old) = self.composition.take() {
                old.destroy(&gl);
            }
            self.composition = compositor::ColorTarget::new(&gl, size);
        }
        // With limited GPU memory the ordinary window target is still usable.
        state.window_rendering_context.prepare_for_rendering();
        // SAFETY: the rendering context is current. Both the clear and subsequent
        // paint callbacks target our private colour buffer when available.
        unsafe {
            if let Some(frame) = &self.composition {
                gl.bind_framebuffer(glow::FRAMEBUFFER, Some(frame.framebuffer));
            }
            gl.disable(glow::SCISSOR_TEST);
            gl.color_mask(true, true, true, true);
            gl.clear_color(0.0, 0.0, 0.0, 0.0);
            gl.clear(glow::COLOR_BUFFER_BIT);
        }
        self.egui_glow.paint(&state.window);
        // A hover card in this frame can still reference a texture evicted
        // during capture. Release it only after the frame has been painted.
        {
            let browser = state.browser.borrow();
            self.tab_previews.sync(&mut self.egui_glow.painter, |tab| {
                tab_previews::allowed(&browser, self.settings.tab_previews, tab)
            });
        }

        // Downloads the user allowed in the pass just drawn. Started here
        // rather than inside it, because the UI pass holds `controls` borrowed
        // and starting one wants the browser state too.
        #[cfg(feature = "engine-downloads")]
        {
            let accepted = state.controls.borrow_mut().take_accepted();
            let mut show_downloads = false;
            for mut offer in accepted {
                let Some(directory) = offer.directory.take() else {
                    // The picker can outlive the page. A late reply must not
                    // restart a transfer after its private Space was closed.
                    let weak = Rc::downgrade(&state);
                    state.pick_folder(move |path| {
                        if let (Some(state), Some(path)) = (weak.upgrade(), path) {
                            state.controls.borrow_mut().chose_folder(offer, path);
                            state.window.request_redraw();
                        } else {
                            offer.response.decline();
                        }
                    });
                    continue;
                };
                let source = offer.response.webview_id;
                let still_open = state
                    .browser
                    .borrow()
                    .workspaces
                    .iter()
                    .filter(|space| space.private == offer.private)
                    .flat_map(|space| &space.tabs)
                    .any(|tab| tab.webview.as_ref().is_some_and(|view| view.id() == source));
                if !still_open || !offer.response.is_pending() {
                    offer.response.decline();
                    continue;
                }
                show_downloads |= state
                    .active_webview()
                    .is_some_and(|view| view.id() == source);
                self.downloads.accept_from_engine(
                    &mut offer.response,
                    &offer.filename,
                    directory,
                    self.animation_waker.0.clone(),
                    offer.private,
                );
            }
            if show_downloads {
                let tab_id = state.browser.borrow_mut().find_or_create_downloads_tab();
                state.activate_tab(tab_id);
            }
        }

        // Answers to sites offering to open links. A private Space's tabs
        // are never asked, so every answer here is kept.
        for decided in state.controls.borrow_mut().take_handler_decided() {
            state.protocol_handlers.borrow_mut().remember(
                &decided.scheme,
                &decided.template,
                decided.decision,
            );
        }

        // Permission answers, kept so the site need not ask again. Not a
        // private Space's: it keeps nothing.
        for decided in state.controls.borrow_mut().take_decided() {
            let private = {
                let browser = state.browser.borrow();
                browser
                    .workspaces
                    .iter()
                    .filter(|space| space.private)
                    .flat_map(|space| &space.tabs)
                    .any(|tab| {
                        tab.webview
                            .as_ref()
                            .is_some_and(|webview| webview.id() == decided.webview)
                    })
            };
            if private {
                continue;
            }
            state.site_permissions.borrow_mut().remember(
                &decided.origin,
                decided.kind,
                decided.decision,
            );
        }

        // A login a page's own form sent: once its page has had its say, ask
        // whether it shows the sign-in form again, and offer it if not.
        let webview_of = |id: servo::WebViewId| {
            state
                .browser
                .borrow()
                .workspaces
                .iter()
                .flat_map(|space| &space.tabs)
                .find_map(|tab| tab.webview.clone().filter(|webview| webview.id() == id))
        };
        let due = state.controls.borrow_mut().offer_due_form_login(|id| {
            webview_of(id).is_some_and(|webview| !crate::app::load_settled(webview.load_status()))
        });
        match due {
            Some(crate::controls::FormLoginDue::Wait(wait)) => {
                self.egui_glow.egui_ctx.request_repaint_after(wait);
            },
            Some(crate::controls::FormLoginDue::Check(id, host, sent)) => match webview_of(id) {
                // Every document showing the host the login was sent from
                // is asked, so a sign-in form in a frame is found where it
                // is, and one the page moved away from is not.
                Some(webview) => {
                    let proxy = self.animation_waker.0.clone();
                    let page = webview.clone();
                    webview.frames(move |frames| {
                        let documents: Vec<servo::PipelineId> = frames
                            .iter()
                            .filter(|frame| {
                                frame
                                    .url
                                    .host_str()
                                    .is_some_and(|shown| crate::passwords::same_site(shown, &host))
                            })
                            .map(|frame| frame.id)
                            .collect();
                        let answers = std::rc::Rc::new(std::cell::RefCell::new(
                            crate::passwords::FormShownAnswers::new(documents.len()),
                        ));
                        if documents.is_empty() {
                            let _ = proxy.send_event(crate::WakerEvent::FormLoginChecked {
                                webview: id,
                                asks_again: Some(false),
                            });
                        }
                        for document in documents {
                            let answers = answers.clone();
                            let proxy = proxy.clone();
                            let sent = sent.clone();
                            page.evaluate_javascript_in_frame(
                                document,
                                crate::passwords::SIGN_IN_FORM_SHOWN,
                                move |result| {
                                    let done = answers
                                        .borrow_mut()
                                        .add(crate::passwords::asks_again(&result, &sent));
                                    if let Some(asks_again) = done {
                                        let _ =
                                            proxy.send_event(crate::WakerEvent::FormLoginChecked {
                                                webview: id,
                                                asks_again,
                                            });
                                    }
                                },
                            );
                        }
                    });
                },
                // The tab closed while the login waited.
                None => state
                    .controls
                    .borrow_mut()
                    .form_login_checked(id, Some(true)),
            },
            None => {},
        }

        self.check_login_field();
        // Logins picked from the list under a sign-in field.
        let filling = state.controls.borrow_mut().take_filling();
        for fill in filling {
            state.fill_picked_login(fill);
        }

        // Logins the user chose to save from the prompt after signing in.
        for login in state.controls.borrow_mut().take_saving() {
            let outcome =
                state
                    .vault
                    .borrow_mut()
                    .set(&login.host, &login.username, &login.password);
            // Said on screen as well as in the log: the prompt has gone, so
            // without this a failed save looks like one that worked.
            if let Err(why) = outcome {
                log::warn!("could not save the login for {}: {why}", login.host);
                state.toasts.borrow_mut().raise(
                    crate::l10n::message(
                        "password-save-failed",
                        [
                            ("username", login.username.as_str().into()),
                            ("host", login.host.as_str().into()),
                        ],
                    ),
                    why,
                    "heion-password-save".to_owned(),
                    true,
                    std::time::Instant::now(),
                );
                state.window.request_redraw();
            }
        }

        #[cfg(target_os = "macos")]
        let mut native_geometry = None;
        if let Some(output) = ui_output {
            self.content_rect_points = output.content_rect;
            self.window_drag_band = output.drag_band;
            self.page_rect_points = output.page_rect;
            self.sidebar_overlay = output.sidebar_overlay;
            self.login_offer_rect = output.login_offer;
            self.sidebar_bounds = output.sidebar_bounds;
            self.controls_open = output.controls_open;
            self.settings_open = output.settings_open;
            let scale = self.egui_glow.egui_ctx.pixels_per_point();
            let cursor = self.cursor_points(scale);
            if self.hovered_webview.is_some()
                && (self.hovered_webview != active_webview
                    || (self.pointer_owner != PointerOwner::Page
                        && !cursor.is_some_and(|point| self.pointer_hits_page(point))))
            {
                self.leave_webview();
            }
            #[cfg(any(target_os = "macos", unix))]
            {
                #[cfg(not(target_os = "macos"))]
                let fullscreen = state.window.fullscreen().is_some();
                let ctx = &self.egui_glow.egui_ctx;
                let zoom = ctx.zoom_factor();
                let controls_over_page = !fullscreen
                    && !output.settings_open
                    && active_webview.is_some()
                    && window_controls.is_some_and(|rect| {
                        output.content_rect.intersects(rect)
                            && !output
                                .sidebar_overlay
                                .is_some_and(|sidebar| sidebar.contains_rect(rect))
                    });
                self.controls_hover_rect = window_controls
                    .filter(|_| controls_over_page)
                    .map(|rect| rect.expand(8.0 / zoom));
                let controls_hovered = self
                    .controls_hover_rect
                    .is_some_and(|rect| cursor.is_some_and(|point| rect.contains(point)));
                let opacity = ctx.animate_bool_with_time(
                    egui::Id::unique("native_window_controls_visible"),
                    !controls_over_page || controls_hovered,
                    palette.material.animation.min(0.16),
                );
                #[cfg(target_os = "macos")]
                {
                    native_geometry = Some((output.native_glass, zoom, opacity));
                }
                // Drawn by Heion on Linux, next frame, at this opacity.
                #[cfg(not(target_os = "macos"))]
                self.controls_opacity.set(opacity);
            }
            state
                .content_origin
                .set((output.content_rect.min.x, output.content_rect.min.y));
            // Debug-only, and only when asked: go somewhere so the picture at
            // the end of this frame lands in the middle of a page transition.
            // Here rather than at the top of the redraw, because *here* is
            // where a real action lands — after the pass that built this
            // frame's shapes, so the frame about to be painted is still the
            // page being left. Applying it any earlier photographs the page
            // that is arriving crossing over itself. See `shot.rs`.
            if let Some(shot) = &mut self.shot
                && let Some(url) = shot.navigate()
            {
                self.draining = true;
                self.apply_action(UiAction::Navigate(url));
                self.draining = false;
            }
            if self.shot.as_ref().is_some_and(crate::shot::Shot::cycle) {
                self.draining = true;
                self.apply_action(UiAction::ToggleSidebar);
                self.draining = false;
            }
            if self.shot.is_some()
                && let Some(section) = crate::shot::settings_section()
                    .and_then(|index| crate::state::SettingsSection::ALL.get(index))
            {
                let mut browser = self.state.browser.borrow_mut();
                if let Some(id) = browser.active_tab
                    && let Some(tab) = browser.tab_mut(id)
                {
                    tab.edit_settings_navigation(|nav| nav.page.section = *section);
                }
            }
            if self.shot.as_ref().is_some_and(crate::shot::Shot::new_space) {
                self.draining = true;
                self.apply_action(UiAction::NewWorkspace);
                self.draining = false;
            }
            self.draining = true;
            for action in output.actions {
                self.apply_action(action);
            }
            self.draining = false;
            if let Some(command) = find_command.take() {
                self.apply_find(command);
            }
        }
        // Nothing else will wake the loop when a notification's time is up, or
        // while one is still growing out of the bell.
        {
            let toasts = state.toasts.borrow();
            if palette.material.animation > 0.0 && toasts.morphing(frame_now) {
                self.request_animation_frame();
            }
            if let Some(deadline) = toasts.next_deadline(frame_now) {
                self.pending_repaint_at = Some(
                    self.pending_repaint_at
                        .map_or(deadline, |at| at.min(deadline)),
                );
            }
        }
        if !state.browser.borrow_mut().save_session() {
            self.repaint_at.request(std::time::Duration::from_secs(1));
        }
        self.downloads.save();
        if state.library.borrow().needs_save()
            && self.library_saved_at.elapsed() > std::time::Duration::from_secs(10)
        {
            state.library.borrow_mut().save();
            self.library_saved_at = std::time::Instant::now();
        }

        // Actions can re-enter the engine or open an AppKit panel. Rebind the
        // window after them and publish the whole composition in a single copy.
        if state.window_rendering_context.make_current().is_err() {
            return;
        }
        state.window_rendering_context.prepare_for_rendering();
        if let Some(frame) = &self.composition {
            let full = [0, 0, size[0] as i32, size[1] as i32];
            compositor::blit(&gl, frame.framebuffer, full, full);
        }
        #[cfg(all(unix, not(target_os = "macos")))]
        if self.window_shadow.is_some() {
            round_window_corners(
                &gl,
                &self.corner_eraser,
                size,
                window_rounded
                    .then(|| theme::LINUX_WINDOW_RADIUS * state.window.scale_factor() as f32),
            );
        }
        // The picture of a page on its way out, taken in the one moment it can
        // be: the chrome has just been painted, the framebuffer still holds the
        // page the reader is leaving, and the buffers have not swapped. The
        // action that starts a crossing was applied long before this, which is
        // why it only left a note.
        if let Some(wanted) = self.crossing_wanted.take() {
            // egui's, not the window's: `pixels_per_point` is
            // `zoom_factor * scale_factor`, and `was` is an egui rect in
            // points. Every other point-to-pixel conversion in this file
            // already uses it; with the raw scale factor a zoomed chrome
            // photographs the wrong rectangle.
            let scale = self.egui_glow.egui_ctx.pixels_per_point();
            let size = state.window.inner_size();
            let was = wanted.was;
            // GL's origin is the bottom left and egui's is the top, so the
            // rectangle has to be turned over before it is asked for.
            let top = (was.min.y * scale).round() as i32;
            let height = (was.height() * scale).round() as i32;
            let source = [
                (was.min.x * scale).round() as i32,
                (size.height as i32 - top - height).max(0),
                (was.width() * scale).round() as i32,
                height,
            ];
            // Only the dissolve wants a defocused page; the other three want
            // to be able to read theirs while it moves.
            self.crossing_copier
                .soften_by(transition::defocus(wanted.seam));
            let ground = crate::theme::page_base(&self.palette());
            self.crossing_copier.set_ground(ground);
            self.crossing_copier.capture(
                state.window_rendering_context.glow_gl_api().as_ref(),
                source,
            );
            if let Some(copy) = self
                .crossing_copier
                .take(&mut self.egui_glow.painter, ground)
            {
                let page = match copy {
                    backdrop::Copy::Texture { id, .. } => transition::Picture::Native(id),
                    backdrop::Copy::Image(image) => {
                        transition::Picture::Loaded(self.egui_glow.egui_ctx.load_texture(
                            "heion-crossing",
                            image,
                            egui::TextureOptions::LINEAR,
                        ))
                    },
                };
                self.crossing = Some(transition::Crossing::new(
                    page,
                    was,
                    wanted.seen,
                    wanted.seam,
                    wanted.way,
                    wanted.motion,
                ));
            }
            state.window.request_redraw();
        }
        if self
            .crossing
            .as_ref()
            .is_some_and(transition::Crossing::done)
        {
            self.crossing = None;
            state.window.request_redraw();
        }
        // Before the swap: after it the back buffer holds whatever the driver
        // feels like, which here is the frame before last.
        if let Some(shot) = &mut self.shot {
            let size = state.window.inner_size();
            if shot.tick(
                state.window_rendering_context.glow_gl_api().as_ref(),
                (size.width, size.height),
            ) {
                state.quit_requested.set(true);
            }
            state.window.request_redraw();
        }
        // Submit the completed GL command stream before surfman publishes its
        // IOSurface. Core Animation samples that surface in a separate process.
        // Commit native glass and the framebuffer together so the effect
        // always samples the backdrop from the same frame.
        #[cfg(target_os = "macos")]
        {
            use objc2_quartz_core::CATransaction;
            // SAFETY: the window OpenGL context is still current.
            unsafe { gl.flush() };
            CATransaction::begin();
            CATransaction::setDisableActions(true);
            if let Some((ref native, zoom, _)) = native_geometry
                && let Some(backdrop) = &self._vibrancy
            {
                backdrop.update_address(native.address, zoom);
            }
            if let Some(backdrop) = &self._vibrancy {
                backdrop.update_window_backdrop(
                    window_glass,
                    self.settings.sidebar_material.is_glass(),
                    palette,
                );
            }
            if let Some(overlays) = &mut self.glass_overlays {
                overlays.present(&self.egui_glow.egui_ctx);
            }
            if let Some((native, _, opacity)) = native_geometry
                && let Some(backdrop) = &self._vibrancy
                && backdrop.update_window_controls(opacity, native.unified_toolbar)
            {
                state.window.request_redraw();
            }
        }
        #[cfg(all(unix, not(target_os = "macos")))]
        if let Some(shadow) = &mut self.window_shadow {
            shadow.update(&state.window, window_rounded);
        }
        state.window.pre_present_notify();
        state.window_rendering_context.present();
        #[cfg(target_os = "macos")]
        {
            // Surfman's inner transaction swaps the surface and waits for vblank.
            // Its layer and our glass are still held by the outer transaction.
            // Finish any outstanding GPU writes before WindowServer can sample
            // either image, after allowing the GPU to work through that wait.
            // SAFETY: surfman leaves the same window GL context current.
            unsafe { gl.finish() };
            objc2_quartz_core::CATransaction::commit();
        }

        // Include repaint requests from native overlays made during painting.
        let egui_deadline = self.repaint_at.take();
        if self.egui_glow.egui_ctx.requested_repaint_last_pass()
            || egui_deadline.is_some_and(|deadline| deadline <= std::time::Instant::now())
        {
            self.request_animation_frame();
        } else if let Some(deadline) = egui_deadline {
            self.pending_repaint_at = Some(
                self.pending_repaint_at
                    .map_or(deadline, |at| at.min(deadline)),
            );
        }
    }

    /// Put to sleep the background tabs that have gone unseen for as long as
    /// the reader asked, checking once a minute, and wake for the next check.
    pub(super) fn sleep_idle_tabs(&mut self, now: std::time::Instant) {
        const EVERY: std::time::Duration = std::time::Duration::from_secs(60);
        let minutes = self.settings.suspend_tabs_after;
        if minutes == 0 {
            return;
        }
        if now.saturating_duration_since(self.tabs_checked_at) >= EVERY {
            self.tabs_checked_at = now;
            let idle = self.state.browser.borrow().idle_tabs(
                std::time::Duration::from_secs(u64::from(minutes) * 60),
                now.saturating_duration_since(self.launched_at),
            );
            if !idle.is_empty() {
                self.state.suspend_tabs(&idle);
            }
        }
        let next = self.tabs_checked_at + EVERY;
        self.pending_repaint_at = Some(self.pending_repaint_at.map_or(next, |at| at.min(next)));
    }

    pub(super) fn request_animation_frame(&mut self) {
        // Surfman already waits for the display's next swap interval when
        // presenting on macOS. A second display-link wait here halves the
        // number of frames an animation can present.
        if cfg!(target_os = "macos") {
            self.state.window.request_redraw();
            return;
        }
        if self.animation_pending {
            return;
        }
        if let Some(driver) = self.state.window_rendering_context.refresh_driver() {
            self.animation_pending = true;
            let proxy = self.animation_waker.0.clone();
            driver.observe_next_frame(Box::new(move || {
                let _ = proxy.send_event(WakerEvent::AnimationFrame);
            }));
        } else {
            self.state.window.request_redraw();
        }
    }

    /// Ask for a picture of the page on its way out.
    ///
    /// Recorded rather than taken: the only moment the framebuffer holds the
    /// departing page *and* still holds it is after the chrome has been painted
    /// and before the buffers are swapped, and actions are applied well before
    /// that. See `redraw`'s tail.
    pub(super) fn want_crossing(&mut self, way: transition::Way) {
        // Only from inside the redraw's own action drain.
        //
        // The note is cashed at the end of a redraw, on the reasoning that the
        // frame just painted is still the page being left — which is true only
        // because the drain runs *after* the pass that built that frame's
        // shapes. An action applied from an event handler (a keyboard
        // shortcut, a swipe, an open-url from the platform) is applied before
        // any pass at all, so the next frame paints the page that has already
        // arrived and photographing it crosses a page over itself.
        //
        // A hard cut is the right answer there. It is what happened before any
        // of this existed, and it is a great deal better than a transition
        // that animates the wrong picture.
        if !self.draining {
            return;
        }
        // One at a time. A second crossing armed while one is in flight would
        // photograph the first one's own overlay — the copy is painted into
        // the very framebuffer the next copy is read from — and blend two
        // departing pages into one ghost. The second navigation cuts instead.
        if self.crossing.is_some() {
            self.crossing = None;
            return;
        }
        let palette = self.palette();
        if !self.animations_allowed()
            || !transition::Crossing::wanted(&palette)
            || self.page_rect_points.width() < 1.0
        {
            return;
        }
        self.crossing_wanted = Some(transition::Wanted {
            seam: palette.appearance.seam,
            way,
            was: self.page_rect_points,
            seen: self.content_rect_points,
            motion: palette.appearance.motion,
        });
    }

    pub(super) fn palette(&self) -> Palette {
        let target = self.target_palette();
        let Some((from, started)) = &self.theme_fade else {
            return target;
        };
        let t = started.elapsed().as_secs_f32() / THEME_FADE.as_secs_f32();
        if t >= 1.0 {
            target
        } else {
            theme::lerp(from, &target, glass::ease_out(t))
        }
    }

    /// The accent actually in force.
    ///
    /// One global choice, unless the reader has asked for the workspace to
    /// pick it — in which case `WORKSPACE_COLORS`, which used to be spent on a
    /// seven-point dot, becomes the colour of the whole window and a space
    /// stops being a filter over a tab list and starts being a place.
    pub(super) fn accent(&self) -> theme::AccentColor {
        if !self.settings.appearance.workspace_accent {
            return self.settings.accent;
        }
        let colour = self.space_colour;
        theme::AccentColor::Custom(colour.r(), colour.g(), colour.b())
    }

    pub(super) fn target_palette(&self) -> Palette {
        theme::resolve(
            self.settings.theme,
            self.system_dark,
            self.accent(),
            &effective_appearance(self.settings.appearance, self.reduce_motion),
        )
        // The layout, stamped on the same way the translucency setting is:
        // in full-page mode the page has the window to itself, so its corners
        // are the window's corners and there is no gap to hold.
        .filling_window(self.settings.layout == crate::settings::Layout::FullPage)
    }

    /// The desktop's colours, motion or interface font changed.
    #[cfg(all(unix, not(target_os = "macos")))]
    pub(super) fn desktop_look_changed(&mut self) {
        let look = freedesktop::look();
        self.update_reduced_motion(look.reduce_motion);
        let accent_moved = theme::system_accent() != look.accent;
        theme::set_system_accent(look.accent);
        install_fonts(&self.egui_glow.egui_ctx);
        if let Some(dark) = look.dark {
            self.update_system_theme(dark);
        }
        if accent_moved && self.accent() == theme::AccentColor::System {
            self.start_theme_fade();
        }
        self.state.window.request_redraw();
    }

    pub(super) fn update_system_theme(&mut self, dark: bool) {
        if self.settings.theme != theme::ThemeMode::Auto || self.system_dark == dark {
            return;
        }
        let from = self.palette();
        self.system_dark = dark;
        self.applied_theme.2 = dark;
        self.start_theme_fade_from(from);
    }

    /// Begin crossing to whatever the settings now say, from wherever the
    /// chrome currently is — so changing the theme twice in quick succession
    /// carries on from the middle rather than snapping back.
    pub(super) fn start_theme_fade(&mut self) {
        self.start_theme_fade_from(self.palette());
    }

    /// Begin a theme crossfade from the palette that was visible before an
    /// external event changed the target. System appearance notifications need
    /// this separate form because `system_dark` has already changed by the
    /// time they reach the event loop.
    pub(super) fn start_theme_fade_from(&mut self, from: Palette) {
        if self.animations_allowed() {
            self.theme_fade = Some((from, std::time::Instant::now()));
            self.apply_platform_theme();
        } else {
            self.theme_fade = None;
            self.apply_theme();
        }
        self.state.window.request_redraw();
    }

    pub(super) fn update_reduced_motion(&mut self, reduced: bool) {
        if self.reduce_motion == reduced {
            return;
        }
        self.reduce_motion = reduced;
        if reduced {
            self.theme_fade = None;
            self.crossing = None;
            self.crossing_wanted = None;
            self.egui_glow.egui_ctx.clear_animations();
        }
        theme::apply(&self.egui_glow.egui_ctx, &self.palette());
        self.state.window.request_redraw();
    }

    pub(super) fn animations_allowed(&self) -> bool {
        !self.reduce_motion && self.settings.appearance.motion > 0.0
    }

    /// Re-style the chrome and tell every webview the new prefers-color-scheme.
    pub(super) fn apply_theme(&mut self) {
        theme::apply(&self.egui_glow.egui_ctx, &self.palette());
        self.apply_platform_theme();
    }

    /// Send the target colour scheme to all embedded webviews.
    pub(super) fn apply_platform_theme(&mut self) {
        let target = self.target_palette();
        self.state.set_engine_theme(target.dark);
    }

    /// Cache each favicon when Servo publishes it for a live page.
    pub(super) fn refresh_favicons(&mut self, changed: std::collections::HashSet<WebViewId>) {
        let browser = self.state.browser.borrow();
        self.favicons
            .retain(|id, _| browser.tab(*id).is_some_and(|tab| tab.webview.is_some()));
        let private_tabs: std::collections::HashSet<_> = browser
            .workspaces
            .iter()
            .filter(|space| space.private)
            .flat_map(|space| space.tabs.iter().map(|tab| tab.id))
            .collect();
        for tab in browser.workspaces.iter().flat_map(|space| &space.tabs) {
            let Some(webview) = &tab.webview else {
                continue;
            };
            if !changed.contains(&webview.id()) {
                continue;
            }
            let Some(favicon) = webview.favicon() else {
                self.favicons.remove(&tab.id);
                continue;
            };
            let (width, height) = (favicon.width, favicon.height);
            let Some(length) = width
                .checked_mul(height)
                .and_then(|pixels| pixels.checked_mul(4))
            else {
                continue;
            };
            if length == 0 || length > 16 * 1024 * 1024 {
                continue;
            }
            let Some(bytes) = favicon.data().get(..length as usize) else {
                continue;
            };
            let rgba = match favicon.format {
                servo::PixelFormat::RGBA8 => bytes.to_vec(),
                servo::PixelFormat::BGRA8 => bytes
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .flat_map(|px| [px[2], px[1], px[0], px[3]])
                    .collect(),
                _ => continue,
            };
            drop(favicon);
            let Some(image) = favicons::thumbnail(width, height, rgba) else {
                continue;
            };
            let texture = favicons::upload(&self.egui_glow.egui_ctx, &image);
            if let Some(url) = webview.url()
                && let Some(icon) = favicons::LiveIcon::new(url.as_str(), texture.clone())
            {
                // A private Space's icons stay in memory with its tabs.
                if !private_tabs.contains(&tab.id) {
                    self.saved_favicons.remember(url.as_str(), &image, texture);
                }
                self.favicons.insert(tab.id, icon);
            }
        }
    }
}

/// Keep the OS window appearance (titlebar material, traffic lights) in sync
/// with the app theme. Auto releases the override so AppKit takes over.
pub(super) fn sync_window_theme(window: &Window, mode: theme::ThemeMode) {
    let override_theme = match mode {
        theme::ThemeMode::Auto => None,
        theme::ThemeMode::Light => Some(winit::window::Theme::Light),
        theme::ThemeMode::Dark => Some(winit::window::Theme::Dark),
    };
    window.set_theme(override_theme);
}

/// The icon for X11 window managers, which read it off the window. Wayland
/// compositors take the icon from the desktop file instead.
#[cfg(all(unix, not(target_os = "macos")))]
pub(super) fn linux_window_icon() -> Option<winit::window::Icon> {
    let image = image::load_from_memory(include_bytes!("../assets/icon/heion-128.png"))
        .ok()?
        .into_rgba8();
    let (width, height) = image.dimensions();
    winit::window::Icon::from_rgba(image.into_raw(), width, height).ok()
}

pub(super) fn system_is_dark(window: &Window) -> bool {
    #[cfg(target_os = "macos")]
    if let Some(dark) = macos_appearance::system_is_dark() {
        return dark;
    }
    // The portal's colour scheme is what GNOME's and Plasma's own apps
    // follow; winit's guess is only for desktops that publish none.
    #[cfg(all(unix, not(target_os = "macos")))]
    if let Some(dark) = freedesktop::look().dark {
        return dark;
    }
    window.theme() == Some(winit::window::Theme::Dark)
}

/// Use each desktop's interface face, falling back to egui's bundled fonts
/// where it is unavailable.
///
/// Families are assembled in order: the text faces first, then the Phosphor
/// icon font, then Noto Sans JP for CJK. Since egui 0.38 the default
/// definitions can start empty, and an icon font at the head of a family
/// answers for Latin letters with blank glyphs.
pub(super) fn install_fonts(ctx: &egui::Context) {
    use egui::FontFamily::{Monospace, Proportional};

    let mut fonts = egui::FontDefinitions::default();
    // Register a face and place it in each family, first or last.
    fn add(
        fonts: &mut egui::FontDefinitions,
        name: &str,
        data: egui::FontData,
        families: &[(egui::FontFamily, bool)],
    ) {
        fonts.font_data.insert(name.to_owned(), Arc::new(data));
        for (family, front) in families {
            let list = fonts.families.entry(family.clone()).or_default();
            list.retain(|existing| existing != name);
            if *front {
                list.insert(0, name.to_owned());
            } else {
                list.push(name.to_owned());
            }
        }
    }

    #[cfg(target_os = "macos")]
    {
        if let Ok(bytes) = std::fs::read("/System/Library/Fonts/SFNS.ttf") {
            // A reading in a face that is missing a letter falls back to the
            // text face rather than to an icon.
            add(
                &mut fonts,
                "SF Pro",
                egui::FontData::from_owned(bytes),
                &[(Proportional, true), (Monospace, false)],
            );
        }
        if let Ok(bytes) = std::fs::read("/System/Library/Fonts/SFNSMono.ttf") {
            add(
                &mut fonts,
                "SF Mono",
                egui::FontData::from_owned(bytes),
                &[(Monospace, true)],
            );
        }
    }

    // Both the clock and the rest of the interface inherit this face.
    #[cfg(target_os = "windows")]
    if let Some(root) = std::env::var_os("SystemRoot") {
        let dir = std::path::Path::new(&root).join("Fonts");
        for (face, file) in [
            ("Segoe UI Variable", "SegUIVar.ttf"),
            ("Segoe UI", "segoeui.ttf"),
        ] {
            if let Ok(bytes) = std::fs::read(dir.join(file)) {
                add(
                    &mut fonts,
                    face,
                    egui::FontData::from_owned(bytes),
                    &[(Proportional, true), (Monospace, false)],
                );
                break;
            }
        }
    }

    // The desktop's interface font — Adwaita Sans or Cantarell on GNOME,
    // Noto Sans on Plasma — found through fontconfig, as GTK and Qt find it.
    // Heion keeps its own sizes, which the whole layout is drawn against.
    #[cfg(all(unix, not(target_os = "macos")))]
    if let Some((family, _size)) = freedesktop::look().font
        && let Some(path) = freedesktop::font_file(&family)
        && let Ok(bytes) = std::fs::read(&path)
    {
        add(
            &mut fonts,
            "Desktop",
            egui::FontData::from_owned(bytes),
            &[(Proportional, true), (Monospace, false)],
        );
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    if let Some(path) = freedesktop::font_file("monospace")
        && let Ok(bytes) = std::fs::read(&path)
    {
        add(
            &mut fonts,
            "Desktop Mono",
            egui::FontData::from_owned(bytes),
            &[(Monospace, true)],
        );
    }

    // Phosphor icon set, vendored — registered as its own family so icons are
    // drawn as text (crisp at any DPI) rather than hand-traced paths, and as a
    // fallback on the text families, after the text faces, so an icon glyph
    // inline in a label still resolves.
    add(
        &mut fonts,
        "phosphor",
        egui::FontData::from_static(include_bytes!("../assets/fonts/Phosphor.ttf")),
        &[
            (egui::FontFamily::Name(icons::PHOSPHOR_FAMILY.into()), true),
            (Proportional, false),
            (Monospace, false),
        ],
    );

    // Egui supplies no CJK glyphs in its default fonts. Register a fallback
    // for Japanese translations and page titles on all three platforms.
    add(
        &mut fonts,
        "Noto Sans JP",
        egui::FontData::from_static(include_bytes!("../assets/fonts/NotoSansJP.ttf")),
        &[(Proportional, false), (Monospace, false)],
    );

    // The start page's clock is set far thinner or heavier than text is. Where
    // the system has a face that can go there it leads, and the text faces
    // stand behind it.
    let clock = egui::FontFamily::Name(crate::newtab_hero::CLOCK_FAMILY.into());
    let text = fonts
        .families
        .get(&Proportional)
        .cloned()
        .unwrap_or_default();
    fonts.families.insert(clock, text);

    ctx.set_fonts(fonts);
}

/// Make the window opaque, then take its corners away.
///
/// The window is transparent on Wayland only so that its corners can be: the
/// chrome was composed for an opaque window, with translucent tints laid over
/// nothing, and the compositor used to ignore the alpha that left. Setting it
/// back to one everywhere shows exactly what that did; the four corners are
/// then erased to GNOME's radius, with a pixel of antialiasing, unless the
/// window is maximized or fullscreen and has square corners.
#[cfg(all(unix, not(target_os = "macos")))]
pub(super) fn round_window_corners(
    gl: &glow::Context,
    eraser: &Arc<Mutex<backdrop::Eraser>>,
    size: [u32; 2],
    radius_px: Option<f32>,
) {
    use glow::HasContext as _;
    // SAFETY: the window's context is current and its framebuffer bound, as
    // the blit before this left them; the state changed is put back.
    unsafe {
        let scissor = gl.is_enabled(glow::SCISSOR_TEST);
        gl.disable(glow::SCISSOR_TEST);
        gl.color_mask(false, false, false, true);
        gl.clear_color(0.0, 0.0, 0.0, 1.0);
        gl.clear(glow::COLOR_BUFFER_BIT);
        gl.color_mask(true, true, true, true);
        gl.viewport(0, 0, size[0] as i32, size[1] as i32);
        if scissor {
            gl.enable(glow::SCISSOR_TEST);
        }
    }
    if let Some(radius) = radius_px
        && let Ok(mut eraser) = eraser.lock()
    {
        eraser.cut_corners(gl, [0, 0, size[0] as i32, size[1] as i32], [radius; 4]);
    }
}

/// libadwaita's window outline, a hairline of white just inside the edge,
/// which keeps a dark window's edge from melting into a dark desktop.
#[cfg(all(unix, not(target_os = "macos")))]
pub(super) fn window_outline(ctx: &egui::Context) {
    let rect = ctx.content_rect();
    let painter = ctx.layer_painter(egui::LayerId::new(
        egui::Order::Debug,
        egui::Id::unique("heion_window_outline"),
    ));
    // In points, which the reader's zoom scales; the window's corners are not.
    painter.rect_stroke(
        rect,
        theme::LINUX_WINDOW_RADIUS / ctx.zoom_factor(),
        egui::Stroke::new(1.0 / ctx.zoom_factor(), egui::Color32::from_white_alpha(18)),
        egui::StrokeKind::Inside,
    );
}

#[cfg(test)]
mod motion_tests {
    use super::*;

    #[test]
    fn reduced_motion_preserves_the_saved_animation_speed() {
        let saved = theme::Appearance {
            motion: 0.21,
            ..Default::default()
        };
        let reduced = effective_appearance(saved, true);
        assert_eq!(reduced.motion, 0.0);
        assert_eq!(reduced.material().animation, 0.0);
        assert_eq!(
            effective_appearance(saved, false).material().animation,
            0.21
        );
    }
}

#[cfg(test)]
mod split_tests {
    use super::split_panes;
    use crate::state::SplitLayout;

    fn rect(w: f32, h: f32) -> egui::Rect {
        egui::Rect::from_min_size(egui::pos2(100.0, 50.0), egui::vec2(w, h))
    }

    #[test]
    fn side_by_side_panes_share_the_width_around_the_gap() {
        let (first, second) = split_panes(rect(808.0, 600.0), SplitLayout::default(), 8.0);
        assert_eq!(first.width(), 400.0);
        assert_eq!(second.width(), 400.0);
        assert_eq!(second.min.x - first.max.x, 8.0);
        assert_eq!(first.height(), 600.0);
    }

    #[test]
    fn stacked_panes_share_the_height_by_the_ratio() {
        let layout = SplitLayout {
            ratio: 0.25,
            stacked: true,
        };
        let (first, second) = split_panes(rect(800.0, 408.0), layout, 8.0);
        assert_eq!(first.height(), 100.0);
        assert_eq!(second.height(), 300.0);
        assert_eq!(second.min.y - first.max.y, 8.0);
        assert_eq!(first.width(), 800.0);
    }

    #[test]
    fn neither_pane_shrinks_past_a_fifth() {
        let layout = SplitLayout::default().with_ratio(0.01);
        assert_eq!(layout.ratio, SplitLayout::MIN_RATIO);
        assert_eq!(SplitLayout::default().with_ratio(f32::NAN).ratio, 0.5);
    }
}
