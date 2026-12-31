//! The event loop: startup, waker events, window and keyboard input, and the shortcuts Heion handles before a page sees them.

use super::*;

/// Whether a page that a click opens belongs behind the tab in front, as it
/// does for a link opened to be read later: with ⌘ (Control elsewhere), with
/// the middle button, or from the menu a right click brings up. Shift asks
/// for it in front.
///
/// The engine opens a new view for the first two and does not say why, so
/// this looks at the click itself.
pub(crate) fn opens_behind(button: MouseButton, held: ModifiersState) -> bool {
    let held = keyboard::keyboard_modifiers_from_winit_modifiers(held);
    let new_tab = match button {
        MouseButton::Left => held.contains(CMD_OR_CONTROL),
        MouseButton::Middle | MouseButton::Right => true,
        _ => false,
    };
    new_tab && !held.contains(keyboard_types::Modifiers::SHIFT)
}

/// The modifier keys that change what a click does.
const HELD_KEYS: [(keyboard_types::Modifiers, NamedKey, keyboard_types::Code); 4] = [
    (
        keyboard_types::Modifiers::META,
        NamedKey::Meta,
        keyboard_types::Code::MetaLeft,
    ),
    (
        keyboard_types::Modifiers::CONTROL,
        NamedKey::Control,
        keyboard_types::Code::ControlLeft,
    ),
    (
        keyboard_types::Modifiers::SHIFT,
        NamedKey::Shift,
        keyboard_types::Code::ShiftLeft,
    ),
    (
        keyboard_types::Modifiers::ALT,
        NamedKey::Alt,
        keyboard_types::Code::AltLeft,
    ),
];

/// The modifiers the engine counts as held once a page has had `event`: the
/// ones the event carries, and the key itself if it is one of them.
fn held_after(event: &keyboard_types::KeyboardEvent) -> keyboard_types::Modifiers {
    let mut held = event.modifiers;
    if let Some((modifier, ..)) = HELD_KEYS
        .iter()
        .find(|(_, name, _)| event.key == Key::Named(*name))
    {
        held.set(*modifier, event.state == keyboard_types::KeyState::Down);
    }
    held
}

/// The key events that bring an engine which counts `believed` as held to
/// what is really `held`.
fn keys_to_match(
    mut believed: keyboard_types::Modifiers,
    held: keyboard_types::Modifiers,
) -> Vec<servo::KeyboardEvent> {
    let mut events = Vec::new();
    for (modifier, name, code) in HELD_KEYS {
        if held.contains(modifier) == believed.contains(modifier) {
            continue;
        }
        let event = servo::KeyboardEvent::new_without_event(
            if held.contains(modifier) {
                keyboard_types::KeyState::Down
            } else {
                keyboard_types::KeyState::Up
            },
            Key::Named(name),
            code,
            keyboard_types::Location::Left,
            believed,
            false,
            false,
        );
        believed = held_after(&event.event);
        events.push(event);
    }
    events
}

impl RunningApp {
    /// Hand a key to the page, and note what the engine now counts as held.
    pub(super) fn send_key_to_page(
        &mut self,
        webview: &WebView,
        event: servo::KeyboardEvent,
    ) -> servo::InputEventId {
        self.page_modifiers = held_after(&event.event);
        webview.notify_input_event(InputEvent::Keyboard(event))
    }

    /// Tell the engine which modifiers are really held.
    ///
    /// It knows them only from the keys a page gets, and a page does not get
    /// them all. ⌘ goes down in the page and comes up in another app after
    /// ⌘Tab, or in the command bar after ⌘L, and the engine would take the
    /// next click for a ⌘-click and open its link in a new tab.
    fn match_page_modifiers(&mut self, webview: &WebView) {
        let held = keyboard::keyboard_modifiers_from_winit_modifiers(self.modifiers);
        for event in keys_to_match(self.page_modifiers, held) {
            self.send_key_to_page(webview, event);
        }
    }

