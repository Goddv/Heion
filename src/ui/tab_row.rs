//! One row of the tab list, its selection and its context menu.

use super::*;

pub(super) struct TabRowStyle<'a> {
    pub(super) tab_id: TabId,
    pub(super) title: &'a str,
    pub(super) url: &'a str,
    pub(super) selected: bool,
    pub(super) loading: bool,
    /// The tab is playing something that can be heard, so it wears a speaker.
    pub(super) audible: bool,
    pub(super) muted: bool,
    /// The tab's page has been put to sleep to save memory, so it wears a
    /// moon. It wakes, reloading, when chosen.
    pub(super) asleep: bool,
    pub(super) web: bool,
    pub(super) pinned: bool,
    pub(super) workspace: usize,
    pub(super) folder: Option<crate::state::FolderId>,
    pub(super) spaces: &'a [crate::state::Workspace],
    /// What to draw in the favicon's place on an internal page, which has no
    /// favicon and never will. `None` falls back to the globe.
    pub(super) glyph: Option<Icon>,
    pub(super) always_show_close: bool,
    pub(super) compact: bool,
    /// The tab being dragged, if any — including possibly this one.
    pub(super) dragging: Option<TabId>,
    pub(super) native_overlay: bool,
    /// Where the tab stands with Split View.
    pub(super) split: TabSplit,
    /// For a tab on screen in Split View: whether it is the first pane,
    /// and whether the panes are stacked.
    pub(super) split_pane: Option<(bool, bool)>,
    /// The hover card's picture of the page and what it says about it.
    pub(super) preview: Option<super::tab_preview::Preview<'a>>,
}

/// A tab's place in Split View, for its row and its menu.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum TabSplit {
    /// It cannot be split with the active tab.
    No,
    /// It can be shown beside the active tab.
    Offer,
    /// It is one of the two panes on screen.
    Member,
    /// It is the pane beside the active tab: on screen, not in front.
    Beside,
}

/// Where a drop on a tab row would put the dragged tab.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum DropAt {
    Before,
    /// On the row itself, rather than between two: the two tabs become a
    /// workspace of their own.
    Onto,
    After,
}

/// What a tab row did this frame. More than the two booleans it used to
/// return, because the sidebar now has to resolve a drag across every row in
/// every workspace before it can act on one.
pub(super) struct TabRowOut {
    pub(super) clicked: bool,
    pub(super) close_clicked: bool,
    pub(super) drag_started: bool,
    /// Set while a drag is in flight and the pointer is over this row.
    pub(super) drop_at: Option<DropAt>,
}

/// Something the engine cannot do, said where the feature is.
///
/// These live in the README, where nobody using the browser will read them. A
/// reader who meets a black video player and no explanation concludes the
/// browser is broken; a reader who was told concludes the engine is young.
/// Same fact, opposite outcome — so the place to say it is beside the thing it
/// is about, phrased as what the engine cannot do rather than as what Heion
/// forgot.
pub(crate) fn limitation(ui: &mut Ui, palette: &Palette, icon: Icon, text: &str) {
    let inset = 12.0;
    let width = ui.available_width();
    let galley = ui.painter().layout(
        text.to_owned(),
        FontId::proportional(11.5),
        palette.text_muted,
        width - inset * 2.0 - 22.0,
    );
    let (rect, _) =
        ui.allocate_exact_size(vec2(width, galley.size().y + inset * 2.0), Sense::hover());
    glass::paint(
        ui.painter(),
        rect,
        palette,
        Glass::tier(Tier::Card).strength(0.5).no_shadow(),
    );
    icons::draw_icon(
        ui.painter(),
        Rect::from_center_size(
            pos2(rect.min.x + inset + 6.0, rect.min.y + inset + 6.0),
            vec2(13.0, 13.0),
        ),
        icon,
        palette.text_muted,
    );
    ui.painter().galley(
        pos2(rect.min.x + inset + 22.0, rect.min.y + inset),
        galley,
        palette.text_muted,
    );
}

