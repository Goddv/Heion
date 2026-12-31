//! The sidebar: its width, body, spine and peek.

use super::*;

mod resize;
pub(crate) use resize::{
    STEP as RESIZE_STEP, draw_axis_grip, reset_sidebar_width, resize_axis_delta,
};

/// Snap a rect in points to the physical pixel grid, so shapes drawn in
/// points and the GL blit (computed in pixels) agree exactly.
/// Width of the sidebar, in points.
pub const SIDEBAR_DEFAULT_WIDTH: f32 = 248.0;
pub(super) const SIDEBAR_MIN_WIDTH: f32 = 200.0;
pub(super) const SIDEBAR_MAX_WIDTH: f32 = 380.0;
pub(super) const SIDEBAR_MARGIN: Margin = Margin {
    left: 12,
    right: 10,
    top: 8,
    bottom: 8,
};

/// The gap between the nav row and the address pill under it.
pub(super) const NAV_ROW_GAP: f32 = 10.0;
pub(super) const NAV_ROW_HEIGHT: f32 = 26.0;

/// How long the reload button takes to become a stop button, or to turn back.
const RELOAD_SWAP: f32 = 0.3;

/// Whether the button shows Stop, `swap` of the way from Reload to Stop, and
/// what a click on it does.
///
/// Nothing, until the swap is over: the second half of a double click on
/// Reload is not a Stop, and a Stop aimed at a page that has just finished
/// does not load it again. Waiting until halfway to change the icon also
/// keeps a page that loads at once from flashing it.
fn reload_button(swap: f32) -> (bool, Option<UiAction>) {
    let action = if swap <= 0.0 {
        Some(UiAction::Reload)
    } else if swap >= 1.0 {
        Some(UiAction::StopLoading)
    } else {
        None
    };
    (swap >= 0.5, action)
}

/// A button of the nav row whose tooltip also names its `keys`, given for the
/// Mac and for everywhere else.
fn nav_button(
    ui: &mut Ui,
    palette: &Palette,
    (icon, size): (Icon, f32),
    enabled: bool,
    label: &str,
    (mac, elsewhere): (&str, &str),
) -> egui::Response {
    let keys = if cfg!(target_os = "macos") {
        mac
    } else {
        elsewhere
    };
    let response = icons::icon_button(ui, icon, size, palette, enabled);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, label));
    crate::overlay_glass::tooltip(response, palette, format!("{label}  {keys}"))
}

/// While the sidebar is narrowing out of existence its width belongs to the
/// animation rather than to the reader, so it is a different panel with a
/// different id.
///
/// The alternative is letting the morph write its own intermediate widths into
/// the real panel's stored state, which ends with a reader who set the sidebar
/// to 320 getting 200 back the next time they open it.
pub(super) const SIDEBAR_MORPH_ID: &str = "heion_sidebar_morph";

/// The sidebar while the window is too narrow for the width it was given.
/// Its own panel, like the morph, so the width the reader chose is not
/// overwritten by the one the window allows.
pub(super) const SIDEBAR_CAPPED_ID: &str = "heion_sidebar_capped";

/// The widest the sidebar may be in this window: about a third of it, never
/// less than the narrowest sidebar there is.
pub(super) fn sidebar_cap(ctx: &egui::Context) -> f32 {
    (ctx.content_rect().width() * 0.34)
        .clamp(SIDEBAR_MIN_WIDTH, SIDEBAR_MAX_WIDTH)
        .round_ui()
}