    pub(super) fn handle_window_event(&mut self, event_loop: &ActiveEventLoop, event: WindowEvent) {
        let state = self.state.clone();

        // winit only forwards WM_SETTINGCHANGE when the colour theme
        // changes. Also check on return from Windows Settings.
        #[cfg(target_os = "windows")]
        if matches!(
            event,
            WindowEvent::Focused(true) | WindowEvent::ThemeChanged(_)
        ) {
            self.update_reduced_motion(windows_backdrop::reduced_motion());
        }

        match event {
            WindowEvent::CloseRequested => {
                event_loop.exit();
                return;
            },
            WindowEvent::DroppedFile(path) => {
                // A file dropped anywhere on the window opens in a new tab.
                if let Ok(url) = Url::from_file_path(&path) {
                    state.open_new_tab(url);
                }
                return;
            },
            WindowEvent::Resized(new_size) => {
                // The window was taken out of fullscreen from outside the
                // page, with the green button or the View menu: the page
                // follows.
                if state
                    .page_fullscreen
                    .get()
                    .is_some_and(|(_, window_was_fullscreen)| !window_was_fullscreen)
                    && state.window.fullscreen().is_none()
                {
                    state.leave_page_fullscreen();
                }
                if new_size.width == 0 || new_size.height == 0 {
                    return;
                }
                if state.window_rendering_context.size() != new_size {
                    state.window_rendering_context.resize(new_size);
                }
                let _ = self.egui_glow.on_window_event(&state.window, &event);
                // Asked for rather than drawn here. A live resize sends one of
                // these for every pixel the pointer moves, and drawing each
                // one waits on the GPU and commits a Core Animation
                // transaction; the system coalesces requests into one frame
                // per display refresh.
                state.window.request_redraw();
                return;
            },
            WindowEvent::RedrawRequested => {
                #[cfg(target_os = "windows")]
                let started = std::time::Instant::now();
                self.redraw();
                #[cfg(target_os = "windows")]
                {
                    self.frame_cost = started.elapsed();
                }
                return;
            },
            WindowEvent::ScaleFactorChanged { scale_factor, .. } => {
                // Servo stores the scale per view, even when they share the
                // same rendering context. Include the other pane and hidden
                // tabs now so neither keeps the previous display's scale.
                let views: Vec<_> = state
                    .browser
                    .borrow()
                    .workspaces
                    .iter()
                    .flat_map(|space| &space.tabs)
                    .filter_map(|tab| tab.webview.clone())
                    .collect();
                for webview in views {
                    webview.set_hidpi_scale_factor(Scale::new(scale_factor as f32));
                }
                let _ = self.egui_glow.on_window_event(&state.window, &event);
                state.window.request_redraw();
                return;
            },
            WindowEvent::ThemeChanged(new_theme) => {
                #[cfg(target_os = "macos")]
                let dark = macos_appearance::system_is_dark()
                    .unwrap_or(new_theme == winit::window::Theme::Dark);
                #[cfg(all(unix, not(target_os = "macos")))]
                let dark = freedesktop::look()
                    .dark
                    .unwrap_or(new_theme == winit::window::Theme::Dark);
                #[cfg(not(unix))]
                let dark = matches!(new_theme, winit::window::Theme::Dark);
                self.update_system_theme(dark);
                return;
            },
            WindowEvent::ModifiersChanged(modifiers) => {
                self.modifiers = modifiers.state();
                let _ = self.egui_glow.on_window_event(&state.window, &event);
                return;
            },
            _ => {},
        }

        // The outermost points of the window are its frame on Linux and
        // Windows: a resize cursor over them, and a press there hands the
        // resize to the compositor rather than to the chrome or the page.
        #[cfg(not(target_os = "macos"))]
        match &event {
            // A drag that began further in may cross the frame, as one does
            // that takes the window up by its top. On Linux the release after
            // a window drag is the compositor's, so the owner says nothing.
            WindowEvent::CursorMoved { .. }
                if cfg!(target_os = "windows") && self.pointer_owner != PointerOwner::Free => {},
            WindowEvent::CursorMoved { position, .. } => {
                let edge = window_buttons::edge(&state.window, *position);
                if edge != self.resize_edge {
                    self.resize_edge = edge;
                    state.window.set_cursor(
                        edge.map_or(winit::window::CursorIcon::Default, window_buttons::cursor),
                    );
                }
                if edge.is_some() {
                    return;
                }
            },
            WindowEvent::CursorLeft { .. } => self.resize_edge = None,
            WindowEvent::MouseInput {
                state: ElementState::Pressed,
                button: MouseButton::Left,
                ..
            } => {
                if let Some(direction) = self.resize_edge {
                    #[cfg(target_os = "windows")]
                    window_drag::resize_window(&state.window, direction);
                    #[cfg(not(target_os = "windows"))]
                    let _ = state.window.drag_resize_window(direction);
                    return;
                }
            },
            _ => {},
        }

        // Route the remaining (input) events: egui first, unless the cursor is
        // over the web content, in which case pointer events bypass the chrome.
        let previous_cursor = self.cursor;
        match &event {
            WindowEvent::CursorMoved { position, .. } => self.cursor = Some(*position),
            WindowEvent::CursorLeft { .. } => self.cursor = None,
            _ => {},
        }
        let scale = state.window.scale_factor() as f32 * self.egui_glow.egui_ctx.zoom_factor();
        let cursor_points = self.cursor_points(scale);
        let pointer_on_page = cursor_points.is_some_and(|point| self.pointer_hits_page(point));

        // The mouse's own Back and Forward buttons, anywhere in the window.
        // Heion's, not the page's: the engine goes nowhere for them.
        if let WindowEvent::MouseInput {
            state: element_state,
            button: button @ (MouseButton::Back | MouseButton::Forward),
            ..
        } = &event
        {
            if *element_state == ElementState::Pressed && !self.controls_open {
                self.apply_action(if *button == MouseButton::Back {
                    UiAction::Back
                } else {
                    UiAction::Forward
                });
            }
            return;
        }

        // In Split View a press on the other pane brings its tab forward.
        // The press goes no further: until the next frame the pane's
        // geometry is still the other tab's.
        if matches!(
            &event,
            WindowEvent::MouseInput {
                state: ElementState::Pressed,
                ..
            }
        ) && let Some((rect, other)) = self.split_other
            && cursor_points.is_some_and(|point| {
                rect.contains(point)
                    && !self.settings_open
                    && !self.controls_open
                    && !egui::Popup::is_any_open(&self.egui_glow.egui_ctx)
                    && self
                        .egui_glow
                        .egui_ctx
                        .layer_id_at(point)
                        .is_none_or(|layer| layer.order == egui::Order::Background)
            })
        {
            self.leave_webview();
            state.activate_tab(other);
            return;
        }

        // Re-decided on every press rather than remembered indefinitely, so a
        // mouse-up we never see — AppKit swallows one whenever it runs its own
        // window-drag loop — cannot wedge either side on. Not cleared on
        // CursorLeft: leaving the window mid-drag is exactly when the owner
        // matters most.
        if matches!(
            &event,
            WindowEvent::MouseInput {
                state: ElementState::Pressed,
                ..
            }
        ) {
            self.pointer_owner = if pointer_on_page {
                PointerOwner::Page
            } else {
                PointerOwner::Chrome
            };
        }
        #[cfg(target_os = "macos")]
        if let WindowEvent::Occluded(hidden) = &event {
            crate::aerial::set_occluded(&self.egui_glow.egui_ctx, *hidden);
            if !hidden {
                state.window.request_redraw();
            }
        }
        if let WindowEvent::Focused(focused) = &event {
            if !focused {
                self.pointer_owner = PointerOwner::Free;
                self.leave_webview();
                self.cancel_pull_refresh();
            }
            if let Some(webview) = state.active_webview() {
                if !focused {
                    self.match_page_modifiers(&webview);
                }
                webview.set_focused(*focused);
            }
        }
        if let WindowEvent::MouseWheel { delta, phase, .. } = &event
            && self.settings.gestures.enabled
        {
            let step = match delta {
                MouseScrollDelta::LineDelta(dx, dy) => egui::vec2(dx * 38.0, dy * 38.0),
                MouseScrollDelta::PixelDelta(pixels) => {
                    egui::vec2(pixels.x as f32, pixels.y as f32)
                },
            };
            // Fed in points, so the thresholds mean the same thing on a
            // Retina display as anywhere else.
            let scale = self.egui_glow.egui_ctx.pixels_per_point().max(0.1);
            let region = match cursor_points {
                _ if self.pointer_owner != PointerOwner::Free
                    || self.controls_open
                    || egui::Popup::is_any_open(&self.egui_glow.egui_ctx) =>
                {
                    gestures::Region::Blocked
                },
                Some(point)
                    if self
                        .sidebar_bounds
                        .is_some_and(|bounds| bounds.contains(point)) =>
                {
                    gestures::Region::Sidebar
                },
                Some(point) if point.y < self.content_rect_points.top() => {
                    gestures::Region::TopStrip
                },
                Some(_) => gestures::Region::Content,
                None => gestures::Region::Blocked,
            };
            let now = std::time::Instant::now();
            let previous_stroke = self.swipe.stroke_start();
            let previous_progress = self.swipe.pull_progress(now);
            let flick = self.swipe.feed(step / scale, *phase, now, region);
            self.update_pull_refresh(
                *phase,
                now,
                previous_stroke,
                previous_progress,
                pointer_on_page
                    && region == gestures::Region::Content
                    && matches!(delta, MouseScrollDelta::PixelDelta(_))
                    && self.modifiers.is_empty(),
                scale,
            );
            if let Some((direction, origin)) = flick
                && region != gestures::Region::Blocked
            {
                self.apply_gesture(self.settings.gestures.action(direction, origin));
            }
        }

        let over_content = match self.pointer_owner {
            PointerOwner::Chrome => false,
            PointerOwner::Page => true,
            PointerOwner::Free => pointer_on_page,
        };
        if matches!(
            &event,
            WindowEvent::MouseInput {
                state: ElementState::Released,
                ..
            }
        ) {
            // Cleared after the routing decision, so the release itself still
            // goes wherever the press went.
            self.pointer_owner = PointerOwner::Free;
        }

        let overlay_owns_keyboard = self.overlay_owns_keyboard();
        let keyboard_to_page = self.keyboard_to_page();
        // Keys bound for the chrome reach egui first, and a focused text
        // field takes every one of them. App shortcuts that are not text
        // editing are answered before egui sees them, so ⌘W still closes the
        // tab while the Settings search or the find bar has focus. Copy,
        // paste, select all, undo and the arrows stay with the text field.
        if !keyboard_to_page
            && let WindowEvent::KeyboardInput {
                event: key_event, ..
            } = &event
            && key_event.state == ElementState::Pressed
        {
            let keyboard_event = keyboard_event_from_winit(key_event, self.modifiers);
            if self.handle_intercepted_key_bindings(&keyboard_event, true) {
                state.window.request_redraw();
                return;
            }
        }
        let mut consumed = false;
        match &event {
            WindowEvent::CursorMoved { .. }
                if over_content
                    && pointer_on_page
                    && self.hovered_webview.is_some()
                    && self.sidebar_overlay.is_none()
                    && !self.controls_hover_rect.is_some_and(|rect| {
                        let in_controls = |p: PhysicalPosition<f64>| {
                            rect.contains(egui::pos2(p.x as f32, p.y as f32) / scale)
                        };
                        previous_cursor.is_some_and(in_controls)
                            || self.cursor.is_some_and(in_controls)
                    }) =>
            {
                // Update the adapter's click position, but leave the page's motion
                // out of egui's frame input. Processing PointerMoved there starts
                // egui's own repaint cycle even when no chrome widget is under it.
                let input_len = self.egui_glow.egui_winit.egui_input().events.len();
                let _ = self.egui_glow.on_window_event(&state.window, &event);
                self.egui_glow
                    .egui_winit
                    .egui_input_mut()
                    .events
                    .truncate(input_len);
            },
            WindowEvent::MouseWheel { .. } | WindowEvent::MouseInput { .. } if over_content => {
                // Clicks on the page take keyboard focus away from the chrome,
                // or the address bar would keep eating keystrokes.
                self.egui_glow.egui_ctx.memory_mut(|memory| {
                    if let Some(focused) = memory.focused() {
                        memory.surrender_focus(focused);
                    }
                });
                // And fold away anything of the chrome's that a click
                // elsewhere closes, which egui never hears about.
                if matches!(
                    event,
                    WindowEvent::MouseInput {
                        state: ElementState::Pressed,
                        ..
                    }
                ) {
                    ui::note_page_pressed(&self.egui_glow.egui_ctx);
                    state.window.request_redraw();
                }
            },
            // The saved-login list under a sign-in field answers the arrows,
            // Enter on a highlighted row and Escape; the field keeps every
            // other key, and typing puts the list away.
            WindowEvent::KeyboardInput {
                event: key_event, ..
            } if keyboard_to_page && state.controls.borrow().login_offer_shown() => {
                if key_event.state == ElementState::Pressed {
                    use winit::keyboard::{Key, NamedKey};
                    let key = match &key_event.logical_key {
                        Key::Named(NamedKey::ArrowDown) => Some(crate::controls::OfferKey::Down),
                        Key::Named(NamedKey::ArrowUp) => Some(crate::controls::OfferKey::Up),
                        Key::Named(NamedKey::Enter) => Some(crate::controls::OfferKey::Enter),
                        Key::Named(NamedKey::Escape) => Some(crate::controls::OfferKey::Escape),
                        _ => None,
                    };
                    let taken =
                        key.is_some_and(|key| state.controls.borrow_mut().login_offer_key(key));
                    state.window.request_redraw();
                    if taken {
                        return;
                    }
                    if key.is_none() && key_event.text.is_some() {
                        state.controls.borrow_mut().dismiss_login_offer();
                    }
                } else if matches!(
                    &key_event.logical_key,
                    winit::keyboard::Key::Named(
                        winit::keyboard::NamedKey::ArrowDown
                            | winit::keyboard::NamedKey::ArrowUp
                            | winit::keyboard::NamedKey::Escape
                    )
                ) {
                    // The press was the list's, so the release is too.
                    return;
                }
            },
            WindowEvent::KeyboardInput { .. } | WindowEvent::Ime(..) if keyboard_to_page => {},
            // A pinch over the page is the page's; egui would only take it as
            // a zoom of its own.
            WindowEvent::PinchGesture { .. } if over_content => {},
            event => {
                let response = self.egui_glow.on_window_event(&state.window, event);
                if response.repaint {
                    if matches!(event, WindowEvent::CursorMoved { .. }) {
                        // Preserve every motion event for hit testing and drags.
                        // Present the resulting hover state once per refresh.
                        self.request_animation_frame();
                    } else {
                        state.window.request_redraw();
                    }
                }
                // A move over chrome can still have to clear the page's hover.
                consumed = if matches!(event, WindowEvent::CursorMoved { .. }) {
                    false
                } else {
                    response.consumed
                        || (overlay_owns_keyboard
                            && matches!(
                                event,
                                WindowEvent::KeyboardInput { .. } | WindowEvent::Ime(..)
                            ))
                };
            },
        }
        #[cfg(target_os = "windows")]
        self.follow_title_bar(&event, over_content, cursor_points);
        if consumed {
            return;
        }

        match event {
            WindowEvent::CursorMoved { position, .. } if over_content => {
                let point = self.webview_point(position, scale);
                if let Some(webview) = state.active_webview()
                    && Rect::<f32, DevicePixel>::from(webview.size()).contains(point)
                {
                    if self.hovered_webview.as_ref() != Some(&webview) {
                        self.leave_webview();
                    }
                    webview.notify_input_event(InputEvent::MouseMove(MouseMoveEvent::new(
                        point.into(),
                    )));
                    self.hovered_webview = Some(webview);
                } else {
                    self.leave_webview();
                }
            },
            WindowEvent::CursorMoved { .. } | WindowEvent::CursorLeft { .. } => {
                self.leave_webview();
            },
            WindowEvent::Ime(ime) => {
                use servo::ImeEvent;
                use winit::event::Ime;

                if let Some(webview) = state.active_webview() {
                    match ime {
                        Ime::Enabled => {},
                        // winit sends an empty preedit just before each
                        // commit. Forwarding it would clear the composition
                        // the commit is about to insert.
                        Ime::Preedit(text, range) => {
                            if !text.is_empty() {
                                webview.notify_input_event(InputEvent::Ime(ImeEvent::Update(
                                    text, range,
                                )));
                            }
                        },
                        Ime::Commit(text) => {
                            webview.notify_input_event(InputEvent::Ime(ImeEvent::Commit(text)));
                        },
                        // Either the user dismissed the input method, or we
                        // withdrew it ourselves because focus moved. Only the
                        // first should reach the page: reporting the second
                        // blurs the element that has just been focused.
                        Ime::Disabled => {
                            if state.visible_input_method.take().is_some() {
                                webview.notify_input_event(InputEvent::Ime(ImeEvent::Dismissed));
                            }
                        },
                    }
                }
            },
            WindowEvent::MouseInput {
                state: element_state,
                button,
                ..
            } if over_content && let Some(position) = self.cursor => {
                let point = self.webview_point(position, scale);
                if let Some(webview) = state.active_webview() {
                    let rect: Rect<f32, DevicePixel> = webview.size().into();
                    if rect.contains(point) {
                        let mouse_button = match button {
                            // Servo names these the way the DOM does — a
                            // left-handed mouse swaps which physical button is
                            // "primary", and winit reports the logical one.
                            MouseButton::Left => ServoMouseButton::Primary,
                            MouseButton::Right => ServoMouseButton::Secondary,
                            MouseButton::Middle => ServoMouseButton::Auxiliary,
                            MouseButton::Back => ServoMouseButton::Back,
                            MouseButton::Forward => ServoMouseButton::Forward,
                            MouseButton::Other(value) => ServoMouseButton::Other(value),
                        };
                        let action = match element_state {
                            ElementState::Pressed => MouseButtonAction::Down,
                            ElementState::Released => MouseButtonAction::Up,
                        };
                        self.match_page_modifiers(&webview);
                        state.opens_behind.set(opens_behind(button, self.modifiers));
                        webview.notify_input_event(InputEvent::MouseButton(MouseButtonEvent::new(
                            action,
                            mouse_button,
                            point.into(),
                        )));
                    }
                }
            },
            WindowEvent::PinchGesture { delta, .. }
                if over_content && let Some(position) = self.cursor =>
            {
                // A trackpad pinch magnifies the page about the pointer, as
                // Safari does, without laying it out again.
                if let Some(webview) = state.active_webview()
                    && delta.is_finite()
                {
                    let magnification = (delta as f32).exp().clamp(0.5, 2.0);
                    webview.adjust_pinch_zoom(magnification, self.webview_point(position, scale));
                    state.window.request_redraw();
                }
            },
            WindowEvent::MouseWheel { delta, .. }
                if over_content && let Some(position) = self.cursor =>
            {
                // The page moves under the saved-login list, which stays where
                // the field was; put it away, as other browsers do.
                if state.controls.borrow().login_offer_shown() {
                    state.controls.borrow_mut().dismiss_login_offer();
                    state.window.request_redraw();
                }
                if let Some(webview) = state.active_webview() {
                    // A mouse wheel moves in notches, reported as lines; a
                    // trackpad reports pixels in a stream that is already
                    // smooth, momentum included.
                    let (delta_x, delta_y, notched) = match delta {
                        MouseScrollDelta::LineDelta(dx, dy) => {
                            ((dx * 38.0) as f64, (dy * 38.0) as f64, true)
                        },
                        MouseScrollDelta::PixelDelta(delta) => (delta.x, delta.y, false),
                    };
                    let mut event = WheelEvent::new(
                        WheelDelta {
                            x: delta_x,
                            y: delta_y,
                            z: 0.0,
                            mode: WheelMode::DeltaPixel,
                        },
                        self.webview_point(position, scale).into(),
                        keyboard::keyboard_modifiers_from_winit_modifiers(self.modifiers),
                    );
                    if notched && self.smooth_scrolling() {
                        event = event.with_smooth_scrolling();
                    }
                    webview.notify_input_event(InputEvent::Wheel(event));
                }
            },
            WindowEvent::KeyboardInput {
                event: key_event, ..
            } => {
                self.handle_keyboard_input(key_event);
            },
            _ => {},
        }
    }