/// Share the tab selection between the static row and the travelling highlight.
pub(super) fn selection_shapes(rect: Rect, palette: &Palette, strength: f32) -> Vec<Shape> {
    if palette.translucency == theme::Translucency::LiquidGlass {
        // The row is already frosted by AppKit. A slight accent tint over
        // that material marks the active tab.
        let tint = if palette.dark { 0.26 } else { 0.18 };
        return vec![Shape::rect_filled(
            rect,
            palette.corner(Tier::Row),
            palette.accent.gamma_multiply(strength * tint),
        )];
    }
    glass::shapes(
        rect,
        palette,
        Glass::tier(Tier::Row)
            .strength(strength * 0.95)
            .glow(strength * 0.75)
            .tint(palette.active)
            .no_shadow(),
    )
}

pub(super) fn paint_tab_selection(ui: &Ui, rect: Rect, palette: &Palette, strength: f32) {
    ui.painter()
        .extend(selection_shapes(rect, palette, strength));
    // A bar of the accent at the row's leading edge, as in the Settings
    // list, growing in as the row is chosen. On every material, Liquid Glass
    // included: the selection alone is too quiet on glass to find at a glance.
    ui.painter().rect_filled(
        Rect::from_center_size(
            pos2(rect.left() + 4.0, rect.center().y),
            vec2(3.0, 16.0 * strength),
        ),
        2,
        palette.accent.gamma_multiply(strength),
    );
}

/// What stands in for the favicon a page with no webview will never have.
///
/// One answer, because two grew apart: the tab row learned this and the
/// essentials grid did not, so a pinned trouble page had two different icons
/// in the same sidebar.
pub(super) fn internal_glyph(kind: TabKind) -> Option<Icon> {
    match kind {
        TabKind::Settings => Some(Icon::Gear),
        TabKind::History => Some(Icon::History),
        TabKind::Downloads => Some(Icon::Download),
        TabKind::Updates => Some(Icon::Sync),
        TabKind::Tabs => Some(Icon::Tabs),
        TabKind::Trouble(trouble) => Some(trouble.icon()),
        TabKind::NewTab => Some(Icon::Apps),
        TabKind::Web => None,
    }
}

/// Whether reloading this kind of tab means anything.
///
/// A web page, obviously — and a trouble page, which stands in for one that
/// would not load and whose whole purpose is to be tried again. The other
/// internal pages are drawn from state that is already live; reloading one
/// would be a button that redraws what is already on the screen.
pub(super) fn reloadable(kind: TabKind) -> bool {
    matches!(kind, TabKind::Web | TabKind::Trouble(_))
}

/// The ink for a row that is `select_t` of the way into being selected.
///
/// The selected row is the one surface in the chrome whose colour the reader
/// picked, so it is the one whose ink cannot be a constant: at the ratio turn 5
/// asks for, a pale accent under the dark theme's own pale ink is a row you
/// cannot read. [`Palette::ink_on`] answers for the settled colour; this
/// crossfades to it on the row's own clock, so the text does not change colour
/// in a step halfway through the row arriving.
pub(super) fn row_ink(palette: &Palette, select_t: f32) -> (Color32, Color32) {
    if select_t <= 0.0 || palette.translucency == theme::Translucency::LiquidGlass {
        return (palette.text, palette.text_muted);
    }
    let (text, muted) = palette.ink_on(palette.active);
    (
        theme::mix(palette.text, text, select_t),
        theme::mix(palette.text_muted, muted, select_t),
    )
}

/// The dragged row, following the pointer.
///
/// Deliberately less than a real row — no close button, no hover state, no
/// tooltip. It is a token showing what is in hand, not a control.
pub(super) fn paint_tab_ghost(
    painter: &egui::Painter,
    rect: Rect,
    title: &str,
    favicon: Option<&crate::favicons::SiteIcon>,
    palette: &Palette,
) {
    for shape in glass::shapes(
        rect,
        palette,
        Glass::tier(Tier::Row)
            .tint(palette.active)
            // It travels over the web page, so nothing shows through it.
            .opaque(palette.bg),
    ) {
        painter.add(shape);
    }
    let icon_center = pos2(rect.min.x + 19.0, rect.center().y);
    if let Some(texture) = favicon {
        texture.paint(
            painter,
            Rect::from_center_size(icon_center, vec2(15.0, 15.0)),
            palette.dark,
            1.0,
        );
    } else {
        icons::draw_icon(
            painter,
            Rect::from_center_size(icon_center, vec2(14.0, 14.0)),
            Icon::Globe,
            palette.text_muted,
        );
    }
    painter.text(
        pos2(rect.min.x + 34.0, rect.center().y),
        Align2::LEFT_CENTER,
        ellipsize(title, 24),
        FontId::proportional(13.0),
        palette.text,
    );
}