/// The sidebar panel.
///
/// When `floating` it reserves its space and paints nothing: its contents
/// belong above the page, and the caller draws them there once the page is
/// down. Returns the rect they go in.
pub(super) fn draw_sidebar(
    root: &mut Ui,
    chrome: &mut ChromeContext,
    actions: &mut Vec<UiAction>,
    reveal: f32,
    floating: bool,
    toolbar: bool,
) -> Option<Rect> {
    let stored = chrome
        .settings
        .sidebar_width
        .clamp(SIDEBAR_MIN_WIDTH, SIDEBAR_MAX_WIDTH)
        .round_ui();
    let settled = reveal >= 1.0;
    // A narrow window gives the sidebar less, so the page keeps most of it.
    // The reader's own width is kept for when the window is wide again.
    let cap = sidebar_cap(root.ctx());
    let capped = stored > cap;
    let shown = stored.min(cap);
    // The panel and its sliding contents share an edge on egui's layout grid.
    let visible_width = (shown * reveal.clamp(0.0, 1.0)).round_ui();
    let mut reserved = None;
    let panel = if settled && capped {
        Panel::left(SIDEBAR_CAPPED_ID)
            .resizable(false)
            .exact_size(shown)
    } else if settled {
        resize::panel(root, stored, cap)
    } else {
        Panel::left(SIDEBAR_MORPH_ID)
            .resizable(false)
            .exact_size(visible_width)
    };
    // egui paints its hover/drag stroke even with the idle separator off.
    // Mask only that parent style. The panel keeps its cursor, drag and AX handle.
    let style = root.style().clone();
    if settled {
        let widgets = &mut root.style_mut().visuals.widgets;
        widgets.hovered.fg_stroke = Stroke::NONE;
        widgets.active.fg_stroke = Stroke::NONE;
    }
    panel
        // The window chrome or AppKit paints the background beneath the panel.
        .frame(Frame::NONE.inner_margin(SIDEBAR_MARGIN))
        .show_separator_line(false)
        .show(root, |ui| {
            ui.set_style(style.clone());
            // Fill the width the panel was given.
            //
            // egui stores a panel's remembered width from the rect its
            // *contents* used, floored at the size range's minimum — not from
            // the width the panel was laid out at. Nothing in the sidebar
            // stretches, so every second frame it remembered 200 rather than
            // the 248 it had just been drawn at, wrote that back to the
            // settings, and the next launch opened at 200 again. The default
            // width had not been reachable since the panel was written, and
            // dragging the sidebar wider snapped it back on release.
            ui.set_min_width(ui.available_width());
            if floating {
                // Space only. What goes in it is painted above the page.
                reserved = Some(Rect::from_min_max(
                    ui.max_rect().min
                        - vec2(
                            f32::from(SIDEBAR_MARGIN.left),
                            f32::from(SIDEBAR_MARGIN.top),
                        ),
                    ui.max_rect().max
                        + vec2(
                            f32::from(SIDEBAR_MARGIN.right),
                            f32::from(SIDEBAR_MARGIN.bottom),
                        ),
                ));
                return;
            }
            if settled {
                if chrome.uses_native_sidebar() {
                    let bounds = ui.ctx().content_rect();
                    chrome.native_glass.sidebar = Some(Rect::from_min_max(
                        bounds.min,
                        pos2(
                            (ui.max_rect().right() + f32::from(SIDEBAR_MARGIN.right))
                                .min(bounds.right()),
                            bounds.bottom(),
                        ),
                    ));
                }
                if let Some(rect) = chrome.native_glass.sidebar {
                    // A translucent New Tab in Frosted mode already shares
                    // AppKit's backing with the native frosted sidebar.
                    let glass = crate::overlay_glass::Surface::begin_if(
                        ui,
                        !chrome.native_glass.new_tab_backdrop
                            || chrome.native_glass.window_backdrop,
                    );
                    chrome.native_glass.sidebar_captured = glass.is_native();
                    sidebar_body(ui, chrome, actions, glass.is_native(), toolbar);
                    // AppKit already supplies one backdrop for the entire window,
                    // including the fallback when Liquid Glass is unavailable.
                    glass.finish(ui, rect, crate::overlay_glass::Role::DockedSidebar);
                } else {
                    sidebar_body(ui, chrome, actions, false, toolbar);
                }
                return;
            }
            // Slide the full-width body inside the panel's visible slice.
            // Keeping the width fixed preserves the alignment of every row.
            let full = Rect::from_min_size(
                ui.max_rect().min - vec2(shown - visible_width, 0.0),
                vec2(
                    shown - f32::from(SIDEBAR_MARGIN.left + SIDEBAR_MARGIN.right),
                    ui.max_rect().height(),
                ),
            );
            let layout = *ui.layout();
            let mut body = ui.new_child(egui::UiBuilder::new().max_rect(full).layout(layout));
            body.multiply_opacity(0.6 + 0.4 * reveal);
            // Halfway through leaving is not something to click on.
            body.disable();
            sidebar_body(&mut body, chrome, actions, false, toolbar);
        });
    root.set_style(style);

    // Remember a manual resize, so the width outlives the session — and so an
    // autohide reveal comes back the width the user left it. Written once the
    // drag ends rather than every frame of it, which would be a disk write per
    // frame — and never at all while the morph owns the width.
    if !settled || capped {
        return reserved;
    }
    resize::refresh_focus(root);
    let width = sidebar_width(root.ctx(), chrome.settings);
    if !root.ctx().egui_is_using_pointer() && (width - stored).abs() > 0.5 {
        chrome.settings.sidebar_width = width;
        actions.push(UiAction::PersistSettings);
    }
    reserved
}