    /// Whether a mouse wheel's notches glide the page rather than jump it:
    /// the setting, unless motion is off in Heion or the system asks for less.
    fn smooth_scrolling(&self) -> bool {
        self.settings.smooth_scrolling
            && self.settings.appearance.motion > 0.001
            && !self.reduce_motion
    }

    /// Move the window as soon as the pointer drags it.
    ///
    /// egui knows of a drag once it has drawn a frame with the press in it and
    /// another with the movement, and the one it started may be over by then
    /// where frames are slow. This goes by the frame that is on the screen. It
    /// waits for as much movement as takes a click to be a drag, so that egui,
    /// which has had the same events, does not take the release for a click.
    #[cfg(target_os = "windows")]
    fn follow_title_bar(
        &mut self,
        event: &WindowEvent,
        over_content: bool,
        cursor: Option<egui::Pos2>,
    ) {
        let ctx = &self.egui_glow.egui_ctx;
        match event {
            WindowEvent::MouseInput { state, button, .. } => {
                self.title_press = cursor.filter(|at| {
                    *state == ElementState::Pressed
                        && *button == MouseButton::Left
                        && !over_content
                        && ui::moves_window(ctx, *at)
                });
            },
            WindowEvent::CursorMoved { .. } => {
                let reach = ctx.options(|options| options.input_options.max_click_dist);
                if let (Some(from), Some(at)) = (self.title_press, cursor)
                    && from.distance(at) > reach
                {
                    self.title_press = None;
                    let ahead = (at - from) * ctx.pixels_per_point();
                    let ahead = (ahead.x.round() as i32, ahead.y.round() as i32);
                    window_drag::move_window(&self.state.window, ahead);
                }
            },
            WindowEvent::Focused(false) => self.title_press = None,
            _ => {},
        }
    }

    pub(super) fn cursor_points(&self, scale: f32) -> Option<egui::Pos2> {
        self.cursor
            .map(|position| egui::pos2(position.x as f32 / scale, position.y as f32 / scale))
    }

    pub(super) fn pointer_hits_page(&self, point: egui::Pos2) -> bool {
        self.content_rect_points.contains(point)
            && point.y >= self.content_rect_points.min.y + self.window_drag_band
            && !self.settings_open
            && !self.controls_open
            // Popup presses and outside dismissal belong to the chrome, even
            // when a menu opens beyond the sidebar over a live webpage.
            && !egui::Popup::is_any_open(&self.egui_glow.egui_ctx)
            && !self
                .sidebar_overlay
                .is_some_and(|rect| rect.contains(point))
            && !self
                .login_offer_rect
                .is_some_and(|rect| rect.contains(point))
            // A fullscreen page has no sidebar to reveal at the left edge.
            && (self.settings.layout.is_sidebar()
                || !ui::sidebar_trigger_contains(
                    self.egui_glow.egui_ctx.content_rect(),
                    &self.settings.appearance,
                    point,
                )
                || self.state.page_is_fullscreen())
            && self
                .egui_glow
                .egui_ctx
                .layer_id_at(point)
                .is_none_or(|layer| layer.order == egui::Order::Background)
    }

    pub(super) fn leave_webview(&mut self) {
        if let Some(webview) = self.hovered_webview.take() {
            webview.notify_input_event(InputEvent::MouseLeftViewport(
                MouseLeftViewportEvent::default(),
            ));
        }
    }

    /// Window-space physical cursor position -> webview-relative DevicePixels.
    pub(super) fn webview_point(
        &self,
        position: PhysicalPosition<f64>,
        scale: f32,
    ) -> Point2D<f32, DevicePixel> {
        Point2D::new(
            position.x as f32 - self.content_rect_points.min.x * scale,
            position.y as f32 - self.content_rect_points.min.y * scale,
        )
    }