/// A custom-painted tab row with animated hover/selection fills, favicon or
/// loading spinner, a close button, and a pin/close context menu. Returns
/// (row clicked, close clicked).
/// Remember where this tab's row was drawn, for the fade when it closes.
pub(super) fn note_tab_trace(ctx: &egui::Context, style: &TabRowStyle, rect: Rect) {
    let id = spaces::tab_trace_id(style.tab_id);
    let frame = ctx.cumulative_frame_nr();
    ctx.data_mut(|data| {
        let title = match data.get_temp::<spaces::TabTrace>(id) {
            Some(trace) if *trace.title == *style.title => trace.title,
            _ => style.title.into(),
        };
        data.insert_temp(
            id,
            spaces::TabTrace {
                rect,
                title,
                frame,
                space: style.workspace,
            },
        );
    });
}

/// A muted tab keeps its button even after playback stops.
impl TabRowStyle<'_> {
    pub(super) fn speaker(&self) -> Option<Icon> {
        if self.muted {
            Some(Icon::SpeakerX)
        } else {
            self.audible.then_some(Icon::Speaker)
        }
    }

    fn mute_label(&self) -> &'static str {
        tr(if self.muted {
            "sidebar-unmute-tab"
        } else {
            "sidebar-mute-tab"
        })
    }

    /// Use the same control on a row and on a pinned tile. On a stock Servo
    /// build the speaker remains an indicator.
    pub(super) fn mute_button(
        &self,
        ui: &Ui,
        rect: Rect,
        palette: &Palette,
        actions: &mut Vec<UiAction>,
    ) -> Option<egui::Response> {
        if !cfg!(servo_tab_mute) || !self.web || self.speaker().is_none() {
            return None;
        }
        // Capture drag as well as click so a press on the button cannot
        // start dragging the tab underneath it.
        let response = ui.interact(
            rect,
            Id::unique(("tab_mute", self.tab_id)),
            Sense::click_and_drag(),
        );
        let label = self.mute_label();
        response.widget_info(|| {
            egui::WidgetInfo::labeled(
                egui::Role::Button,
                response.enabled(),
                format!("{label} · {}", self.title),
            )
        });
        if self.dragging.is_none() {
            if response.clicked() {
                actions.push(UiAction::ToggleTabMute(self.tab_id));
            }
            if ui.is_rect_visible(rect) {
                let button = response.clone().on_hover_cursor(CursorIcon::PointingHand);
                crate::overlay_glass::tooltip(button, palette, label);
            }
        }
        Some(response)
    }
}

pub(super) fn mute_hover(button: &egui::Response, palette: &Palette) -> f32 {
    glass::ease_out(button.ctx.animate_bool_with_time(
        button.id.with("hover"),
        button.hovered() || button.has_focus(),
        palette.material.animation,
    ))
}

/// The tab's name and sound state for assistive technology.
pub(super) fn accessible_title(style: &TabRowStyle) -> String {
    if style.muted {
        crate::l10n::message("sidebar-tab-muted", [("title", style.title.into())])
    } else if style.audible {
        crate::l10n::message("sidebar-tab-playing", [("title", style.title.into())])
    } else {
        style.title.to_owned()
    }
}