pub(super) fn sidebar_nav_offset(
    controls: Rect,
    sidebar_left: f32,
    sidebar_width: f32,
    button_count: usize,
) -> egui::Vec2 {
    let inset = (controls.right() + 8.0 - sidebar_left).max(0.0);
    // icon_button adds six points on either side of the glyph.
    if inset + button_count as f32 * (SIDEBAR_ICON + 12.0) <= sidebar_width {
        vec2(inset, controls.center().y - NAV_ROW_HEIGHT * 0.5)
    } else {
        vec2(0.0, controls.bottom() + 8.0)
    }
}

const TOOL_SPACING: f32 = 2.0;

/// The tools lay out right to left. Bound the group on both sides so
/// making the sidebar wider never pulls it away from the window buttons.
fn titlebar_tools(mut row: Rect, controls: Option<Rect>) -> Rect {
    let Some(controls) = controls else {
        return row;
    };
    let width = 3.0 * (SIDEBAR_ICON + 12.0) + 2.0 * TOOL_SPACING;
    let left = row.left().max(controls.right() + 8.0);
    if left + width <= row.right() {
        let top = (controls.center().y - NAV_ROW_HEIGHT * 0.5).max(0.0);
        return Rect::from_min_size(pos2(left, top), vec2(width, NAV_ROW_HEIGHT));
    }
    row.min.y = controls.bottom() + 4.0;
    row.max.y = row.min.y + 30.0;
    row
}

fn toggle_sidebar(ui: &mut Ui, chrome: &ChromeContext, actions: &mut Vec<UiAction>) {
    let palette = chrome.palette;
    let sidebar_label = if chrome.settings.layout.is_sidebar() {
        tr("chrome-hide-sidebar")
    } else {
        tr("chrome-show-sidebar")
    };
    if nav_button(
        ui,
        &palette,
        (Icon::Sidebar, SIDEBAR_ICON),
        true,
        sidebar_label,
        ("⌘S", "Ctrl+S"),
    )
    .clicked()
    {
        actions.push(UiAction::ToggleSidebar);
    }
}

pub(super) fn navigation(ui: &mut Ui, chrome: &ChromeContext, actions: &mut Vec<UiAction>) {
    let palette = chrome.palette;
    let (can_go_back, can_go_forward, is_settings, loading) = chrome
        .browser
        .active_tab()
        .map(|tab| {
            (
                tab.can_go_back,
                tab.can_go_forward,
                // Reload is offered on a web page and on the four
                // pages that stand in for one. `heion://offline` is
                // the case that makes it necessary: 7b gives it no
                // button of its own — "it retries on its own when the
                // interface comes back. No button to press" — and
                // Heion cannot yet watch the interface, so a greyed
                // toolbar Reload left the page with no way to try
                // again at all.
                !reloadable(tab.kind),
                tab.loading && reloadable(tab.kind),
            )
        })
        .unwrap_or_default();

    if icons::labelled_button(
        ui,
        Icon::Back,
        18.0,
        &palette,
        can_go_back,
        tr("common-back"),
    )
    .clicked()
    {
        actions.push(UiAction::Back);
    }
    if chrome.settings.show_forward_button
        && icons::labelled_button(
            ui,
            Icon::Forward,
            18.0,
            &palette,
            can_go_forward,
            tr("common-forward"),
        )
        .clicked()
    {
        actions.push(UiAction::Forward);
    }
    if chrome.settings.show_reload_button {
        let swap = ui.ctx().animate_bool_with_time(
            egui::Id::unique("heion_reload_swap"),
            loading,
            RELOAD_SWAP.min(palette.material.animation * 2.0),
        );
        let (stop, action) = reload_button(swap);
        let (icon, label, keys) = if stop {
            (Icon::Close, tr("chrome-stop-loading"), ("⌘.", "Esc"))
        } else {
            (Icon::Reload, tr("chrome-reload"), ("⌘R", "Ctrl+R"))
        };
        if nav_button(ui, &palette, (icon, 17.0), !is_settings, label, keys).clicked() {
            actions.extend(action);
        }
    }
}