    pub(super) fn handle_keyboard_input(&mut self, winit_event: KeyEvent) {
        let keyboard_event = keyboard_event_from_winit(&winit_event, self.modifiers);
        if winit_event.state == ElementState::Pressed
            && self.handle_intercepted_key_bindings(&keyboard_event, false)
        {
            return;
        }
        let Some(webview) = self.state.active_webview() else {
            return;
        };
        // Not for the modifiers themselves: letting go of ⌘ right after a
        // click would take back what the click asked for.
        if !matches!(
            keyboard_event.event.key,
            Key::Named(NamedKey::Meta | NamedKey::Control | NamedKey::Shift | NamedKey::Alt)
        ) {
            // Return on a focused link clicks it.
            let button = (keyboard_event.event.key == Key::Named(NamedKey::Enter))
                .then_some(MouseButton::Left);
            self.state
                .opens_behind
                .set(button.is_some_and(|button| opens_behind(button, self.modifiers)));
        }
        let id = self.send_key_to_page(&webview, keyboard_event.clone());
        self.state
            .pending_keyboard_events
            .borrow_mut()
            .insert(id, keyboard_event);
    }

    /// Whether a prompt or popup over the page takes the keys.
    pub(super) fn overlay_owns_keyboard(&self) -> bool {
        self.controls_open || egui::Popup::is_any_open(&self.egui_glow.egui_ctx)
    }

    /// Whether typing goes to the page rather than the chrome: nothing over
    /// the page takes the keys and no chrome field has focus.
    pub(super) fn keyboard_to_page(&self) -> bool {
        let chrome_has_focus = self
            .egui_glow
            .egui_ctx
            .memory(|memory| memory.focused().is_some());
        !self.overlay_owns_keyboard() && self.state.active_webview().is_some() && !chrome_has_focus
    }

    /// App shortcuts the page can never see or override.
    ///
    /// `to_chrome` says the key is on its way to the chrome rather than the
    /// page: a text field there may have focus, so the editing shortcuts
    /// (cut, copy, paste and the word and line movements) are left for it,
    /// and page zoom, which the page would otherwise answer first, is
    /// handled here.
    pub(super) fn handle_intercepted_key_bindings(
        &mut self,
        key_event: &servo::KeyboardEvent,
        to_chrome: bool,
    ) -> bool {
        let state = self.state.clone();
        // Escape always leaves page fullscreen, and the page cannot stop it.
        if state.page_fullscreen.get().is_some()
            && key_event.event.key == Key::Named(NamedKey::Escape)
            && key_event.event.modifiers.is_empty()
        {
            state.leave_page_fullscreen();
            return true;
        }
        let active_webview = state.active_webview();
        let modifiers = key_event.event.modifiers
            & (keyboard_types::Modifiers::META
                | keyboard_types::Modifiers::CONTROL
                | keyboard_types::Modifiers::ALT
                | keyboard_types::Modifiers::SHIFT);
        // A live page owns Tab until a browser control takes focus.
        if key_event.event.key == Key::Named(NamedKey::F6)
            && modifiers.is_empty()
            && !self.controls_open
            && !state.page_is_fullscreen()
            && !state.controls.borrow().login_offer_shown()
            && ui::focus_address_controls(&self.egui_glow.egui_ctx)
        {
            state.window.request_redraw();
            return true;
        }
        let character = match &key_event.event.key {
            Key::Character(text) if text.chars().count() == 1 => text.chars().next(),
            _ => None,
        };
        // ⌘⌥I as in Safari, Control-Shift-I as in Chrome and Firefox: the
        // DevTools switch and where to connect. By the key's place rather
        // than its character, which Option turns into another letter.
        let devtools_modifiers = if cfg!(target_os = "macos") {
            CMD_OR_CONTROL.union(keyboard_types::Modifiers::ALT)
        } else {
            CMD_OR_CONTROL_SHIFT
        };
        if modifiers == devtools_modifiers && key_event.event.code == keyboard_types::Code::KeyI {
            self.apply_action(UiAction::OpenSetting("settings-developer-tools"));
            return true;
        }
        // Quiet Mode: ⇧⌘R as Safari's Reader. Elsewhere Control-Shift-R is
        // a hard reload, so F9, as in Edge and Firefox.
        let quiet = if cfg!(target_os = "macos") {
            modifiers == CMD_OR_CONTROL_SHIFT && key_event.event.code == keyboard_types::Code::KeyR
        } else {
            modifiers.is_empty() && key_event.event.key == Key::Named(NamedKey::F9)
        };
        if quiet {
            self.apply_action(UiAction::ToggleQuiet);
            return true;
        }
        // Shift changes the character to a brace, so match the physical keys.
        #[cfg(target_os = "macos")]
        if modifiers == CMD_OR_CONTROL_SHIFT
            && let Some(next) = match key_event.event.code {
                keyboard_types::Code::BracketLeft => Some(false),
                keyboard_types::Code::BracketRight => Some(true),
                _ => None,
            }
        {
            let tab = state.browser.borrow().adjacent_tab(next);
            if let Some(tab) = tab {
                self.apply_action(UiAction::SelectTab(tab));
            }
            return true;
        }
        // ⌘1 to ⌘8 pick that tab of the Space, ⌘9 the last one.
        if modifiers == CMD_OR_CONTROL
            && let Some(n) = character.and_then(|c| c.to_digit(10))
            && n >= 1
        {
            let tab = state.browser.borrow().nth_tab(n as usize);
            if let Some(tab) = tab {
                self.apply_action(UiAction::SelectTab(tab));
            }
            return true;
        }
        // Page zoom while the chrome has the keys. Keys going to the page let
        // the page answer first, then fall back to the same zoom in
        // `AppState`. Without a page this is left to egui.
        if to_chrome
            && let Some(webview) = &active_webview
            && (modifiers == CMD_OR_CONTROL || modifiers == CMD_OR_CONTROL_SHIFT)
        {
            let step = match character {
                Some('=' | '+') => Some(crate::app::ZoomStep::In),
                Some('-' | '_') => Some(crate::app::ZoomStep::Out),
                Some('0') if modifiers == CMD_OR_CONTROL => Some(crate::app::ZoomStep::Reset),
                _ => None,
            };
            if let Some(step) = step {
                state.zoom_page(webview, step);
                state.window.request_redraw();
                return true;
            }
        }
        let mut handled = true;
        #[cfg_attr(
            not(any(target_os = "macos", target_os = "windows")),
            expect(unused_mut)
        )]
        let mut matcher = ShortcutMatcher::from_event(key_event.event.clone())
            .shortcut(CMD_OR_CONTROL_SHIFT, 'A', || {
                self.apply_action(UiAction::OpenCommand(ui::CommandMode::TabSearch));
            })
            .shortcut(CMD_OR_CONTROL_SHIFT, 'T', || {
                self.apply_action(UiAction::ReopenClosedTab);
            })
            .shortcut(CMD_OR_CONTROL_SHIFT, 'N', || {
                self.apply_action(UiAction::NewPrivateWorkspace);
            })
            .shortcut(CMD_OR_CONTROL, 'T', || {
                self.apply_action(UiAction::OpenCommand(ui::CommandMode::NewTab));
            })
            .shortcut(CMD_OR_CONTROL, 'W', || {
                let active_tab = state.browser.borrow().active_tab;
                if let Some(tab_id) = active_tab {
                    self.apply_action(UiAction::CloseTab(tab_id));
                }
            })
            .shortcut(CMD_OR_CONTROL, 'Q', || {
                // Handled here rather than by AppKit's Quit item (the macOS
                // menu passes the keystroke on): quitting has to go through
                // the event loop's exit so the engine is shut down properly
                // and gets to write its cookie jar out.
                state.quit_requested.set(true);
                state.window.request_redraw();
            })
            .shortcut(
                CMD_OR_CONTROL.union(keyboard_types::Modifiers::ALT),
                Key::Named(NamedKey::ArrowUp),
                || self.apply_gesture(gestures::GestureAction::PreviousWorkspace),
            )
            .shortcut(
                CMD_OR_CONTROL.union(keyboard_types::Modifiers::ALT),
                Key::Named(NamedKey::ArrowDown),
                || self.apply_gesture(gestures::GestureAction::NextWorkspace),
            )
            .shortcut(CMD_OR_CONTROL, ',', || {
                self.apply_action(UiAction::OpenSettings);
            })
            .shortcut(CMD_OR_CONTROL, 'R', || {
                // Advertised in two tooltips since the toolbar was written and
                // bound nowhere. It goes through the action rather than
                // straight to the webview so it does what the button does,
                // including on a trouble page, which has no webview and whose
                // reload means "try the site again".
                self.apply_action(UiAction::Reload);
            })
            .shortcut(CMD_OR_CONTROL, 'S', || {
                self.apply_action(UiAction::ToggleSidebar);
            })
            .shortcut(CMD_OR_CONTROL, 'L', || {
                self.apply_action(UiAction::OpenCommand(ui::CommandMode::CurrentTab));
            })
            .shortcut(CMD_OR_CONTROL_SHIFT, 'L', || {
                self.apply_action(UiAction::FillSavedLogin);
            })
            .shortcut(CMD_OR_CONTROL, 'F', || self.open_find())
            .shortcut(CMD_OR_CONTROL_SHIFT, 'G', || self.step_find(false))
            .shortcut(CMD_OR_CONTROL, 'G', || self.step_find(true))
            // ⌘\: Split View, the active tab beside the one last in front.
            .shortcut(CMD_OR_CONTROL, '\\', || {
                self.apply_action(UiAction::ToggleSplit);
            })
            .shortcut(CMD_OR_CONTROL, 'D', || {
                self.apply_action(UiAction::ToggleFavourite);
            })
            // ⌘Y as in Safari. Elsewhere Control-Y is redo, so history is
            // Control-H, as in Chrome and Firefox.
            .shortcut(
                CMD_OR_CONTROL,
                if cfg!(target_os = "macos") { 'Y' } else { 'H' },
                || self.apply_action(UiAction::OpenHistory),
            )
            .shortcut(
                keyboard_types::Modifiers::CONTROL,
                Key::Named(NamedKey::Tab),
                || {
                    let next = state.browser.borrow().adjacent_tab(true);
                    if let Some(tab) = next {
                        self.apply_action(UiAction::SelectTab(tab));
                    }
                },
            )
            .shortcut(
                keyboard_types::Modifiers::CONTROL.union(keyboard_types::Modifiers::SHIFT),
                Key::Named(NamedKey::Tab),
                || {
                    let previous = state.browser.borrow().adjacent_tab(false);
                    if let Some(tab) = previous {
                        self.apply_action(UiAction::SelectTab(tab));
                    }
                },
            );
        // ⌘[ and ⌘] are Safari's back and forward. Elsewhere Alt with the
        // arrows does the job.
        #[cfg(target_os = "macos")]
        {
            matcher = matcher
                .shortcut(CMD_OR_CONTROL, '[', || self.apply_action(UiAction::Back))
                .shortcut(CMD_OR_CONTROL, ']', || self.apply_action(UiAction::Forward))
                .shortcut(CMD_OR_CONTROL, '.', || {
                    self.apply_action(UiAction::StopLoading);
                });
        }
        // Alt+F4 closes the window, as everywhere on Windows. Handled here
        // rather than left to the system menu: a window with a system
        // backdrop goes without one, so Windows does not draw its own
        // caption buttons under Heion's.
        #[cfg(target_os = "windows")]
        {
            matcher = matcher.shortcut(
                keyboard_types::Modifiers::ALT,
                Key::Named(NamedKey::F4),
                || {
                    state.quit_requested.set(true);
                    state.window.request_redraw();
                },
            );
        }
        if to_chrome {
            matcher.otherwise(|| handled = false);
            return handled;
        }
        matcher
            .shortcut(CMD_OR_CONTROL, 'X', || {
                if let Some(webview) = &active_webview {
                    webview.notify_input_event(InputEvent::EditingAction(ClipboardAction::Cut));
                }
            })
            .shortcut(CMD_OR_CONTROL, 'C', || {
                if let Some(webview) = &active_webview {
                    webview.notify_input_event(InputEvent::EditingAction(ClipboardAction::Copy));
                }
            })
            .shortcut(CMD_OR_CONTROL, 'V', || {
                if let Some(webview) = &active_webview {
                    webview.notify_input_event(InputEvent::EditingAction(ClipboardAction::Paste));
                }
            })
            .shortcut(CMD_OR_ALT, Key::Named(NamedKey::ArrowLeft), || {
                if let Some(webview) = &active_webview
                    && webview.can_go_back()
                {
                    webview.go_back(1);
                }
            })
            .shortcut(CMD_OR_ALT, Key::Named(NamedKey::ArrowRight), || {
                if let Some(webview) = &active_webview
                    && webview.can_go_forward()
                {
                    webview.go_forward(1);
                }
            })
            .otherwise(|| handled = false);
        handled
    }
}