pub(super) fn tab_row(
    ui: &mut Ui,
    style: TabRowStyle,
    palette: &Palette,
    load_favicon: impl FnOnce() -> Option<crate::favicons::SiteIcon>,
    actions: &mut Vec<UiAction>,
) -> TabRowOut {
    let row_height = if style.compact { 28.0 } else { 34.0 };
    let scope = ui.scope_id();
    let duration = palette.material.animation;
    let ctx = ui.ctx().clone();

    // A new tab grows into its place and fades in.
    let intro = motion::intro(
        &ctx,
        motion::intro_id(spaces::tab_list_id(), style.tab_id),
        duration * 1.2,
    );
    let (_, slot) = ui.allocate_space(vec2(ui.available_width(), row_height * intro));
    let mut rect = Rect::from_min_size(slot.min, vec2(slot.width(), row_height));

    // Rows slide to a new place when a tab above them opens, closes or moves,
    // instead of jumping there.
    if let Some(origin) = ctx.data(|data| data.get_temp::<f32>(spaces::tab_list_origin_id())) {
        // By tab alone, so a tab moved into a folder or another Space still
        // slides from where it was.
        let id = Id::unique(("tab_place", style.tab_id));
        rect = rect.translate(vec2(
            0.0,
            motion::slide(&ctx, id, rect.min.y - origin, duration),
        ));
    }
    if style.folder.is_some() {
        rect.min.x += 14.0;
    }
    let mut row_ui = ui.new_child(egui::UiBuilder::new().max_rect(rect));
    if intro < 1.0 {
        row_ui.set_clip_rect(ui.clip_rect().intersect(slot.expand2(vec2(0.0, 1.0))));
        row_ui.multiply_opacity(intro);
    }
    let ui = &mut row_ui;
    // Sensing drag as well as click is the whole feature. egui decides between
    // the two itself — a press only becomes a drag past 6 points of travel or
    // 0.8 seconds held — so an ordinary click still reports as a click and no
    // threshold of our own is needed. The id is keyed by tab identity rather
    // than layout position for the same reason the animations below are:
    // closing a tab above must not hand this one's interaction state over.
    let response = ui.interact(
        rect,
        scope.with(("tab_row", style.tab_id)),
        Sense::click_and_drag(),
    );
    let pointer = ui.ctx().input(|input| input.pointer.latest_pos());

    if style.dragging == Some(style.tab_id) {
        // The row being dragged is painted last, at the pointer, by the
        // sidebar — so it passes over the rows it is travelling across rather
        // than under them. What is left here is the gap it came out of, which
        // is the clearest drop affordance there is.
        ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
        return TabRowOut {
            clicked: false,
            close_clicked: false,
            drag_started: false,
            drop_at: None,
        };
    }

    // Three bands: the outer quarters insert above or below, the middle half
    // groups. Half the row is a large enough target to hit deliberately, and
    // the quarters are still 8.5 points — or 7 when the sidebar is compact.
    let drop_at = style
        .dragging
        .and(pointer)
        .filter(|pos| rect.intersect(ui.clip_rect()).contains(*pos))
        .map(|pos| {
            let t = (pos.y - rect.min.y) / rect.height();
            if t < 0.25 {
                DropAt::Before
            } else if t > 0.75 {
                DropAt::After
            } else {
                DropAt::Onto
            }
        });

    let close_rect =
        Rect::from_center_size(pos2(rect.max.x - 17.0, rect.center().y), vec2(20.0, 20.0));
    let close_response = ui.interact(
        close_rect,
        scope.with(("tab_close", style.tab_id)),
        Sense::click(),
    );
    // Keep the speaker still when the close button appears under the pointer.
    let mute = style.mute_button(
        ui,
        Rect::from_center_size(
            pos2(close_rect.left() - 13.0, rect.center().y),
            vec2(22.0, 22.0),
        ),
        palette,
        actions,
    );
    response.widget_info(|| {
        egui::WidgetInfo::selected(
            egui::Role::Tab,
            response.enabled(),
            style.selected,
            accessible_title(&style),
        )
    });
    close_response.widget_info(|| {
        egui::WidgetInfo::labeled(
            egui::Role::Button,
            close_response.enabled(),
            crate::l10n::message(
                if style.pinned {
                    "sidebar-unload-pin-title"
                } else {
                    "chrome-close-tab"
                },
                [("title", style.title.into())],
            ),
        )
    });

    tab_context_menu(&response, &style, actions);
    let out = TabRowOut {
        clicked: response.clicked()
            && !close_response.clicked()
            && !mute.as_ref().is_some_and(egui::Response::clicked),
        close_clicked: close_response.clicked()
            || close_response.middle_clicked()
            || response.middle_clicked(),
        drag_started: response.drag_started(),
        drop_at,
    };
    // Keep clipped rows in the layout and accessibility tree. Loading a saved
    // favicon can touch disk, and a spinner would keep waking the window.
    if !ui.is_visible() || !rect.intersect(ui.clip_rect()).is_positive() {
        return out;
    }
    note_tab_trace(&ctx, &style, rect);
    let favicon = load_favicon();
    let on_mute = mute.as_ref().is_some_and(egui::Response::hovered);
    let hovered = response.hovered() || close_response.hovered() || on_mute;
    // Keyed by tab identity, not layout position, so closing a tab doesn't
    // shift animation state onto its neighbor.
    let hover_t = glass::ease_out(ui.ctx().animate_bool_with_time(
        scope.with(("tab_hover", style.tab_id)),
        hovered && !style.selected,
        palette.material.animation,
    ));
    let select_t = glass::ease_out(ui.ctx().animate_bool_with_time(
        scope.with(("tab_sel", style.tab_id)),
        style.selected,
        palette.material.animation,
    ));
    // The pane beside the active one is on screen too: half a selection.
    let select_t = if style.split == TabSplit::Beside {
        select_t.max(0.4)
    } else {
        select_t
    };
    // The row's own ink, before anything is drawn with it: at full candy the
    // selected row is half its accent, and the theme's ink is not guaranteed to
    // read on that.
    let (ink, ink_muted) = row_ink(palette, select_t);
    // Rows on native glass share the sidebar’s ink buffer.
    let frost = style
        .native_overlay
        .then(|| crate::overlay_glass::Surface::begin(ui));
    let painter = ui.painter();

    if select_t > 0.0 {
        paint_tab_selection(ui, rect, palette, select_t);
    } else if hover_t > 0.0 {
        painter.rect_filled(
            rect,
            palette.corner(Tier::Row),
            palette.surface_hover.gamma_multiply(hover_t),
        );
    }
    if response.has_focus() {
        icons::paint_focus(ui, palette, rect, Tier::Row);
    }

    // Favicon slot: loading spinner arc, gear, favicon, or globe placeholder.
    let icon_center = pos2(rect.min.x + 19.0, rect.center().y);
    if style.loading {
        // A throttled background tab can remain loading indefinitely. Limit
        // the spinner to 30 fps and leave the arc still under Reduce Motion.
        let phase = if duration > 0.0 {
            ctx.request_repaint_after(std::time::Duration::from_millis(33));
            ui.input(|input| input.time) as f32 * 5.0
        } else {
            0.0
        };
        let points: Vec<egui::Pos2> = (0..=12)
            .map(|step| {
                let angle = phase + step as f32 * 0.35;
                pos2(
                    icon_center.x + 5.5 * angle.cos(),
                    icon_center.y + 5.5 * angle.sin(),
                )
            })
            .collect();
        painter.add(Shape::line(points, Stroke::new(1.8_f32, palette.accent)));
    } else if let Some(glyph) = style.glyph {
        let icon_rect = Rect::from_center_size(icon_center, vec2(14.0, 14.0));
        icons::draw_icon(painter, icon_rect, glyph, ink_muted);
    } else if let Some(texture) = &favicon {
        let icon_rect = Rect::from_center_size(icon_center, vec2(15.0, 15.0));
        texture.paint(painter, icon_rect, palette.dark, 1.0);
    } else {
        let icon_rect = Rect::from_center_size(icon_center, vec2(14.0, 14.0));
        icons::draw_icon(painter, icon_rect, Icon::Globe, ink_muted);
    }

    let text_color = if style.selected || hovered {
        ink
    } else {
        ink_muted
    };
    let show_close =
        hovered || style.selected || style.always_show_close || close_response.has_focus();
    // Passive indicators can share the space taken by the close button.
    let status = if let Some(icon) = style.speaker() {
        Some((icon, ink))
    } else if style.pinned {
        Some((Icon::Pin, ink_muted))
    } else if style.asleep {
        Some((Icon::Moon, ink_muted.gamma_multiply(0.8)))
    } else {
        None
    };
    let speaker = status.is_some().then(|| {
        if let Some(button) = &mute {
            return button.rect;
        }
        let x = if show_close {
            close_rect.left() - 9.0
        } else {
            close_rect.center().x
        };
        Rect::from_center_size(pos2(x, rect.center().y), vec2(13.0, 13.0))
    });
    // Split View's two panes, the tab's own filled in.
    let pane_badge = style.split_pane.map(|pane| {
        let right = speaker.map_or(
            if show_close {
                close_rect.left() - 2.0
            } else {
                close_rect.right()
            },
            |speaker| speaker.left() - 2.0,
        );
        (
            Rect::from_center_size(pos2(right - 7.0, rect.center().y), vec2(14.0, 11.0)),
            pane,
        )
    });
    let title_x = rect.min.x + 34.0;
    let title_end = pane_badge
        .map(|(badge, _)| badge.left())
        .or(speaker.map(|speaker| speaker.left()))
        .unwrap_or(close_rect.left())
        .min(close_rect.left());
    let title_width = (title_end - title_x - 4.0).max(0.0);
    let mut title = egui::text::LayoutJob::simple_singleline(
        style.title.to_owned(),
        FontId::proportional(13.5),
        text_color,
    );
    title.wrap = egui::text::TextWrapping::truncate_at_width(title_width);
    let title = painter.layout_job(title);
    painter.galley(
        pos2(title_x, rect.center().y - title.size().y / 2.0),
        title,
        text_color,
    );

    if let (Some(speaker), Some((icon, tint))) = (speaker, status) {
        if let Some(button) = &mute {
            // Use this row's contrasting ink even on a custom accent colour.
            let hover = mute_hover(button, palette);
            if hover > 0.0 {
                painter.circle_filled(speaker.center(), 11.0, tint.gamma_multiply(0.12 * hover));
            }
            icons::draw_icon(painter, speaker.shrink(3.5), icon, tint);
            if button.has_focus() {
                icons::paint_focus(ui, palette, speaker, Tier::Control);
            }
        } else {
            icons::draw_icon(painter, speaker, icon, tint);
        }
    }
    if let Some((badge, (first, stacked))) = pane_badge {
        paint_split_badge(
            painter,
            badge,
            first,
            stacked,
            style.selected,
            palette,
            ink_muted,
        );
    }
    if show_close {
        icons::paint_icon_button(ui, &close_response, Icon::Close, 11.0, palette);
    }

    // The drop affordance, over everything else the row drew.
    match drop_at {
        Some(DropAt::Onto) => {
            glass::paint(
                ui.painter(),
                rect,
                palette,
                Glass::tier(Tier::Row)
                    .tint(palette.accent)
                    .strength(0.55)
                    .no_shadow(),
            );
        },
        Some(edge) => {
            let y = if edge == DropAt::Before {
                rect.min.y
            } else {
                rect.max.y
            };
            ui.painter().rect_filled(
                Rect::from_min_max(
                    pos2(rect.min.x + 6.0, y - 1.0),
                    pos2(rect.max.x - 6.0, y + 1.0),
                ),
                // The same caret, lying down.
                CornerRadius::same(1),
                palette.accent,
            );
        },
        None => {},
    }

    if style.dragging.is_none() && !on_mute {
        let response = response.on_hover_cursor(CursorIcon::PointingHand);
        match &style.preview {
            Some(preview) => {
                super::tab_preview::show(ui, &response, palette, favicon.as_ref(), preview);
            },
            None => {
                response.on_hover_text(style.url);
            },
        }
    }
    if frost.is_some() || select_t > 0.0 {
        let radius = f32::from(palette.radius(Tier::Row));
        crate::rim::touch(ui.painter(), rect, radius, palette.dark);
    }
    if let Some(frost) = frost {
        frost
            .unlit()
            .finish(ui, rect, crate::overlay_glass::Role::Tab);
    }
    out
}