/// Draw the sidebar in its docked panel or its Full Page overlay.
pub(super) fn sidebar_body(
    ui: &mut Ui,
    chrome: &mut ChromeContext,
    actions: &mut Vec<UiAction>,
    native_overlay: bool,
    toolbar: bool,
) {
    let palette = chrome.palette;
    super::title_bar(
        ui,
        ui.max_rect(),
        ui.scope_id().with("sidebar_drag"),
        actions,
    );

    if chrome.settings.layout.is_sidebar() && ui.is_enabled() {
        resize::paint_grip(ui, &palette);
    }

    // Bottom utility bar first, so the scroll area gets the rest.
    let mut dock = Rect::NOTHING;
    Panel::bottom("heion_sidebar_bottom")
        .frame(Frame::NONE.inner_margin(Margin {
            left: 0,
            right: 0,
            top: 6,
            bottom: 0,
        }))
        .show_separator_line(false)
        .show(ui, |ui| {
            dock = spaces::new_tab(ui, &palette, actions);
            ui.add_space(4.);
            if chrome.settings.show_sidebar_tools {
                // On a pill of the address bar's material, so the shortcuts,
                // and the one marking the page in front, read over any page
                // the sidebar floats on.
                let palette = chrome.palette;
                let layout =
                    ToolLayout::new(ui.available_width(), chrome.settings.sidebar_tools.len());
                let height = layout.height();
                let (rect, _) =
                    ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
                let radius = palette.rounding(Tier::Field, rect);
                let surface = crate::overlay_glass::Surface::begin(ui);
                if surface.is_native() {
                    ui.painter()
                        .rect_filled(rect, radius, palette.text.gamma_multiply(0.045));
                    ui.painter().rect_stroke(
                        rect,
                        radius,
                        Stroke::new(1.0, palette.text.gamma_multiply(0.11)),
                        StrokeKind::Inside,
                    );
                } else {
                    ui.painter().rect_filled(rect, radius, palette.surface);
                    ui.painter().rect_stroke(
                        rect,
                        radius,
                        Stroke::new(1.0, palette.border),
                        StrokeKind::Inside,
                    );
                    crate::rim::touch(ui.painter(), rect, radius, palette.dark);
                }
                let mut row = ui.new_child(
                    egui::UiBuilder::new()
                        .max_rect(rect.shrink2(vec2(6.0, 0.0)))
                        .layout(egui::Layout::left_to_right(egui::Align::Center)),
                );
                draw_sidebar_tools(&mut row, chrome, actions, layout);
                surface.finish(ui, rect, crate::overlay_glass::Role::Field);
            }
        });

    // The titlebar switches jobs at the same breakpoint as the address.
    if toolbar {
        let reserved = Rect::from_min_size(
            ui.max_rect().min,
            vec2(ui.max_rect().width(), toolbar::HEIGHT - 16.0),
        );
        let row = titlebar_tools(reserved, chrome.window_controls);
        let mut tools = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(row)
                .layout(egui::Layout::right_to_left(egui::Align::Center)),
        );
        tools.spacing_mut().item_spacing.x = TOOL_SPACING;
        spaces::overview(&mut tools, chrome, &palette, actions);
        if icons::labelled_button(
            &mut tools,
            Icon::Search,
            17.,
            &palette,
            true,
            tr("command-switch-tab"),
        )
        .clicked()
        {
            actions.push(UiAction::OpenCommand(CommandMode::TabSearch));
        }
        toggle_sidebar(&mut tools, chrome, actions);
        ui.advance_cursor_after_rect(reserved.union(row));
    } else {
        let row_top = ui.cursor().top();
        // The overlay moves its whole body. Use the settled origin to choose
        // a row and inset so the controls travel with it from the first frame.
        let sidebar_left = ui.ctx().content_rect().left() + f32::from(SIDEBAR_MARGIN.left);
        let button_count = 4
            + usize::from(chrome.settings.show_forward_button)
            + usize::from(chrome.settings.show_reload_button);
        // Back and Forward use 18 point glyphs, one more than the other tools.
        let extra = if chrome.settings.show_forward_button {
            2.
        } else {
            1.
        };
        let offset = chrome
            .window_controls
            .map(|controls| {
                sidebar_nav_offset(
                    controls,
                    sidebar_left,
                    ui.max_rect().width() - extra,
                    button_count,
                )
            })
            .unwrap_or_default();
        // A compact titlebar can place the shared row above the body's margin.
        let nav_top = if offset.x > 0.0 {
            offset.y
        } else {
            row_top.max(offset.y)
        };
        let star;
        // The nav row gets a rect of its own rather than a `horizontal`.
        //
        // egui grows a `Ui`'s *max* rect to include anything a child overflowed
        // into, and the overflow is silent. At the sidebar's minimum width the
        // macOS inset plus five nav icons is 188 points inside a 178-point
        // column, so the row widened the whole body by 61 — and the address
        // pill under it, which takes `available_width`, was drawn hanging fifty
        // points out over the page. Nothing in the sidebar had asked to be
        // wider; one row had simply not fitted.
        //
        // The width check above places the whole row below the traffic lights
        // when the sidebar is too narrow for both to fit on one line.
        let row = Rect::from_min_size(
            pos2(ui.max_rect().min.x, nav_top),
            vec2(ui.max_rect().width(), NAV_ROW_HEIGHT),
        )
        .round_ui();
        let mut nav = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(row)
                .layout(egui::Layout::left_to_right(egui::Align::Center)),
        );
        let mut clip = row.intersect(ui.clip_rect());
        if offset.x > 0.0
            && let Some(controls) = chrome.window_controls
        {
            // During the slide keep the moving icons clear of the fixed
            // traffic lights until they have reached their own column.
            clip.min.x = clip.min.x.max(controls.right() + 8.0);
        }
        nav.set_clip_rect(clip);
        // The six navigation controls fit the minimum width without gaps.
        nav.spacing_mut().item_spacing.x = 0.0;
        {
            let ui = &mut nav;
            if offset.x > 0.0 {
                ui.add_space(offset.x);
            }

            toggle_sidebar(ui, chrome, actions);
            navigation(ui, chrome, actions);
            // Reserve the puzzle and the star even at minimum width.
            let pins = (ui.available_width() / extension_menu::BUTTON).floor() as usize;
            let offer = extension_menu::Offer::current(chrome.browser, chrome.extensions);
            extension_menu::draw(
                ui,
                chrome,
                actions,
                pins.saturating_sub(2),
                offer.as_ref(),
                false,
            );
            star = draw_favourite_star(ui, chrome, actions);
        }
        ui.advance_cursor_after_rect(row);
        ui.add_space(NAV_ROW_GAP);
        draw_address_pill(
            ui,
            chrome,
            actions,
            if chrome.settings.compact_sidebar {
                34.0
            } else {
                40.0
            },
        );
        ui.add_space(12.0);
        draw_favourites_card(ui, chrome, actions, star);
    }

    spaces::header(ui, chrome, actions);
    ui.add_space(6.);
    spaces::body(ui, chrome, actions, native_overlay, dock, toolbar);
}