impl ApplicationHandler<WakerEvent> for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        let Self::Initial(waker) = self else {
            return;
        };
        // In place of the one winit put up when the application finished
        // launching, which is before this runs.
        #[cfg(target_os = "macos")]
        macos_menu::install(waker.0.clone());

        let attributes = Window::default_attributes()
            .with_title(heion_core::APP_NAME)
            .with_inner_size(
                shot::window_size().map_or(LogicalSize::new(1200.0, 800.0), |(w, h)| {
                    LogicalSize::new(w, h)
                }),
            )
            .with_min_inner_size(LogicalSize::new(600.0, 400.0))
            // Shown further down, once the AccessKit adapter exists — it
            // refuses to be created for a window that has already been made
            // visible, and aborts the process saying so. Waiting also means the
            // first frame anybody sees is already themed, rather than a flash
            // of default grey while the palette is resolved.
            .with_visible(false);
        #[cfg(target_os = "macos")]
        let attributes = {
            use winit::platform::macos::WindowAttributesExtMacOS;
            attributes
                .with_titlebar_transparent(true)
                .with_title_hidden(true)
                .with_fullsize_content_view(true)
                // surfman samples NSWindow.isOpaque() when it creates the
                // window surface and marks its CALayer accordingly, so this
                // must be set before WindowRenderingContext::new below. It is
                // the only lever that makes translucent chrome possible.
                .with_transparent(true)
        };
        // A Wayland client, or an X11 one where there is no Wayland. Either
        // way the window carries Heion's application id, which is how the
        // desktop matches it to its desktop file for the icon, the name and
        // the dock; and it has no title bar, because the sidebar runs to the
        // top of the window and draws the window's buttons itself — see
        // `window_buttons`.
        #[cfg(all(unix, not(target_os = "macos")))]
        let attributes = {
            use winit::platform::{
                wayland::WindowAttributesExtWayland, x11::WindowAttributesExtX11,
            };
            let attributes =
                WindowAttributesExtWayland::with_name(attributes, freedesktop::APP_ID, "heion");
            let attributes =
                WindowAttributesExtX11::with_name(attributes, freedesktop::APP_ID, "heion");
            use winit::platform::wayland::ActiveEventLoopExtWayland as _;
            attributes
                .with_decorations(false)
                .with_window_icon(linux_window_icon())
                // On Wayland the window rounds its own corners, as GNOME's
                // windows do, so the compositor has to honour its alpha. See
                // `round_window_corners`.
                .with_transparent(event_loop.is_wayland())
        };
        // No title bar on Windows either, for the same reason as on Linux:
        // the sidebar runs to the top, and Heion draws the caption buttons
        // (`window_buttons`). The undecorated shadow keeps the frame Windows
        // draws around every window. The icon is the exe's own, which
        // build.rs embeds as resource 1.
        #[cfg(target_os = "windows")]
        let attributes = {
            use winit::platform::windows::{IconExtWindows, WindowAttributesExtWindows};
            let icon = winit::window::Icon::from_resource(1, None).ok();
            windows_backdrop::window_attributes(
                attributes
                    .with_decorations(false)
                    .with_undecorated_shadow(true)
                    .with_window_icon(icon.clone())
                    .with_taskbar_icon(icon),
            )
        };
        let window = event_loop
            .create_window(attributes)
            .expect("Failed to create winit Window");
        // Windows 11 rounds a window's corners only when it has a title bar,
        // unless asked; the chrome's corner radius on Windows assumes it does.
        #[cfg(target_os = "windows")]
        {
            use winit::platform::windows::{CornerPreference, WindowExtWindows};
            window.set_corner_preference(CornerPreference::Round);
            if shot::window_size().is_none() {
                crate::work_area::fit_opening_window(&window);
            }
        }
        #[cfg(all(unix, not(target_os = "macos")))]
        let window_shadow = window_shadow::Shadow::new(&window);
        #[cfg(all(unix, not(target_os = "macos")))]
        {
            freedesktop::set_parent_window(&window);
            // Before the palette is resolved, so the first frame is already
            // in the desktop's light or dark and its accent.
            freedesktop::start(waker.0.clone());
            theme::set_system_accent(freedesktop::look().accent);
        }

        #[cfg(target_os = "macos")]
        vibrancy::configure_titlebar(&window);

        // Frosted-glass backdrop behind the (translucent) chrome.
        #[cfg(target_os = "macos")]
        let vibrancy = vibrancy::install(
            &window,
            objc2_app_kit::NSVisualEffectMaterial::UnderWindowBackground,
        );

        // Only true where the window was created transparent *and* a backdrop
        // was actually installed behind it. If the effect view failed to go in,
        // an erased corner would be a hole onto nothing.
        #[cfg(target_os = "macos")]
        let translucent_window = vibrancy.is_some();
        #[cfg(target_os = "macos")]
        let glass_overlays = overlay_glass::GlassOverlays::install(&window);
        // Mica behind the window, from Windows 11 22H2 unless HEION_MICA=0.
        #[cfg(target_os = "windows")]
        let translucent_window = windows_backdrop::install(&window);
        #[cfg(not(any(target_os = "macos", target_os = "windows")))]
        let translucent_window = false;

        let display_handle = event_loop
            .display_handle()
            .expect("Failed to get display handle");
        let window_handle = window.window_handle().expect("Failed to get window handle");
        #[cfg(target_os = "macos")]
        let refresh_driver = display_link::DisplayLink::for_window(&window);
        #[cfg(not(target_os = "macos"))]
        let refresh_driver: Option<Rc<dyn servo::RefreshDriver>> = None;
        let size = window.inner_size();
        let window_rendering_context = Rc::new(
            match refresh_driver {
                Some(driver) => WindowRenderingContext::new_with_refresh_driver(
                    display_handle,
                    window_handle,
                    size,
                    driver,
                ),
                None => WindowRenderingContext::new(display_handle, window_handle, size),
            }
            .expect("Could not create RenderingContext for window"),
        );
        window_rendering_context
            .make_current()
            .expect("Could not make window rendering context current");
        // With a context current, the driver will finally say who it is. The
        // about page reads this; nothing else should need it.
        gpu::record(&window_rendering_context.glow_gl_api());
        // Insurance: surfman samples the window's opacity when it builds its
        // layer, so make sure that layer really is compositing with alpha.
        #[cfg(target_os = "macos")]
        vibrancy::force_layer_transparent(&window);

        // egui paints with the same surfman-created GL context — no second context.
        let mut egui_glow = EguiGlow::new(
            event_loop,
            window_rendering_context.glow_gl_api(),
            None,
            None,
            // Dithering. The chrome's glow strip ramps across 280 points with
            // only about twenty 8-bit steps in it, which is one step every
            // dozen pixels or so — visible banding, and this is the mechanism
            // egui ships to break it up.
            true,
        );

        // The platform accessibility adapter. `EguiGlow::new` builds the
        // `egui_winit::State` but never calls this, so without it egui composes
        // an AccessKit tree every pass and has nobody to hand it to. Requests
        // from the client arrive back through the same proxy the engine's waker
        // uses -- see `WakerEvent`.
        egui_glow
            .egui_winit
            .init_accesskit(event_loop, &window, waker.0.clone());

        // egui hands the delay to a callback and nothing else, so this is the
        // only place it can be caught.
        let repaint_at = RepaintAt::default();
        {
            let slot = repaint_at.clone();
            let ui_thread = std::thread::current().id();
            let proxy = waker.0.clone();
            egui_glow
                .egui_ctx
                .set_request_repaint_callback(move |info| {
                    // In-pass requests are collected at present. A worker can
                    // finish after that point, while winit is already asleep.
                    if info.delay.is_zero() && std::thread::current().id() != ui_thread {
                        let _ = proxy.send_event(WakerEvent::UiReady);
                    } else {
                        slot.request(info.delay);
                    }
                });
        }

        let settings = settings::load();
        l10n::select(&settings.language);
        downloads::set_folder(settings.downloads_folder.clone());
        let system_dark = system_is_dark(&window);
        #[cfg(target_os = "macos")]
        let reduce_motion = vibrancy::accessibility_preferences().1;
        #[cfg(target_os = "windows")]
        let reduce_motion = windows_backdrop::reduced_motion();
        #[cfg(all(unix, not(target_os = "macos")))]
        let reduce_motion = freedesktop::look().reduce_motion;
        theme::apply(
            &egui_glow.egui_ctx,
            &theme::resolve(
                settings.theme,
                system_dark,
                settings.accent,
                &effective_appearance(settings.appearance, reduce_motion),
            ),
        );
        install_fonts(&egui_glow.egui_ctx);

        // Webviews render into this FBO, blitted under the chrome each frame.
        let rendering_context =
            Rc::new(window_rendering_context.offscreen_context(window.inner_size()));

        // Without a storage directory Servo keeps the cookie jar, the auth
        // cache, the HSTS list and site storage in a temporary folder that is
        // gone on the next launch, so every launch would start logged out of
        // everything.
        let mut opts = servo::Opts::default();
        if let Some(dir) = settings::data_dir() {
            let _ = std::fs::create_dir_all(&dir);
            opts.storage_directory = Some(dir);
        }
        if let Some(dir) = settings::cache_dir() {
            let _ = std::fs::create_dir_all(&dir);
            opts.cache_directory = Some(dir);
        }
        // The colour the engine clears to, and the root default background, so
        // a page that has not painted yet shows the chrome rather than white.
        // Every navigation used to flash white first, which in a dark theme is
        // the most visible thing the browser does. A page with a background of
        // its own still wins: this is only the default underneath.
        let start = theme::resolve(
            settings.theme,
            system_dark,
            settings.accent,
            &settings.appearance,
        );
        let shell_background = {
            let bg = start.bg;
            let channel = |v: u8| f64::from(v) / 255.0;
            [
                channel(bg.r()),
                channel(bg.g()),
                channel(bg.b()),
                channel(bg.a()),
            ]
        };
        let mut preferences = servo::Preferences {
            dom_webgpu_wgpu_backend: gpu::webgpu_backend().to_owned(),
            shell_background_color_rgba: shell_background,
            // Pages describe themselves to VoiceOver through AccessKit. The
            // tree is only built for a tab while something is listening.
            accessibility_enabled: true,

            // Follow Servo's experimental web platform defaults and enable
            // the additional web interfaces implemented behind preferences.
            dom_adoptedstylesheet_enabled: true,
            dom_allow_preloading_module_descendants: true,
            dom_async_clipboard_enabled: true,
            dom_composition_event_enabled: true,
            dom_entries_api_enabled: true,
            dom_exec_command_enabled: true,
            dom_fontface_enabled: true,
            dom_geolocation_enabled: true,
            dom_indexeddb_enabled: true,
            dom_intersection_observer_enabled: true,
            dom_navigator_protocol_handlers_enabled: true,
            dom_notification_enabled: true,
            dom_offscreen_canvas_enabled: true,
            dom_permissions_enabled: true,
            dom_sanitizer_enabled: true,
            dom_serviceworker_enabled: true,
            dom_storage_manager_api_enabled: true,
            dom_visual_viewport_enabled: true,
            dom_wakelock_enabled: true,
            dom_web_animations_enabled: true,
            dom_webgl2_enabled: true,
            dom_webgpu_enabled: true,
            dom_webxr_layers_enabled: true,
            dom_worklet_enabled: true,
            container_timing_enabled: true,
            largest_contentful_paint_enabled: true,
            layout_css_aspect_ratio_enabled: true,
            layout_css_backdrop_filter_enabled: true,
            layout_css_background_clip_text_enabled: true,
            layout_css_columns_enabled: true,
            layout_css_container_queries_enabled: true,
            layout_css_ellipse_corners_enabled: true,
            layout_css_font_variations_enabled: true,
            layout_css_has_selector_enabled: true,
            layout_css_masking_enabled: true,
            layout_css_svg_properties_enabled: true,
            layout_css_webkit_text_fill_color_enabled: true,
            layout_css_writing_mode_enabled: true,
            mathml_core_enabled: true,

            // Only the media backend supports permission-gated capture.
            dom_media_devices_enabled: cfg!(all(servo_capture, feature = "media")),
            #[cfg(feature = "media")]
            dom_webrtc_enabled: true,
            #[cfg(feature = "media")]
            dom_webrtc_transceiver_enabled: true,
            #[cfg(feature = "media-source")]
            dom_media_source_enabled: true,
            ..Default::default()
        };
        // Servo's own user agent, before Settings' replaces it: what a site
        // set to Servo is told.
        let site_compat = crate::site_compat::SiteCompat::load(preferences.user_agent.clone());
        preferences.user_agent_site_overrides = site_compat.preference();
        if settings.user_agent_compat {
            preferences.user_agent = COMPAT_USER_AGENT.to_owned();
        }
        if settings.developer_tools {
            preferences.devtools_server_enabled = true;
            preferences.devtools_server_listen_address = crate::devtools::ADDRESS.to_owned();
        }
        let developer_tools = settings.developer_tools;
        let servo = ServoBuilder::default()
            .opts(opts)
            .preferences(preferences)
            .event_loop_waker(Box::new(waker.clone()))
            .build();
        servo.setup_logging();

        let asked_for = std::env::args()
            .nth(1)
            .map(|arg| ui::normalize_url(&arg, settings.search_engine))
            .and_then(|arg| Url::parse(&arg).ok());
        // A heion:// address on the command line names one of Heion's own
        // pages, which the engine cannot load — handing it one produced a tab
        // that sat there empty. The window opens on the homepage and the
        // internal page is put in front of it once there is a browser to put
        // it in.
        let internal = asked_for
            .as_ref()
            .filter(|url| crate::state::is_internal_scheme(url.scheme()))
            .cloned();
        let explicit_url = asked_for.is_some();
        let start_url = asked_for
            .filter(|url| !crate::state::is_internal_scheme(url.scheme()))
            .or_else(|| Url::parse(&settings.homepage).ok())
            .unwrap_or_else(|| Url::parse("https://servo.org").expect("valid default URL"));

        let resolved_dark = start.dark;
        let state = Rc::new(AppState {
            web_compatibility: AppState::web_compatibility(&servo),
            servo,
            window_rendering_context,
            rendering_context,
            page_frame_ready: Cell::new(false),
            browser: RefCell::new(BrowserState::restore(
                start_url.as_str(),
                &settings.first_space,
                explicit_url,
            )),
            pending_popups: RefCell::new(Vec::new()),
            opens_behind: Cell::new(false),
            pending_closes: RefCell::new(Vec::new()),
            pending_keyboard_events: RefCell::new(HashMap::new()),
            dark_theme: Cell::new(resolved_dark),
            favicons_dirty: RefCell::default(),
            custom_cursors: RefCell::default(),
            quit_requested: Cell::new(false),
            controls: RefCell::new(controls::Controls::default()),
            library: RefCell::new(library::Library::load()),
            vault: RefCell::new(passwords::Vault::load()),
            blocking: RefCell::new(crate::blocking::Blocker::load()),
            extensions: RefCell::new(crate::extensions::Extensions::load()),
            site_permissions: RefCell::new(crate::site_permissions::SitePermissions::load()),
            site_zoom: RefCell::new(crate::site_zoom::SiteZoom::load()),
            protocol_handlers: RefCell::new(crate::protocol_handlers::ProtocolHandlers::load()),
            site_compat: RefCell::new(site_compat),
            visible_input_method: Cell::new(None),
            content_origin: Cell::new((0.0, 0.0)),
            status_text: RefCell::new(None),
            toasts: RefCell::new(crate::notifications::Toasts::default()),
            devtools: crate::devtools::Devtools::default(),
            quiet: RefCell::new(std::collections::HashSet::new()),
            developer_tools,
            profiles: RefCell::new(crate::profiles::Shown::load()),
            last_window_title: RefCell::new(None),
            page_fullscreen: Cell::new(None),
            accessibility_active: Cell::new(false),
            pending_accesskit_updates: RefCell::new(Vec::new()),
            #[cfg(target_os = "macos")]
            location: macos_location::Location::new().map(Rc::new),
            window,
        });
        state
            .servo
            .set_delegate(Rc::new(crate::devtools::Delegate(Rc::downgrade(&state))));

        // The (transparent) titlebar material must follow the app theme, or a
        // light app under a dark system keeps a dark band across the top.
        sync_window_theme(&state.window, settings.theme);

        let (initial_tab, initial_url) = {
            let browser = state.browser.borrow();
            let tab = browser.active_tab().expect("initial tab exists");
            let url = Url::parse(&tab.url).unwrap_or(start_url);
            (tab.id, url)
        };
        state.open_tab(initial_tab, initial_url);
        // Links and files that started Heion open beside the restored tabs.
        #[cfg(target_os = "macos")]
        for url in macos_open::take() {
            state.open_new_tab(url);
        }

        // Everything is in place: the GL context, the accessibility adapter, the
        // theme and the first tab. Now it can be looked at.
        state.window.set_visible(true);

        let applied_theme = (
            settings.theme,
            settings.accent,
            system_dark,
            settings.appearance.translucency,
        );
        let applied_appearance = settings.appearance;
        #[cfg(any(target_os = "macos", target_os = "linux", target_os = "windows"))]
        let updater = updates::Updater::install(waker.0.clone());
        // After the updater, whose notification delegate it passes on to.
        #[cfg(any(target_os = "macos", target_os = "windows"))]
        system_notifications::install(waker.0.clone());
        #[cfg(any(target_os = "macos", target_os = "linux", target_os = "windows"))]
        let update_snapshot = updater
            .as_ref()
            .map(updates::Updater::snapshot)
            .unwrap_or_default();
        #[cfg(not(any(target_os = "macos", target_os = "linux", target_os = "windows")))]
        let update_snapshot = updates::Snapshot::default();
        #[cfg_attr(
            not(all(target_os = "macos", target_arch = "aarch64")),
            expect(unused_mut)
        )]
        let mut wallpaper = pictures::State::open(&waker.0);
        #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
        {
            wallpaper.can_generate = macos_sheet::wallpaper_available();
        }
        *self = Self::Running(RunningApp {
            state,
            egui_glow,
            settings,
            system_dark,
            #[cfg(target_os = "macos")]
            _appearance_observer: macos_appearance::AppearanceObserver::install(waker.0.clone()),
            #[cfg(any(target_os = "macos", target_os = "linux", target_os = "windows"))]
            updater,
            update_snapshot,
            favicons: HashMap::new(),
            saved_favicons: favicons::Store::default(),
            wallpaper,
            photo_for: None,
            photo_refresh: widget_photo::Refresh::default(),
            #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
            widget_composer: widget_composer::Composer::default(),
            settings_open: false,
            modifiers: ModifiersState::default(),
            page_modifiers: keyboard_types::Modifiers::empty(),
            cursor: None,
            hovered_webview: None,
            content_rect_points: egui::Rect::ZERO,
            window_drag_band: 0.0,
            sidebar_overlay: None,
            login_offer_rect: None,
            sidebar_bounds: None,
            page_rect_points: egui::Rect::ZERO,
            controls_open: false,
            swipe: gestures::Recognizer::default(),
            pull_refresh: None,
            find: find::Find::default(),
            pointer_owner: PointerOwner::Free,
            library_saved_at: std::time::Instant::now(),
            pending_repaint_at: None,
            launched_at: std::time::Instant::now(),
            tabs_checked_at: std::time::Instant::now(),
            repaint_at,
            animation_waker: waker.clone(),
            animation_pending: false,
            painted_webview: None,
            tab_previews: Default::default(),
            split_other: None,
            split_painted: None,
            #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
            quiet_summarizing: None,
            composition: None,
            controls_hover_rect: None,
            #[cfg(not(target_os = "macos"))]
            controls_opacity: Cell::new(1.0),
            #[cfg(all(unix, not(target_os = "macos")))]
            window_shadow,
            #[cfg(not(target_os = "macos"))]
            resize_edge: None,
            #[cfg(target_os = "windows")]
            title_press: None,
            #[cfg(target_os = "windows")]
            frame_cost: std::time::Duration::ZERO,
            applied_theme,
            applied_appearance,
            reduce_motion,
            shot: shot::Shot::from_env(),
            space_colour: theme::workspace_color(0),
            theme_fade: None,
            memory_footprint: None,
            downloads: downloads::DownloadManager::load(),
            page_backdrop: Arc::new(std::sync::Mutex::new(backdrop::PageBackdrop::default())),
            page_backdrop_texture: None,
            frosted_for: None,
            // No blur: this one is a picture of the page, not a frost of it.
            crossing_copier: backdrop::PageBackdrop::at(transition::COPY, 0.0),
            crossing: None,
            crossing_wanted: None,
            draining: false,
            corner_eraser: Arc::new(Mutex::new(backdrop::Eraser::default())),
            translucent_window,
            #[cfg(target_os = "macos")]
            _vibrancy: vibrancy,
            #[cfg(target_os = "macos")]
            glass_overlays,
        });

        if let (Self::Running(app), Some(url)) = (&mut *self, internal) {
            app.apply_action(UiAction::Navigate(url.to_string()));
        }
    }

    fn new_events(&mut self, _event_loop: &ActiveEventLoop, cause: winit::event::StartCause) {
        if let Self::Running(app) = self
            && matches!(cause, winit::event::StartCause::ResumeTimeReached { .. })
        {
            app.pending_repaint_at = None;
            app.state.window.request_redraw();
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        if let Self::Running(app) = self {
            #[cfg(target_os = "windows")]
            if window_drag::settle(&app.state.window) {
                // Whatever stood still while the window moved goes on.
                app.state.window.request_redraw();
            }
            app.state.make_pending_cursor(event_loop);
            match app.pending_repaint_at {
                Some(deadline) => {
                    event_loop
                        .set_control_flow(winit::event_loop::ControlFlow::WaitUntil(deadline));
                },
                None => event_loop.set_control_flow(winit::event_loop::ControlFlow::Wait),
            }
        }
    }

    fn user_event(&mut self, _event_loop: &ActiveEventLoop, event: WakerEvent) {
        let Self::Running(app) = self else {
            return;
        };
        match event {
            WakerEvent::Engine => {
                app.state.servo.spin_event_loop();
                app.check_login_field();
            },
            #[cfg(all(unix, not(target_os = "macos")))]
            WakerEvent::Desktop(event) => {
                if freedesktop::handle(event) {
                    app.desktop_look_changed();
                }
            },
            #[cfg(feature = "engine-downloads")]
            WakerEvent::Download(event) => {
                app.downloads.apply_event(event);
                app.state.window.request_redraw();
            },
            WakerEvent::PullRefreshChecked { stroke, at_top } => {
                app.resolve_pull_refresh(stroke, at_top);
            },
            WakerEvent::QuietAnswered { webview, outcome } => {
                app.resolve_quiet(webview, outcome);
            },
            WakerEvent::LoginFieldChecked { control, field } => {
                app.state
                    .controls
                    .borrow_mut()
                    .login_field_checked(control, field);
                app.state.window.request_redraw();
            },
            WakerEvent::FormLoginChecked {
                webview,
                asks_again,
            } => {
                app.state
                    .controls
                    .borrow_mut()
                    .form_login_checked(webview, asks_again);
                app.state.window.request_redraw();
            },
            #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
            WakerEvent::QuietText { webview, text } => app.summarize_quiet(webview, text),
            #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
            WakerEvent::QuietSummary { webview, points } => app.show_quiet_summary(webview, points),
            WakerEvent::FindResult { ticket, found } => {
                app.resolve_find(ticket, found);
            },
            #[cfg(target_os = "macos")]
            WakerEvent::Menu(command) => app.menu_command(command),
            #[cfg(target_os = "macos")]
            WakerEvent::OpenedFromSystem => {
                for url in macos_open::take() {
                    app.state.open_new_tab(url);
                }
                app.state.window.set_minimized(false);
                app.state.window.focus_window();
            },
            #[cfg(target_os = "macos")]
            WakerEvent::SystemAppearanceChanged => {
                app.update_system_theme(system_is_dark(&app.state.window));
                app.state.servo.spin_event_loop();
            },
            WakerEvent::NotificationActivated(tab) => {
                app.state.show_notified_tab(tab);
                app.state.window.set_minimized(false);
                app.state.window.focus_window();
            },
            #[cfg(any(target_os = "macos", target_os = "linux", target_os = "windows"))]
            WakerEvent::UpdaterChanged => {
                if let Some(updater) = &app.updater {
                    let snapshot = updater.snapshot();
                    if !snapshot.notice_version.is_empty() {
                        app.state.toasts.borrow_mut().raise_update(
                            l10n::text("updates-notification-title").into(),
                            l10n::message(
                                "updates-notification-body",
                                [("version", snapshot.notice_version.as_str().into())],
                            ),
                            std::time::Instant::now(),
                        );
                    }
                    let open_updates = snapshot.open_updates;
                    app.update_snapshot = snapshot;
                    if open_updates {
                        app.apply_action(ui::UiAction::OpenUpdates);
                    }
                    app.state.window.request_redraw();
                }
            },
            WakerEvent::WallpaperLoaded(result) => {
                if app.wallpaper.loaded(&app.egui_glow.egui_ctx, result) {
                    app.settings.new_tab_background = settings::NewTabBackground::CustomImage;
                    app.settings.save();
                }
                app.state.window.request_redraw();
            },
            #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
            WakerEvent::ProfilePhotoGenerated(result) => {
                if let (Ok(Some(bytes)), Some(id)) = (result, app.photo_for.take())
                    && let Err(error) = profiles::set_photo(&id, &bytes)
                {
                    log::warn!("could not keep the profile photo: {error}");
                }
                app.state.window.request_redraw();
            },
            #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
            WakerEvent::WallpaperGenerated(result) => {
                app.wallpaper.busy = false;
                match result {
                    Ok(Some(bytes)) => app.wallpaper.load(
                        pictures::Input::Generated(bytes),
                        None,
                        app.animation_waker.0.clone(),
                    ),
                    Ok(None) => {},
                    Err(error) => app.wallpaper.error = Some(error),
                }
                app.state.window.request_redraw();
            },
            WakerEvent::ExtensionFetched(result) => {
                let result = result.and_then(|entry| app.state.extensions.borrow_mut().add(*entry));
                let mut browser = app.state.browser.borrow_mut();
                browser.extension_installing = false;
                browser.extension_error = result.err();
                app.state.window.request_redraw();
            },
            WakerEvent::FilePicked(picked, path) => {
                if let Some(path) = path {
                    app.file_picked(picked, path);
                }
                app.state.window.request_redraw();
            },
            WakerEvent::WidgetPhotosRefreshed(updates) => {
                if app
                    .photo_refresh
                    .finish(&mut app.settings.new_tab_custom_widgets, updates)
                {
                    app.settings.save();
                }
                app.state.window.request_redraw();
            },
            #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
            WakerEvent::CustomWidgetGenerated { ticket, result } => {
                let composer = &mut app.widget_composer;
                if composer.tab.is_some() && composer.ticket == ticket {
                    let preview = result
                        .ok()
                        .flatten()
                        .as_deref()
                        .and_then(newtab_custom::Preview::decode);
                    if preview
                        .as_ref()
                        .is_some_and(newtab_custom::Preview::has_photos)
                    {
                        let mut preview = preview.expect("draft with photo");
                        let proxy = app.animation_waker.0.clone();
                        let used = widget_photo::shown_pages(&app.settings.new_tab_custom_widgets);
                        composer.loading_photo = std::thread::Builder::new()
                            .name("widget-photo".into())
                            .spawn(move || {
                                let result = preview
                                    .resolve_photos(used)
                                    .map(|()| preview)
                                    .map_err(|_| ());
                                let _ = proxy
                                    .send_event(WakerEvent::WidgetPhotosLoaded { ticket, result });
                            })
                            .is_ok();
                        composer.generation = composer.loading_photo;
                        composer.issue =
                            (!composer.loading_photo).then_some("newtab-widget-photo-failed");
                    } else {
                        composer.generation = false;
                        composer.issue = preview
                            .is_none()
                            .then_some("newtab-widget-generation-failed");
                        composer.preview = preview;
                    }
                    app.state.window.request_redraw();
                }
            },
            #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
            WakerEvent::WidgetPhotosLoaded { ticket, result } => {
                let composer = &mut app.widget_composer;
                if composer.tab.is_some() && composer.ticket == ticket {
                    composer.generation = false;
                    composer.loading_photo = false;
                    composer.issue = result.is_err().then_some("newtab-widget-photo-failed");
                    composer.preview = result.ok();
                    app.state.window.request_redraw();
                }
            },
            #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
            WakerEvent::WidgetTranscript { ticket, text, done } => {
                use widget_composer::Dictation;
                let composer = &mut app.widget_composer;
                if composer.tab.is_some()
                    && composer.ticket == ticket
                    && composer.dictation.is_some()
                {
                    match text {
                        Ok(Some(text)) if !text.is_empty() => {
                            composer.prompt = text;
                            composer.preview = None;
                        },
                        Ok(_) if !done && composer.dictation == Some(Dictation::Starting) => {
                            composer.dictation = Some(Dictation::Listening);
                        },
                        Err(issue) => composer.issue = Some(issue),
                        _ => {},
                    }
                    if done {
                        composer.dictation = None;
                        composer.focus_prompt = true;
                    }
                    app.state.window.request_redraw();
                }
            },
            WakerEvent::UiReady => app.state.window.request_redraw(),
            WakerEvent::AnimationFrame => {
                app.animation_pending = false;
                // The system moves the window between frames, so one that
                // takes long to draw would have it trail the pointer. The end
                // of the move asks for the next.
                #[cfg(target_os = "windows")]
                if window_drag::is_moving() && app.frame_cost > window_drag::SLOW_FRAME {
                    return;
                }
                app.state.window.request_redraw();
            },
            WakerEvent::Accessibility(event) => {
                use egui_winit::accesskit_winit::WindowEvent as AccessEvent;
                match event.window_event {
                    // The client has just attached and has no tree yet. egui
                    // only builds one as part of a pass, so the answer to both
                    // of these is to run one.
                    AccessEvent::InitialTreeRequested => {
                        app.state.accessibility_active.set(true);
                        app.state.window.request_redraw();
                    },
                    // A request for something in a page goes to the engine,
                    // which knows which document holds that tree.
                    AccessEvent::ActionRequested(request)
                        if request.target_tree != egui::accesskit::TreeId::ROOT =>
                    {
                        app.state.servo.forward_accessibility_action(request);
                    },
                    AccessEvent::ActionRequested(request) => {
                        app.egui_glow
                            .egui_winit
                            .on_accesskit_action_request(request);
                        app.state.window.request_redraw();
                    },
                    AccessEvent::AccessibilityDeactivated => {
                        app.state.accessibility_active.set(false);
                        app.state.sync_accessibility();
                        app.state.pending_accesskit_updates.borrow_mut().clear();
                    },
                }
            },
        }
    }

    fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        _window_id: winit::window::WindowId,
        event: WindowEvent,
    ) {
        let Self::Running(app) = self else {
            return;
        };
        app.handle_window_event(event_loop, event);
        app.state.servo.spin_event_loop();
        if app.state.quit_requested.get() {
            event_loop.exit();
        }
    }

    fn exiting(&mut self, _event_loop: &ActiveEventLoop) {
        if let Self::Running(app) = self {
            app.downloads.save_on_quit();
            app.state.shutdown();
        }
        // Tear the running app down here rather than when `main` drops it.
        // `run_app` consumes the event loop, so by the time it returns winit
        // has closed its display connection, and egui-winit's Wayland
        // clipboard — which only borrows that connection — then destroys its
        // objects on a freed `wl_display` and the process dies with SIGSEGV
        // on every quit. The engine and the GL state go the same way, while
        // the window they were made for still exists.
        *self = Self::Exited;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_link_opened_for_later_stays_behind_unless_shift_is_held() {
        let new_tab = if cfg!(target_os = "macos") {
            ModifiersState::SUPER
        } else {
            ModifiersState::CONTROL
        };
        let none = ModifiersState::empty();
        assert!(!opens_behind(MouseButton::Left, none));
        assert!(opens_behind(MouseButton::Left, new_tab));
        assert!(!opens_behind(
            MouseButton::Left,
            new_tab | ModifiersState::SHIFT
        ));
        assert!(opens_behind(MouseButton::Middle, none));
        assert!(!opens_behind(MouseButton::Middle, ModifiersState::SHIFT));
        assert!(opens_behind(MouseButton::Right, none));
    }

    #[test]
    fn the_engine_is_told_of_a_modifier_released_out_of_its_sight() {
        use keyboard_types::{KeyState, Modifiers};

        // ⌘ goes down in the page, and up in another app.
        let down = keys_to_match(Modifiers::empty(), Modifiers::META);
        assert_eq!(down.len(), 1);
        let believed = held_after(&down[0].event);
        assert_eq!(believed, Modifiers::META);
        let up = keys_to_match(believed, Modifiers::empty());
        assert_eq!(up.len(), 1);
        assert_eq!(up[0].event.state, KeyState::Up);
        assert_eq!(up[0].event.key, Key::Named(NamedKey::Meta));
        assert_eq!(held_after(&up[0].event), Modifiers::empty());

        // Two at once end up right as well, and nothing is sent when the
        // engine already knows.
        let both = Modifiers::META | Modifiers::SHIFT;
        let events = keys_to_match(Modifiers::CONTROL, both);
        assert_eq!(events.len(), 3);
        assert_eq!(held_after(&events[2].event), both);
        assert!(keys_to_match(both, both).is_empty());
    }
}