/// Two panes in a rounded frame, the tab's own filled: in the accent for the
/// one in front, in the row's ink for the one beside it.
fn paint_split_badge(
    painter: &egui::Painter,
    badge: Rect,
    first: bool,
    stacked: bool,
    front: bool,
    palette: &Palette,
    ink: Color32,
) {
    let stroke = Stroke::new(1.2, ink);
    painter.rect_stroke(
        badge,
        CornerRadius::same(3),
        stroke,
        egui::StrokeKind::Inside,
    );
    let inner = badge.shrink(2.2);
    let half = if stacked {
        let mid = inner.center().y;
        if first {
            Rect::from_min_max(inner.min, pos2(inner.max.x, mid - 0.6))
        } else {
            Rect::from_min_max(pos2(inner.min.x, mid + 0.6), inner.max)
        }
    } else {
        let mid = inner.center().x;
        if first {
            Rect::from_min_max(inner.min, pos2(mid - 0.6, inner.max.y))
        } else {
            Rect::from_min_max(pos2(mid + 0.6, inner.min.y), inner.max)
        }
    };
    painter.rect_filled(
        half,
        CornerRadius::same(1),
        if front { palette.accent } else { ink },
    );
}

pub(super) fn tab_context_menu(
    response: &egui::Response,
    style: &TabRowStyle<'_>,
    actions: &mut Vec<UiAction>,
) {
    crate::overlay_glass::context_menu(response, |ui| {
        if style.web
            && ui
                .button(if style.pinned {
                    tr("chrome-unpin")
                } else {
                    tr("sidebar-pin-tab")
                })
                .clicked()
        {
            actions.push(UiAction::TogglePin(style.tab_id));
            ui.close();
        }
        if cfg!(servo_tab_mute) && style.web && ui.button(style.mute_label()).clicked() {
            actions.push(UiAction::ToggleTabMute(style.tab_id));
            ui.close();
        }
        if !style.pinned {
            crate::overlay_glass::submenu(ui, tr("sidebar-move-to-folder"), |ui| {
                for folder in &style.spaces[style.workspace].folders {
                    if Some(folder.id) != style.folder && ui.button(&folder.name).clicked() {
                        actions.push(UiAction::MoveTab {
                            tab: style.tab_id,
                            workspace: style.workspace,
                            index: style.spaces[style.workspace].tabs.len(),
                            folder: Some(folder.id),
                        });
                        ui.close();
                    }
                }
                if ui.button(tr("sidebar-new-folder")).clicked() {
                    actions.push(UiAction::NewFolder(Some(style.tab_id)));
                    ui.close();
                }
            });
            if style.folder.is_some() && ui.button(tr("sidebar-remove-from-folder")).clicked() {
                actions.push(UiAction::MoveTab {
                    tab: style.tab_id,
                    workspace: style.workspace,
                    index: style.spaces[style.workspace].tabs.len(),
                    folder: None,
                });
                ui.close();
            }
        }
        let mut targets = crate::state::tab_move_targets(style.spaces, style.workspace).peekable();
        if targets.peek().is_some() {
            crate::overlay_glass::submenu(ui, tr("sidebar-move-to-space"), |ui| {
                for (index, space) in targets {
                    if ui.button(&space.name).clicked() {
                        actions.push(UiAction::MoveTab {
                            tab: style.tab_id,
                            workspace: index,
                            index: space.tabs.len(),
                            folder: None,
                        });
                        ui.close();
                    }
                }
            });
        }
        if style.web && ui.button(tr("share-menu")).clicked() {
            actions.push(UiAction::Share(Some(style.tab_id), response.rect));
            ui.close();
        }
        match style.split {
            TabSplit::Offer => {
                if ui.button(tr("sidebar-open-in-split-view")).clicked() {
                    actions.push(UiAction::SplitWith(style.tab_id));
                    ui.close();
                }
            },
            TabSplit::Member | TabSplit::Beside => {
                let stacked = style.split_pane.is_some_and(|(_, stacked)| stacked);
                if ui.button(tr("split-swap")).clicked() {
                    actions.push(UiAction::SwapSplit);
                    ui.close();
                }
                let (label, to) = if stacked {
                    (tr("split-side-by-side"), false)
                } else {
                    (tr("split-stacked"), true)
                };
                if ui.button(label).clicked() {
                    actions.push(UiAction::StackSplit(to));
                    ui.close();
                }
                if ui.button(tr("sidebar-close-split-view")).clicked() {
                    actions.push(UiAction::EndSplit);
                    ui.close();
                }
            },
            TabSplit::No => {},
        }
        let close_label = if style.pinned {
            tr("sidebar-unload-pin")
        } else {
            tr("common-close")
        };
        if ui.button(close_label).clicked() {
            actions.push(UiAction::CloseTab(style.tab_id));
            ui.close();
        }
    });
}