/// How far into the window's left edge the pointer must reach to reveal a
/// collapsed sidebar.
/// The spine's own metrics: how wide a tick is, how long, how long the active
/// one is, and how far in from the window's edge they sit.
///
/// All of it inside [`PEEK_TRIGGER`], because the whole argument for a spine
/// is that the hot edge should be visible: a strip of ticks that stuck out
/// past the region it advertises would be pointing at the wrong place.
pub(super) const SPINE_TICK: f32 = 3.0;
pub(super) const SPINE_LENGTH: f32 = 13.0;
pub(super) const SPINE_GAP: f32 = 5.0;
pub(super) const SPINE_INSET: f32 = 4.0;
/// A favicon is a picture and has to be big enough to recognise, so this one
/// costs more width than the ticks do — which is the trade the setting is
/// offering.
pub(super) const SPINE_FAVICON: f32 = 14.0;

/// How far the spine reaches in from the window's edge.
///
/// The reveal trigger is never narrower than this. A strip you can see is a
/// strip you will aim at, and one that stuck out past the region it advertises
/// would be pointing at the wrong place.
pub(super) fn spine_width(appearance: &crate::theme::Appearance) -> f32 {
    match appearance.spine {
        crate::theme::Spine::Nothing => 0.0,
        crate::theme::Spine::TabTicks => SPINE_INSET * 2.0 + SPINE_TICK,
        crate::theme::Spine::Favicons => SPINE_INSET * 2.0 + SPINE_FAVICON,
    }
}

/// One tick per tab down the window's left edge, coloured by its workspace,
/// with the active one twice as long.
///
/// A hidden sidebar leaves nothing today, so the only way to learn the edge is
/// hot is to find out by accident. This is the smallest thing that is a target
/// rather than a rumour — and it says how many tabs are open without opening
/// anything.
pub(super) fn draw_spine(root: &Ui, chrome: &ChromeContext) {
    let appearance = chrome.palette.appearance;
    if appearance.spine == crate::theme::Spine::Nothing || chrome.settings.layout.is_sidebar() {
        return;
    }
    let active = chrome.browser.active_tab().map(|tab| tab.id);
    let first = chrome.settings.space_colour;
    let ticks: Vec<(Color32, TabId, bool)> = chrome
        .browser
        .workspaces
        .iter()
        .enumerate()
        .flat_map(|(index, workspace)| {
            workspace.tabs.iter().map(move |tab| {
                (
                    chrome.browser.space_colour(index, first),
                    tab.id,
                    Some(tab.id) == active,
                )
            })
        })
        .collect();
    if ticks.is_empty() {
        return;
    }

    let window = root.ctx().content_rect();
    let painter = root.ctx().layer_painter(egui::LayerId::background());
    let favicons = appearance.spine == crate::theme::Spine::Favicons;
    let step = |on: bool| {
        if favicons {
            SPINE_FAVICON
        } else if on {
            SPINE_LENGTH * 2.0
        } else {
            SPINE_LENGTH
        }
    };
    let total: f32 = ticks.iter().map(|(_, _, on)| step(*on)).sum::<f32>()
        + SPINE_GAP * (ticks.len() - 1) as f32;
    // Centred on the window rather than stacked from the top: it is a legend
    // for the edge, not a list, and a list would want to be read.
    let mut y = window.center().y - total * 0.5;
    let radius = CornerRadius::same(chrome.palette.radius(Tier::Hairline));
    for (colour, tab, on) in ticks {
        let length = step(on);
        let at = pos2(window.left() + SPINE_INSET, y);
        if favicons {
            let rect = Rect::from_min_size(at, vec2(SPINE_FAVICON, SPINE_FAVICON));
            match chrome
                .browser
                .tab(tab)
                .and_then(|tab| chrome.tab_icon(root.ctx(), tab))
            {
                Some(texture) => texture.paint(
                    &painter,
                    rect,
                    chrome.palette.dark,
                    if on { 1.0 } else { 0.55 },
                ),
                // No favicon yet, and a blank gap would lose the count. The
                // workspace's own colour stands in for it.
                None => {
                    painter.rect_filled(
                        rect.shrink(3.0),
                        CornerRadius::same(chrome.palette.radius(Tier::Control)),
                        colour.gamma_multiply(if on { 0.95 } else { 0.4 }),
                    );
                },
            }
        } else {
            painter.rect_filled(
                Rect::from_min_size(at, vec2(SPINE_TICK, length)),
                radius,
                // The one you are on is its workspace's colour; the rest are a
                // suggestion of it. Ten equally lit ticks would be a barcode.
                colour.gamma_multiply(if on { 0.95 } else { 0.4 }),
            );
        }
        y += length + SPINE_GAP;
    }
}

/// Whether brushing the window's left edge reveals the sidebar.
///
/// The reader's setting, except in full-page mode, where it is not offered:
/// there is no other chrome there, so an edge that did nothing would be a
/// browser with no way back to its own tabs.
pub(super) const PEEK_TRIGGER: f32 = 14.0;
/// Slack past the revealed panel before it counts as leaving.
pub(super) const PEEK_GRACE: f32 = 12.0;
/// How long a reveal lingers after the pointer leaves it.
pub(super) const PEEK_LINGER: f64 = 0.25;
/// Slide-in duration.
pub(super) const PEEK_SLIDE: f32 = 0.14;

#[derive(Clone, Copy, Default)]
pub(super) struct PeekState {
    pub(super) open: bool,
    pub(super) close_at: Option<f64>,
}

impl PeekState {
    pub(super) fn update(&mut self, wanted: bool, now: f64) -> Option<f64> {
        if wanted {
            self.open = true;
            self.close_at = None;
        } else if self.open {
            let deadline = *self.close_at.get_or_insert(now + PEEK_LINGER);
            if now < deadline {
                return Some(deadline - now);
            }
            self.open = false;
        }
        None
    }
}

#[derive(Clone, Copy, Default)]
pub(super) struct PeekMotion {
    pub(super) progress: f32,
    pub(super) last_frame: Option<f64>,
}

impl PeekMotion {
    pub(super) fn advance(&mut self, target: f32, now: f64, duration: f32) -> f32 {
        let previous = self.last_frame.replace(now);
        if duration <= 0.0 {
            self.progress = target;
        } else if let Some(previous) = previous {
            // A cold AppKit frame may take longer than the entire animation.
            // Advance only as far as a 60 Hz frame so the next frame still
            // shows the slide. Multiple egui passes with the same time add
            // no motion.
            let elapsed = (now - previous).clamp(0.0, 1.0 / 60.0) as f32;
            let remaining = target - self.progress;
            self.progress += remaining.clamp(-elapsed / duration, elapsed / duration);
        }
        self.progress
    }
}

pub(crate) fn sidebar_trigger_contains(
    window: Rect,
    appearance: &theme::Appearance,
    point: egui::Pos2,
) -> bool {
    let width = PEEK_TRIGGER.max(spine_width(appearance));
    (window.left()..=window.left() + width).contains(&point.x) && window.y_range().contains(point.y)
}

/// The sidebar's width: what the user last dragged it to this session,
/// otherwise what they left it at in a previous one, otherwise the default.
pub(super) fn sidebar_width(ctx: &egui::Context, settings: &Settings) -> f32 {
    egui::PanelState::load(ctx, resize::panel_id(ctx))
        .map(|state| state.outer_rect.width())
        .unwrap_or(settings.sidebar_width)
        .clamp(SIDEBAR_MIN_WIDTH, SIDEBAR_MAX_WIDTH)
        .min(sidebar_cap(ctx))
}

/// Decide whether a collapsed sidebar is revealed, and how wide.
///
/// Reaching the trigger strip opens it, but what *keeps* it open is the
/// pointer being anywhere over the revealed panel. Testing only the strip —
/// which is what this used to do — meant moving towards a button in the
/// sidebar dismissed the very thing being reached for, so nothing in a
/// revealed sidebar could ever be clicked.
pub(super) fn sidebar_peek(root: &Ui, chrome: &ChromeContext, docked: f32) -> Option<(Rect, bool)> {
    let ctx = root.ctx();
    let id = Id::unique("heion_sidebar_peek");
    let window = ctx.content_rect();
    let rect = Rect::from_min_size(
        window.min,
        vec2(sidebar_width(ctx, chrome.settings), window.height()),
    );
    let mut state = ctx
        .data(|data| data.get_temp::<PeekState>(id))
        .unwrap_or_default();
    if chrome.settings.layout.is_sidebar() {
        if docked < 1.0 && state.open {
            // Keep the revealed sidebar in place while the page moves aside.
            return Some((rect, true));
        }
        ctx.data_mut(|data| data.remove::<PeekState>(id));
        return None;
    }
    if docked > 0.0 {
        // Release the docked sidebar before the edge can trigger a new reveal.
        return None;
    }
    // `latest_pos` goes None when the pointer leaves the window, which is
    // exactly when a reveal should start closing.
    let pointer = ctx.input(|input| input.pointer.latest_pos());
    let now = ctx.input(|input| input.time);

    let in_trigger = pointer
        .is_some_and(|pos| sidebar_trigger_contains(window, &chrome.palette.appearance, pos));
    // Returning to the panel during dismissal reverses the same slide.
    let hot = Rect::from_min_max(rect.min, rect.max + vec2(PEEK_GRACE, 0.0));
    let motion =
        ctx.data(|data| data.get_temp::<PeekMotion>(Id::unique("heion_sidebar_peek_slide")));
    let visible = state.open || motion.is_some_and(|motion| motion.progress > 0.0);
    let in_panel = visible
        && pointer.is_some_and(|pos| {
            hot.contains(pos)
                || ctx.data(|data| {
                    ["heion_downloads_card", "heion_favourites_card"]
                        .into_iter()
                        .any(|key| {
                            data.get_temp::<Rect>(Id::unique(key).with("visible_rect"))
                                .is_some_and(|card| card.expand(8.0).contains(pos))
                        })
                })
        });
    let busy = state.open && (ctx.egui_is_using_pointer() || egui::Popup::is_any_open(ctx));
    let wanted =
        crate::shot::peek_forced(ctx.cumulative_pass_nr()) || in_trigger || in_panel || busy;

    if let Some(delay) = state.update(wanted, now) {
        ctx.request_repaint_after(std::time::Duration::from_secs_f64(delay));
    }
    ctx.data_mut(|data| data.insert_temp(id, state));
    Some((rect, state.open))
}

/// Paint a revealed sidebar as a floating overlay above the content.
///
/// Deliberately not a panel: a panel takes layout space, so revealing would
/// shrink the content card and resize the webview — a full page relayout —
/// every time the pointer brushed the window edge.
pub(super) fn draw_sidebar_peek(
    root: &mut Ui,
    chrome: &mut ChromeContext,
    actions: &mut Vec<UiAction>,
    peek: Option<(Rect, bool)>,
) -> Option<Rect> {
    let ctx = root.ctx().clone();
    let slide = Id::unique("heion_sidebar_peek_slide");
    let Some((rect, open)) = peek else {
        ctx.data_mut(|data| data.remove::<PeekMotion>(slide));
        return None;
    };
    let target = if open { 1.0 } else { 0.0 };
    let now = ctx.input(|input| input.time);
    let duration = chrome.palette.material.animation.min(PEEK_SLIDE);
    let progress = ctx.data_mut(|data| {
        data.get_temp_mut_or_default::<PeekMotion>(slide)
            .advance(target, now, duration)
    });
    if progress != target {
        ctx.request_repaint();
    }
    let t = progress * progress * (3.0 - 2.0 * progress);
    if t <= 0.0 {
        return None;
    }

    let scale = ctx.pixels_per_point();
    let shift = ((t - 1.0) * rect.width() * scale).round() / scale;
    let drawn = rect.translate(vec2(shift, 0.0));
    if drawn.right() <= rect.left() {
        return None;
    }
    let id = Id::unique("heion_sidebar_peek_area");
    // The reveal covers the page. Foreground areas, including the sidebar's
    // menus and hover cards, still own hit testing above it.
    let layer = egui::LayerId::new(egui::Order::Middle, id);
    // The exact bounds are known even on the first frame. Register them
    // directly so there is no invisible `Area` sizing frame during the slide.
    ctx.memory_mut(|memory| {
        memory.areas_mut().set_state(
            layer,
            egui::AreaState {
                pivot_pos: Some(drawn.min),
                size: Some(drawn.size()),
                ..Default::default()
            },
        );
    });
    let mut overlay = root.new_child(
        egui::UiBuilder::new()
            .id_salt("sidebar_peek")
            .layer_id(layer)
            .max_rect(drawn)
            .layout(egui::Layout::top_down(egui::Align::Min)),
    );
    let ui = &mut overlay;
    ui.set_clip_rect(ctx.content_rect());
    let surface = crate::overlay_glass::Surface::begin(ui);
    let radius = crate::overlay_glass::Role::Sidebar.radius();
    let panel = crate::overlay_glass::Role::Sidebar.paint_rect(drawn);
    if surface.is_native() {
        // Keep the text readable over both bright and dark pages.
        let wash = if chrome.palette.dark {
            Color32::from_black_alpha(120)
        } else {
            theme::mix(Color32::WHITE, chrome.palette.bg, 0.7).gamma_multiply(150.0 / 255.0)
        };
        ui.painter().rect_filled(panel, radius, wash);
    } else {
        ui.painter().rect_filled(
            panel,
            radius,
            chrome
                .palette
                .bg
                .gamma_multiply(chrome.palette.chrome_tint().clamp(0.2, 1.0)),
        );
        if chrome.palette.translucency.is_translucent() {
            glass::paint(
                ui.painter(),
                panel,
                &chrome.palette.reaching(PANEL_REACH),
                Glass::of(Surface::Menu).radius_exact(radius).no_shadow(),
            );
        }
        paint_edge_shadow(ui.painter(), panel, radius, chrome.palette.shadow);
    }

    let inner = Rect::from_min_max(
        drawn.min + vec2(SIDEBAR_MARGIN.left as f32, SIDEBAR_MARGIN.top as f32),
        drawn.max - vec2(SIDEBAR_MARGIN.right as f32, SIDEBAR_MARGIN.bottom as f32),
    );
    let mut body = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(inner)
            .layout(egui::Layout::top_down(egui::Align::Min)),
    );
    let restore = chrome.palette;
    if !surface.is_native() {
        chrome.palette = chrome.palette.reaching(PANEL_REACH).over(drawn);
    }
    afterglow::chrome(ui.painter(), &chrome.palette, panel, radius, 1.0);
    sidebar_body(&mut body, chrome, actions, surface.is_native(), false);
    chrome.palette = restore;
    surface.finish(ui, drawn, crate::overlay_glass::Role::Sidebar);
    Some(drawn.intersect(ctx.content_rect()))
}

/// How long the light takes to cross the foot of the address pill once.
///
/// Slower than a spinner turns, because it is saying the same thing over a
/// longer object: a light that crossed a 460pt pill three times a second would
/// read as an alarm rather than as progress.
pub(super) const SWEEP_PERIOD: f64 = 1.5;

pub(super) fn paint_edge_shadow(painter: &egui::Painter, rect: Rect, radius: u8, colour: Color32) {
    painter.add(glass::shadow(
        rect,
        f32::from(radius),
        colour.gamma_multiply(0.9),
        12.0,
        glass::Inner::Outside,
    ));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sidebar_tools_stay_next_to_the_window_buttons_across_widths() {
        let controls = Rect::from_min_max(pos2(19.0, 19.0), pos2(79.0, 33.0));
        for width in [178.0, 226.0, 344.0] {
            let slot = Rect::from_min_size(pos2(12.0, 8.0), vec2(width, 38.0));
            let tools = titlebar_tools(slot, Some(controls));
            assert_eq!(tools.left(), controls.right() + 8.0);
            assert_eq!(tools.center().y, controls.center().y);
            assert_eq!(tools.width(), 3.0 * 29.0 + 4.0);
            assert!(slot.contains_rect(tools));
            assert_eq!(titlebar_tools(slot, None), slot);
        }
        let narrow = Rect::from_min_size(pos2(12.0, 8.0), vec2(178.0, 38.0));
        let sharing = controls.with_max_x(127.0);
        assert!(titlebar_tools(narrow, Some(sharing)).top() > sharing.bottom());
    }

    #[test]
    fn the_reload_button_does_nothing_while_it_changes() {
        assert!(matches!(
            reload_button(0.0),
            (false, Some(UiAction::Reload))
        ));
        assert!(matches!(reload_button(0.2), (false, None)));
        assert!(matches!(reload_button(0.8), (true, None)));
        assert!(matches!(
            reload_button(1.0),
            (true, Some(UiAction::StopLoading))
        ));
    }
}
