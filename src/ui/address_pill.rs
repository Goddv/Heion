//! The address pill, with separate connection and ad blocking controls.

use super::*;

/// `height` because the bar and the sidebar want different ones: in the bar it
/// sits in a row of 25pt buttons, and a 36pt pill beside those reads as
/// misaligned however well its centre lines up — it has 2pt of air where they
/// have seven, so it looks like it is falling out of the top of the window.
/// Where the notification bell sits, stashed by the address bar for the toast
/// stack to grow out of. The two are drawn at opposite ends of the frame.
pub(super) const BELL_ANCHOR: &str = "heion_bell_anchor";

#[derive(Clone, Copy)]
struct AddressPill {
    rect: Rect,
    focus: Id,
}

fn address_pill_id() -> Id {
    Id::unique("heion_address_pill_rect")
}

pub(super) fn clear_address_pill(ctx: &egui::Context) {
    ctx.data_mut(|data| data.remove::<AddressPill>(address_pill_id()));
}

/// Where the address field was last drawn, if it was.
pub(crate) fn address_pill_rect(ctx: &egui::Context) -> Option<Rect> {
    ctx.data(|data| {
        data.get_temp::<AddressPill>(address_pill_id())
            .map(|pill| pill.rect)
    })
}

/// F6 enters the visible toolbar without opening a menu or changing a site.
pub(crate) fn focus_address_controls(ctx: &egui::Context) -> bool {
    if ctx.text_edit_focused() || egui::Popup::is_any_open(ctx) {
        return false;
    }
    let Some(pill) = ctx.data(|data| data.get_temp::<AddressPill>(address_pill_id())) else {
        return false;
    };
    ctx.memory_mut(|memory| memory.request_focus(pill.focus));
    true
}

pub(super) fn draw_address_pill(
    ui: &mut Ui,
    chrome: &mut ChromeContext,
    actions: &mut Vec<UiAction>,
    height: f32,
) {
    let palette = chrome.palette;
    let ctx = ui.ctx().clone();
    let loading = chrome
        .browser
        .active_tab()
        .map(|tab| tab.loading)
        .unwrap_or_default();

    let pill_id = ui.scope_id().with("heion_address_pill");

    let (pill_rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
    let radius = palette.rounding(Tier::Field, pill_rect);
    let docked_glass = chrome
        .native_glass
        .sidebar
        .is_some_and(|sidebar| sidebar.contains_rect(pill_rect))
        && !chrome.native_glass.sidebar_captured
        && palette.translucency == theme::Translucency::LiquidGlass;
    let material = (!docked_glass).then(|| crate::overlay_glass::Surface::begin(ui));
    if docked_glass {
        chrome.native_glass.address = Some((pill_rect, radius));
    } else if material
        .as_ref()
        .is_some_and(|surface| !surface.is_native())
    {
        ui.painter().rect_filled(pill_rect, radius, palette.surface);
    }
    // The system's own glass is lit as it is finished.
    if material.as_ref().is_none_or(|surface| !surface.is_native()) {
        crate::rim::touch(ui.painter(), pill_rect, radius, palette.dark);
    }
    let engaged = ctx.animate_bool_with_time(
        pill_id.with("glow"),
        ui.rect_contains_pointer(pill_rect) || chrome.browser.command_bar.is_some(),
        palette.material.animation,
    );
    let edge = theme::mix(palette.border, palette.accent_ink(), engaged);
    ui.painter().rect_stroke(
        pill_rect,
        radius,
        Stroke::new(1.0, edge),
        StrokeKind::Inside,
    );
    let radius = radius as u8;

    let devices = capture::live_devices(chrome.browser);
    let compact = devices.is_some() && pill_rect.width() < 240.;
    let inset = if compact { 6. } else { 12. };
    let mut inner = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(pill_rect.shrink2(vec2(inset, 0.0)))
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
    );
    // The New Tab page already has a large search field and engine picker.
    // Give it a page title in the wide toolbar, like the other built-in
    // pages. Keep the search prompt when the field lives in the sidebar.
    let empty = chrome.browser.address_bar().is_empty();
    let new_tab = empty
        && chrome
            .browser
            .active_tab()
            .is_some_and(|tab| tab.kind == TabKind::NewTab)
        && toolbar::available(&ctx, chrome);
    let engine = (empty && !new_tab).then_some(chrome.settings.search_engine);
    let (icon, tint, hint) = if new_tab {
        (Icon::Apps, palette.text_muted, "")
    } else if empty {
        (Icon::Search, palette.text_muted, "")
    } else {
        let tab = chrome.browser.active_tab();
        // A trouble page says what it is, in its own colour. The badge is the
        // one part of the chrome that reports on the page rather than on the
        // browser, and a globe beside `heion://certificate` is it reporting
        // the opposite of the truth.
        if let Some(crate::state::TabKind::Trouble(trouble)) = tab.map(|tab| tab.kind) {
            let hint: &str = match trouble {
                crate::trouble::Trouble::Unsupported => {
                    tr("chrome-the-engine-cannot-render-this-page")
                },
                crate::trouble::Trouble::Offline => tr("common-offline"),
                crate::trouble::Trouble::Certificate => {
                    tr("chrome-the-certificate-does-not-match-this-site")
                },
                crate::trouble::Trouble::NotFound => tr("chrome-nothing-answered-at-this-address"),
                crate::trouble::Trouble::Unreachable => tr("chrome-the-site-did-not-answer"),
                crate::trouble::Trouble::Crashed => tr("chrome-the-engine-fell-over-on-this-page"),
            };
            (trouble.icon(), trouble.badge_tint(&palette), hint)
        } else {
            let url = tab.map_or("", |tab| tab.url.as_str());
            match connection_kind(url) {
                Connection::Secure => (
                    Icon::Lock,
                    palette.text_muted,
                    tr("chrome-encrypted-connection"),
                ),
                Connection::Plain => (
                    Icon::Warning,
                    theme::mix(palette.text_muted, palette.warning, 0.75),
                    tr("chrome-not-encrypted-anyone-on-the-network-can"),
                ),
                Connection::Loopback => (
                    Icon::Info,
                    palette.text_muted,
                    tr("chrome-loopback-connection"),
                ),
                Connection::File => (
                    Icon::Folder,
                    palette.text_muted,
                    tr("chrome-a-file-on-this-computer"),
                ),
                Connection::Internal => (Icon::Info, palette.text_muted, tr("chrome-heion-page")),
                Connection::Other => (Icon::Globe, palette.text_muted, ""),
            }
        }
    };
    // The page's zoom, when it is not at actual size: a figure at the end
    // of the pill that opens into − and + buttons, a field to type a level
    // into, and a way back to actual size. Opening, the badge, the bell and
    // the reader fade out and close up their room, so the address slides
    // over and stays readable beside the controls; they come back as it
    // shuts.
    let zoom_id = pill_id.with("zoom");
    if devices.is_some() {
        inner.spacing_mut().item_spacing.x = if compact { 3. } else { 5. };
    }
    let zoom = ZoomPill::new(&inner, zoom_id, chrome.page_zoom, &palette, compact);
    let zoom_open = zoom.as_ref().map_or(0.0, |zoom| zoom.open_t);
    let zoom_width = zoom.as_ref().map_or(0., |zoom| zoom.width(&inner));
    let fading_group = |inner: &mut Ui| {
        let mut group = inner.new_child(
            egui::UiBuilder::new()
                .max_rect(inner.available_rect_before_wrap())
                .layout(egui::Layout::left_to_right(egui::Align::Center)),
        );
        if zoom_open > 0.0 {
            group.multiply_opacity(1.0 - zoom_open);
            if zoom_open > 0.5 {
                group.disable();
            }
        }
        group
    };
    let mut lead = fading_group(&mut inner);
    let advance = |inner: &mut Ui, group: &Ui| {
        let width = group.min_rect().width();
        if width > 0. {
            inner.add_space(((width + group.spacing().item_spacing.x) * (1. - zoom_open)).round());
        }
    };
    // Clip the fading badges before they slide under the live indicator.
    if devices.is_some() && zoom_open > 0. {
        let width = if hint.is_empty() { 22. } else { 47. };
        let mut clip = lead.clip_rect();
        clip.max.x = clip
            .max
            .x
            .min(lead.max_rect().left() + width * (1. - zoom_open));
        lead.set_clip_rect(clip);
    }
    let badge = Rect::from_center_size(
        pos2(lead.max_rect().min.x + 8.0, pill_rect.center().y),
        vec2(15.0, 15.0),
    );
    match engine {
        Some(engine) => crate::engines::paint(lead.painter(), badge.expand(0.5), engine, 1.0),
        None => icons::draw_icon(lead.painter(), badge, icon, tint),
    }
    let mut site_info = None;
    if !hint.is_empty() {
        let response = lead.interact(badge.expand(5.0), pill_id.with("security"), Sense::click());
        if response.enabled() {
            site_info = Some(response.id);
        }
        if response.hovered() {
            let under = badge.expand(4.5);
            lead.painter().rect_filled(
                under,
                palette.rounding(Tier::Pill, under),
                palette.surface_hover,
            );
            icons::draw_icon(lead.painter(), badge, icon, tint);
        }
        if response.has_focus() {
            icons::paint_focus(&lead, &palette, response.rect, Tier::Pill);
        }
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, hint));
        let response = response
            .on_hover_cursor(CursorIcon::PointingHand)
            .on_hover_text(hint);
        let url = chrome
            .browser
            .active_tab()
            .map(|tab| tab.url.clone())
            .unwrap_or_default();
        let popup = egui::Popup::menu(&response)
            .gap(8.0)
            .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside);
        let certificate = chrome.certificate.clone();
        let origin = crate::site_permissions::origin_of(&url);
        // A private window goes by no saved answer, and saves none.
        let private = chrome.browser.workspaces[chrome.browser.active_workspace].private;
        let permissions: Vec<_> = origin
            .as_deref()
            .filter(|_| !private)
            .map(|origin| {
                chrome
                    .site_permissions
                    .for_origin(origin)
                    .map(|grant| (grant.kind, grant.decision))
                    .collect()
            })
            .unwrap_or_default();
        let site = crate::site_compat::site_of(&url);
        let identity = site
            .as_deref()
            .and_then(|site| chrome.site_compat.identity(site));
        let compat_default = chrome.settings.user_agent_compat;
        let height = (ui.ctx().content_rect().height() - 112.).clamp(144., 620.);
        crate::overlay_glass::popup(popup, ui.ctx(), |ui| {
            ui.set_width(310.);
            egui::ScrollArea::vertical()
                .max_height(height)
                .show(ui, |ui| {
                    connection_panel(
                        ui,
                        &palette,
                        (&url, certificate),
                        (icon, tint, hint),
                        (origin.as_deref(), &permissions),
                        actions,
                    );
                    if let Some(site) = &site {
                        site_compat_rows(ui, &palette, site, identity, compat_default, actions);
                    }
                });
        });
    }
    lead.add_space(22.0);
    // Keep the shield beside the connection badge in both layouts. It
    // shares the same fade and hit testing when the zoom controls expand.
    if !hint.is_empty() {
        settings_page::protection_button(&mut lead, chrome, actions);
    }
    // Keep devices in a separate, fully interactive slot throughout zoom.
    let live = devices.map(|devices| {
        advance(&mut inner, &lead);
        let id = capture::menu(
            &mut inner,
            chrome.browser,
            chrome.settings.space_colour,
            devices,
            &palette,
            actions,
        );
        lead = fading_group(&mut inner);
        id
    });
    let room_for_tool = |group: &Ui| {
        // Preserve the address target beside the 27pt bell and reader buttons.
        live.is_none()
            || group.available_width()
                >= zoom_width + 27. + 2. * group.spacing().item_spacing.x + 24.
    };

    // ── The bell, beside the security badge, and only once a page has
    // actually raised something. A permanently dead bell is furniture.
    //
    // A laid-out widget rather than a painted one, so the address field's
    // available width already accounts for it. That is what keeps it inside
    // the glass: at the other end it had to share the spinner's reserved slot
    // and hung 21pt outside the pill whenever a page was loading.
    if chrome.notifications.count > 0 && room_for_tool(&lead) {
        let count = chrome.notifications.count;
        let response = icons::icon_button(
            &mut lead,
            if chrome.notifications.open {
                Icon::BellRinging
            } else {
                Icon::Bell
            },
            15.0,
            &palette,
            true,
        );
        let label = if chrome.notifications.open {
            tr("chrome-hide-notifications").to_owned()
        } else {
            crate::l10n::message("chrome-notification-count", [("count", count.into())])
        };
        response.widget_info(|| {
            egui::WidgetInfo::labeled(egui::Role::Button, response.enabled(), &label)
        });
        // Where the toasts grow from. Stashed rather than returned because the
        // stack is drawn much later, over the content, by which point this Ui
        // is long gone.
        ctx.data_mut(|data| data.insert_temp(Id::unique(BELL_ANCHOR), response.rect));

        if count > 1 {
            // A count, sat on the bell's shoulder.
            let badge = Rect::from_center_size(
                pos2(
                    response.rect.center().x + 6.0,
                    response.rect.center().y - 5.0,
                ),
                vec2(13.0, 13.0),
            );
            lead.painter()
                .circle_filled(badge.center(), badge.width() / 2.0, palette.accent);
            lead.painter().text(
                badge.center(),
                Align2::CENTER_CENTER,
                if count > 9 {
                    "9+".to_owned()
                } else {
                    count.to_string()
                },
                FontId::proportional(8.5),
                palette.bg,
            );
        }

        if response.on_hover_text(label).clicked() {
            actions.push(UiAction::ToggleNotifications);
        }
    } else {
        // Nothing to anchor to any more, so the next toast starts from wherever
        // the bell will actually be rather than where it last was.
        ctx.data_mut(|data| data.remove::<Rect>(Id::unique(BELL_ANCHOR)));
    }

    // Quiet Mode: the article alone. Lit while the page is in it.
    if let Some(quiet) = chrome.quiet
        && room_for_tool(&lead)
    {
        let response = icons::icon_button(&mut lead, Icon::BookOpen, 15.0, &palette, true);
        let label = if quiet {
            tr("chrome-leave-quiet")
        } else {
            tr("chrome-enter-quiet")
        };
        if quiet {
            lead.painter().rect_filled(
                response.rect.expand(2.0),
                palette.corner(Tier::Control),
                palette.accent.gamma_multiply(0.18),
            );
            icons::draw_icon(
                lead.painter(),
                Rect::from_center_size(response.rect.center(), vec2(15.0, 15.0)),
                Icon::BookOpen,
                palette.accent_ink(),
            );
        }
        response.widget_info(|| {
            egui::WidgetInfo::selected(egui::Role::Button, response.enabled(), quiet, label)
        });
        let key = if cfg!(target_os = "macos") {
            "⇧⌘R"
        } else {
            "F9"
        };
        if response.on_hover_text(format!("{label}  {key}")).clicked() {
            actions.push(UiAction::ToggleQuiet);
        }
    }

    // The static grid belongs to the field. Let a click on it open the
    // command bar too, without covering an interactive badge or the bell.
    if !new_tab || live.is_some() || chrome.notifications.count > 0 || chrome.quiet.is_some() {
        advance(&mut inner, &lead);
    }

    let right_inset = zoom.as_ref().map_or(0.0, |zoom| {
        inner.spacing_mut().item_spacing.x *= zoom.visibility;
        zoom_width + inner.spacing().item_spacing.x
    });
    let width = (inner.available_width() - right_inset).max(1.0);
    let address = chrome.browser.address_bar();
    // A built-in page reads by its name, the way the sidebar already shows
    // it, rather than as a `heion://` address nobody typed.
    let site = pill_site(address).or_else(|| {
        address
            .starts_with("heion://")
            .then(|| chrome.browser.active_tab().map(|tab| tab.title.clone()))
            .flatten()
            .filter(|title| !title.is_empty())
    });
    let label = if new_tab {
        tr("common-new-tab")
    } else if empty {
        tr("chrome-search-or-url")
    } else {
        site.as_deref().unwrap_or(address)
    };
    // Keep the title centred in the pill as tools appear on either side.
    // In the sidebar, slide it just enough to clear those controls. The
    // entire space between the tools still opens the address editor.
    let (field, result) = inner.allocate_exact_size(vec2(width, height - 4.0), Sense::click());
    if ui.is_enabled() && ui.clip_rect().contains_rect(pill_rect) {
        // Tab moves from site info to the shield and then live devices.
        // When zoom hides the site controls, F6 goes straight to devices.
        let pill = AddressPill {
            rect: pill_rect,
            focus: site_info.or(live).unwrap_or(result.id),
        };
        ctx.data_mut(|data| data.insert_temp(address_pill_id(), pill));
    }
    result.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, result.enabled(), label));
    let mut job = egui::text::LayoutJob::simple_singleline(
        label.to_owned(),
        FontId::proportional(13.),
        palette.text,
    );
    let text_area = field.shrink2(vec2(4., 0.));
    if text_area.width() > 0. {
        job.wrap = egui::text::TextWrapping::truncate_at_width(text_area.width());
        let title = inner.painter().layout_job(job);
        let mut pos = pill_rect.center() - title.size() * 0.5;
        pos.x = pos
            .x
            .min(text_area.right() - title.size().x)
            .max(text_area.left());
        inner
            .painter()
            .with_clip_rect(inner.clip_rect().intersect(text_area))
            .galley(pos, title, palette.text);
    }
    let result = result.on_hover_cursor(CursorIcon::PointingHand);
    if result.has_focus() {
        icons::paint_focus(&inner, &palette, result.rect, Tier::Field);
    }
    let tooltip = if empty {
        tr("chrome-search-or-enter-an-address")
    } else {
        address
    };
    if result.on_hover_text(tooltip).clicked() {
        actions.push(UiAction::OpenCommand(CommandMode::CurrentTab));
    }
    if let Some(zoom) = zoom {
        zoom.show(&mut inner, &palette, actions);
    }
    if loading {
        {
            // A strip along the pill's foot, the whole width of it, rather
            // than a spinner in a slot at the end of the text. The strip is
            // the pill's own outline cut to its bottom few points, so it bends
            // round the rounded corners instead of poking out past them.
            const STRIP: f32 = 2.5;
            let band = Rect::from_min_max(
                pos2(pill_rect.min.x, pill_rect.max.y - STRIP),
                pill_rect.max,
            );
            let painter = ui.painter().with_clip_rect(band.intersect(ui.clip_rect()));
            painter.rect_filled(pill_rect, radius, palette.accent.gamma_multiply(0.18));
            let width = pill_rect.width() * 0.35;
            // The sweep runs only where someone can see it move: not with
            // motion turned off, and not in a window in the background, where
            // a load that stalls would otherwise keep the GPU busy for
            // nothing. Either way the lit part waits at the start of the
            // strip, still saying the page is loading.
            let moving = palette.material.animation > 0.0 && ctx.input(|input| input.focused);
            let eased = if moving {
                let phase = (ctx.input(|input| input.time) % SWEEP_PERIOD) / SWEEP_PERIOD;
                let t = phase as f32;
                t * t * (3.0 - 2.0 * t)
            } else {
                width / (pill_rect.width() + width)
            };
            let x = pill_rect.min.x - width + (pill_rect.width() + width) * eased;
            let lit = Rect::from_min_max(pos2(x, band.min.y), pos2(x + width, band.max.y));
            ui.painter()
                .with_clip_rect(band.intersect(lit).intersect(ui.clip_rect()))
                .rect_filled(pill_rect, radius, palette.accent);
            if moving {
                // Nothing else is going to wake us to move it.
                ctx.request_repaint();
            }
        }
    }
    if let Some(material) = material {
        material.finish(ui, pill_rect, crate::overlay_glass::Role::Field);
    }
}

/// The zoom figure at the end of the address pill, closed or opened into
/// its controls.
///
/// Closed, it is a small pill holding the figure. Opening, that pill
/// becomes the inner one: it narrows to the figure and its reset while the
/// track grows round it, and − and + come in at the track's two ends.
struct ZoomPill {
    id: Id,
    /// The figure, as the closed pill shows it.
    label: String,
    /// How far open, 0 to 1.
    open_t: f32,
    /// At actual size the closed badge and its gap fade away together.
    visibility: f32,
    open: bool,
    /// During capture the narrow sidebar only fits a compact zoom badge.
    detached: bool,
}

fn page_pressed_id() -> Id {
    Id::unique("heion_page_pressed")
}

/// The page was clicked: what a click elsewhere closes in the chrome
/// closes, though egui saw no click.
pub(crate) fn note_page_pressed(ctx: &egui::Context) {
    ctx.data_mut(|data| data.insert_temp(page_pressed_id(), true));
    super::tab_volume::close(ctx);
}

/// The zoom pill's measurements.
mod zoom_pill {
    /// The track's height; the inner pill is three points in all round.
    pub(super) const HEIGHT: f32 = 24.0;
    pub(super) const INSET: f32 = 3.0;
    /// − and +, each a square at its end of the track.
    pub(super) const BUTTON: f32 = 24.0;
    pub(super) const ICON: f32 = 11.0;
    /// Inside the inner pill: room before the figure, the space between
    /// the figure and its sign, and the reset button at the far end.
    pub(super) const PAD: f32 = 9.0;
    pub(super) const GAP: f32 = 4.0;
    pub(super) const RESET: f32 = 20.0;
    /// The closed pill's room either side of the figure.
    pub(super) const CLOSED_PAD: f32 = 8.0;
    pub(super) const FONT: f32 = 11.5;
}

impl ZoomPill {
    fn new(ui: &Ui, id: Id, page_zoom: f32, palette: &Palette, detached: bool) -> Option<Self> {
        if detached {
            ui.ctx().data_mut(|data| {
                data.remove::<bool>(id);
                data.remove::<String>(id.with("typed"));
            });
            return zoom_label(page_zoom).map(|label| Self {
                label,
                id,
                open_t: 0.,
                visibility: 1.,
                open: false,
                detached,
            });
        }
        let open = ui
            .ctx()
            .data(|data| data.get_temp::<bool>(id))
            .unwrap_or(false);
        // Finish folding even at 100%, or the next zoom inherits the
        // expanded controls and briefly hides the connection badge.
        let open_t = glass::ease_out(ui.ctx().animate_bool_with_time(
            id.with("open"),
            open,
            palette.material.animation * 1.3,
        ));
        let label = zoom_label(page_zoom);
        let visibility = if label.is_none() && !open {
            // Let the buttons finish fading before shrinking the badge.
            (2.0 * open_t).min(1.0)
        } else {
            1.0
        };
        if visibility == 0.0 {
            return None;
        }
        Some(Self {
            id,
            label: label.unwrap_or_else(|| "100%".to_owned()),
            open_t,
            visibility,
            open,
            detached,
        })
    }

    fn set_open(&self, ctx: &egui::Context, open: bool) {
        ctx.data_mut(|data| data.insert_temp(self.id, open));
    }

    /// How wide the pill will be this frame, for the address beside it.
    fn width(&self, ui: &Ui) -> f32 {
        let typed = self.typed(ui.ctx());
        self.layout(ui, &typed).2
    }

    /// What has been typed into the level, or the level itself. Kept
    /// apart from the figure, which moves under it as the page zooms.
    fn typed(&self, ctx: &egui::Context) -> String {
        ctx.data(|data| data.get_temp::<String>(self.id.with("typed")))
            .unwrap_or_else(|| self.label.trim_end_matches('%').to_owned())
    }

    /// The figure's width, the sign's width, and the whole pill's width at
    /// this point in the opening.
    fn layout(&self, ui: &Ui, typed: &str) -> (f32, f32, f32) {
        use zoom_pill::*;
        let font = FontId::proportional(FONT);
        let measure = |text: &str| {
            ui.painter()
                .layout_no_wrap(text.to_owned(), font.clone(), Color32::WHITE)
                .size()
                .x
        };
        let number = measure(typed)
            .max(measure(self.label.trim_end_matches('%')))
            .max(measure("0"));
        let sign = measure("%");
        let closed = number
            + sign
            + if self.detached {
                CLOSED_PAD
            } else {
                2. * CLOSED_PAD
            };
        let inner = PAD + number + GAP + sign + RESET + INSET;
        let open = 2.0 * BUTTON + inner + 2.0 * INSET;
        let width = closed + (open - closed) * self.open_t;
        (number, sign, width * self.visibility)
    }

    fn show(self, ui: &mut Ui, palette: &Palette, actions: &mut Vec<UiAction>) {
        use zoom_pill::*;
        let ctx = ui.ctx().clone();
        // Taken every frame, so a click on the page before the pill opened
        // cannot close it the moment it does.
        let page_pressed = ctx
            .data_mut(|data| data.remove_temp::<bool>(page_pressed_id()))
            .unwrap_or(false);
        let typed_id = self.id.with("typed");
        let mut typed = self.typed(&ctx);
        let (number_width, sign_width, width) = self.layout(ui, &typed);
        let t = self.open_t;
        let sense = if self.open || self.visibility < 1.0 {
            Sense::hover()
        } else {
            Sense::click()
        };
        let (rect, response) = ui.allocate_exact_size(vec2(width, HEIGHT), sense);
        let mid = rect.center().y;
        let mut painter = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
        painter.multiply_opacity(self.visibility);
        // − + and reset show only over the second half of the opening, once
        // the track has made room for them, so nothing overlaps on the way.
        let buttons = ((t - 0.5) * 2.0).clamp(0.0, 1.0);

        // The track, which only exists once the pill opens.
        if t > 0.0 {
            painter.rect_filled(rect, HEIGHT / 2.0, palette.surface_hover.gamma_multiply(t));
        }

        // The inner pill: closed, the whole thing; open, the figure and its
        // reset between − and +. Its colour moves from the closed pill's to
        // a lighter one that stands off the track.
        let inner_open_width = PAD + number_width + GAP + sign_width + RESET + INSET;
        let inner_open =
            Rect::from_center_size(rect.center(), vec2(inner_open_width, HEIGHT - 2.0 * INSET));
        let inner = Rect::from_min_max(
            rect.min + (inner_open.min - rect.min) * t,
            rect.max + (inner_open.max - rect.max) * t,
        );
        let closed_fill = if response.hovered() {
            palette.surface_hover
        } else {
            palette.surface_hover.gamma_multiply(0.6)
        };
        let open_fill = theme::mix(palette.surface_hover, palette.text, 0.14);
        painter.rect_filled(
            inner,
            inner.height() / 2.0,
            theme::mix(closed_fill, open_fill, t),
        );

        // The figure travels from the middle of the closed pill to the
        // start of the inner one, and its sign moves off it.
        let font = FontId::proportional(FONT);
        let gap = GAP * t;
        let text_width = number_width + gap + sign_width;
        let text_x = inner.center().x - text_width / 2.0
            + ((inner.min.x + PAD) - (inner.center().x - text_width / 2.0)) * t;
        let number_rect =
            Rect::from_min_size(pos2(text_x, mid - HEIGHT / 2.0), vec2(number_width, HEIGHT));
        let editing = self.open && t >= 1.0;
        let mut field = None;
        if editing {
            // Exactly one line tall on the midline: egui would otherwise
            // grow the field to its minimum control height, downwards.
            let line = ui.fonts_mut(|fonts| fonts.row_height(&font));
            // Its right edge is the figure's, so the sign keeps its gap.
            let field_rect = Rect::from_min_max(
                pos2(number_rect.min.x - 2.0, mid - line / 2.0),
                pos2(number_rect.max.x, mid + line / 2.0),
            );
            let mut row = ui.new_child(egui::UiBuilder::new().max_rect(rect));
            row.spacing_mut().interact_size.y = 0.0;
            field = Some(
                row.put(
                    field_rect,
                    egui::TextEdit::singleline(&mut typed)
                        .id(self.id.with("field"))
                        .align(egui::Align2::RIGHT_CENTER)
                        .margin(egui::Margin::ZERO)
                        .min_size(field_rect.size())
                        .desired_width(field_rect.width())
                        .font(font.clone())
                        .text_color(palette.text)
                        .frame(egui::Frame::NONE)
                        .char_limit(4),
                ),
            );
        } else {
            painter.text(
                pos2(number_rect.max.x, mid),
                Align2::RIGHT_CENTER,
                self.label.trim_end_matches('%'),
                font.clone(),
                palette.text,
            );
        }
        painter.text(
            pos2(number_rect.max.x + gap, mid),
            Align2::LEFT_CENTER,
            "%",
            font,
            theme::mix(palette.text, palette.text_muted, t),
        );

        if !self.open {
            if self.visibility < 1.0 {
                return;
            }
            if response.has_focus() {
                icons::paint_focus(ui, palette, rect, Tier::Control);
            }
            let hint =
                crate::l10n::message("chrome-zoom-adjust", [("zoom", self.label.clone().into())]);
            response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &hint));
            let response = response
                .on_hover_cursor(CursorIcon::PointingHand)
                .on_hover_text(hint);
            if self.detached {
                // Reuse the editor below the pill instead of letting it grow
                // over the device control or the address on a narrow sidebar.
                let popup = egui::Popup::menu(&response)
                    .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside);
                crate::overlay_glass::popup(popup, &ctx, |ui| {
                    let editor = Self {
                        id: self.id.with("controls"),
                        open_t: 1.,
                        open: true,
                        detached: false,
                        ..self
                    };
                    ui.set_width(editor.width(ui));
                    editor.show(ui, palette, actions);
                });
                return;
            }
            if response.clicked() {
                self.set_open(&ctx, true);
                ctx.data_mut(|data| data.remove::<String>(typed_id));
                ctx.request_repaint();
            }
            // While it folds up, − + and reset fade out where they are.
            if buttons > 0.0 {
                let fade = palette.text_muted.gamma_multiply(buttons);
                for (icon, x) in [
                    (Icon::Minus, rect.min.x + INSET + BUTTON / 2.0),
                    (Icon::Reset, inner.max.x - INSET - RESET / 2.0),
                    (Icon::Plus, rect.max.x - INSET - BUTTON / 2.0),
                ] {
                    icons::draw_icon(
                        &painter,
                        Rect::from_center_size(pos2(x, mid), egui::Vec2::splat(ICON)),
                        icon,
                        fade,
                    );
                }
            }
            return;
        }

        // − and + at the ends of the track, the reset at the end of the
        // inner pill; all of them come in as it opens.
        let mut controls = ui.new_child(egui::UiBuilder::new().max_rect(rect));
        controls.set_clip_rect(rect.intersect(ui.clip_rect()));
        controls.multiply_opacity(buttons);
        let button = |ui: &mut Ui, centre: f32, size: f32, icon: Icon, name: &str, key: &str| {
            let slot = Rect::from_center_size(pos2(centre, mid), vec2(size, HEIGHT));
            let response = ui.interact(slot, self.id.with(key), Sense::click());
            icons::paint_icon_button(ui, &response, icon, ICON, palette);
            response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name));
            response.on_hover_text(name).clicked()
        };
        if button(
            &mut controls,
            rect.min.x + INSET + BUTTON / 2.0,
            BUTTON,
            Icon::Minus,
            tr("menu-zoom-out"),
            "out",
        ) {
            actions.push(UiAction::Zoom(crate::app::ZoomStep::Out));
        }
        if button(
            &mut controls,
            inner.max.x - INSET - RESET / 2.0,
            RESET,
            Icon::Reset,
            tr("menu-actual-size"),
            "reset",
        ) {
            actions.push(UiAction::Zoom(crate::app::ZoomStep::Reset));
        }
        if button(
            &mut controls,
            rect.max.x - INSET - BUTTON / 2.0,
            BUTTON,
            Icon::Plus,
            tr("menu-zoom-in"),
            "in",
        ) {
            actions.push(UiAction::Zoom(crate::app::ZoomStep::In));
        }

        let field_focused = field.as_ref().is_some_and(egui::Response::has_focus);
        if let Some(field) = field {
            let current = self.label.trim_end_matches('%');
            field.widget_info(|| {
                egui::WidgetInfo::text_edit(true, current, &typed, tr("chrome-zoom-level"))
            });
            if field.changed() {
                ctx.data_mut(|data| data.insert_temp(typed_id, typed.clone()));
            }
            if field.lost_focus() && ctx.input(|input| input.key_pressed(egui::Key::Enter)) {
                if let Some(level) = parse_zoom(&typed) {
                    actions.push(UiAction::SetZoom(level));
                }
                ctx.data_mut(|data| data.remove::<String>(typed_id));
            } else if !field.has_focus() && !field.changed() {
                ctx.data_mut(|data| data.remove::<String>(typed_id));
            }
        }

        // A click anywhere else, the page included, or Escape, folds it
        // back up.
        let pressed_outside = page_pressed
            || ctx.input(|input| {
                input.pointer.any_pressed()
                    && input
                        .pointer
                        .interact_pos()
                        .is_some_and(|pos| !rect.contains(pos))
            });
        let escape = !field_focused && ctx.input(|input| input.key_pressed(egui::Key::Escape));
        if pressed_outside || escape {
            self.set_open(&ctx, false);
            ctx.data_mut(|data| data.remove::<String>(typed_id));
            ctx.request_repaint();
        }
    }
}

/// A zoom level typed into the pill, as a fraction: "150", "150%" and
/// " 90 " all read. Kept within what the engine allows.
pub(super) fn parse_zoom(text: &str) -> Option<f32> {
    let percent: f32 = text.trim().trim_end_matches('%').trim().parse().ok()?;
    (percent.is_finite() && percent > 0.0).then(|| (percent / 100.0).clamp(0.1, 10.0))
}

/// The zoom figure the pill shows, or nothing at actual size.
pub(super) fn zoom_label(page_zoom: f32) -> Option<String> {
    let percent = (page_zoom * 100.0).round();
    (percent.is_finite() && percent > 0.0 && percent != 100.0).then(|| format!("{percent}%"))
}

/// What the connection to the page in front is: secure or not, and for a
/// secure one the TLS it agreed and the certificate it showed.
pub(super) fn connection_panel(
    ui: &mut Ui,
    palette: &Palette,
    (url, certificate): (&str, Option<crate::site_security::Lookup>),
    (icon, tint, hint): (Icon, Color32, &str),
    (origin, permissions): (
        Option<&str>,
        &[(
            crate::site_permissions::Kind,
            crate::site_permissions::Decision,
        )],
    ),
    actions: &mut Vec<UiAction>,
) {
    use crate::site_security::Lookup;
    ui.set_width(300.0);
    let parsed = url::Url::parse(url).ok();
    let kind = connection_kind(url);
    let secure = kind == Connection::Secure;
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(vec2(30.0, 30.0), Sense::hover());
        ui.painter()
            .circle_filled(rect.center(), 15.0, tint.gamma_multiply(0.16));
        icons::draw_icon(
            ui.painter(),
            Rect::from_center_size(rect.center(), vec2(16.0, 16.0)),
            if secure { Icon::ShieldCheck } else { icon },
            if secure { palette.success } else { tint },
        );
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 1.0;
            ui.label(
                RichText::new(match kind {
                    Connection::Secure => tr("connection-secure"),
                    Connection::Loopback => tr("connection-loopback"),
                    Connection::File => tr("connection-local-file"),
                    Connection::Internal => tr("connection-internal"),
                    Connection::Plain | Connection::Other => tr("connection-not-secure"),
                })
                .size(13.5)
                .strong()
                .color(palette.text),
            );
            if let Some(host) = parsed.as_ref().and_then(|url| url.host_str()) {
                ui.label(RichText::new(host).size(12.0).color(palette.text_muted));
            }
        });
    });
    ui.add_space(4.0);
    ui.label(RichText::new(hint).size(12.0).color(palette.text_muted));
    if let Some(origin) = origin
        && !permissions.is_empty()
    {
        site_permissions_rows(ui, palette, origin, permissions, actions);
    }
    let Some((host, port)) = crate::site_security::site(url) else {
        return;
    };
    ui.add_space(6.0);
    ui.separator();
    ui.label(
        RichText::new(tr("connection-certificate"))
            .size(11.5)
            .color(palette.text_muted),
    );
    let row = |ui: &mut Ui, label: &str, value: &str| {
        ui.horizontal_top(|ui| {
            ui.add_sized(
                vec2(92.0, 16.0),
                egui::Label::new(RichText::new(label).size(12.0).color(palette.text_muted)),
            );
            ui.add(egui::Label::new(RichText::new(value).size(12.0).color(palette.text)).wrap());
        });
    };
    // Asked for the first time the panel is open for this site. The
    // handshake runs outside the chrome; until it answers, this is Pending.
    let answer = certificate.unwrap_or_else(|| {
        actions.push(UiAction::LookUpCertificate { host, port });
        Lookup::Pending
    });
    match answer {
        Lookup::Pending => {
            ui.horizontal(|ui| {
                ui.add(egui::Spinner::new().size(12.0).color(palette.accent_ink()));
                ui.label(
                    RichText::new(tr("connection-checking"))
                        .size(12.0)
                        .color(palette.text_muted),
                );
            });
        },
        Lookup::Ready(details) => {
            row(ui, tr("connection-issued-to"), &details.subject);
            row(ui, tr("connection-issued-by"), &details.issuer);
            row(
                ui,
                tr("connection-valid"),
                &format!("{} – {}", details.valid_from, details.valid_until),
            );
            row(ui, tr("connection-protocol"), &details.protocol);
            row(ui, tr("connection-cipher"), &details.cipher);
        },
        Lookup::NotPublic => {
            ui.label(
                RichText::new(tr("connection-certificate-not-public"))
                    .size(12.0)
                    .color(palette.text_muted),
            );
        },
        Lookup::Failed(why) => {
            ui.label(
                RichText::new(crate::l10n::message(
                    "connection-certificate-unavailable",
                    [("reason", why.into())],
                ))
                .size(12.0)
                .color(palette.text_muted),
            );
        },
    }
}

/// What the site is told this browser is, and a way to report it broken.
fn site_compat_rows(
    ui: &mut Ui,
    palette: &Palette,
    site: &str,
    identity: Option<crate::site_compat::Identity>,
    compat_default: bool,
    actions: &mut Vec<UiAction>,
) {
    use crate::site_compat::Identity;
    ui.add_space(6.0);
    ui.separator();
    ui.label(
        RichText::new(tr("connection-compatibility"))
            .size(11.5)
            .color(palette.text_muted),
    );
    let automatic = crate::l10n::message(
        "site-identity-automatic",
        [(
            "browser",
            if compat_default {
                Identity::Firefox.label()
            } else {
                Identity::Servo.label()
            }
            .into(),
        )],
    );
    // The choices laid out in the card, not in a dropdown: a dropdown is a
    // popup inside a popup, which egui takes for a submenu, so it neither
    // opened nor let the card close on a click outside it.
    ui.label(
        RichText::new(tr("connection-present-as"))
            .size(12.0)
            .color(palette.text_muted),
    );
    ui.add_space(2.0);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(4.0, 4.0);
        let chip = |ui: &mut Ui, chosen: bool, label: &str| {
            let text = RichText::new(label).size(12.0).color(if chosen {
                palette.accent_ink()
            } else {
                palette.text
            });
            let button = egui::Button::new(text)
                .corner_radius(palette.corner(Tier::Field))
                .fill(if chosen {
                    palette.accent.gamma_multiply(0.16)
                } else {
                    palette.surface_hover.gamma_multiply(0.6)
                })
                .stroke(Stroke::new(
                    1.0,
                    if chosen {
                        palette.accent.gamma_multiply(0.5)
                    } else {
                        Color32::TRANSPARENT
                    },
                ));
            let response = ui.add(button);
            response.widget_info(|| {
                egui::WidgetInfo::selected(egui::Role::RadioButton, true, chosen, label)
            });
            response.on_hover_cursor(CursorIcon::PointingHand).clicked() && !chosen
        };
        if chip(ui, identity.is_none(), &automatic) {
            actions.push(UiAction::SetSiteIdentity(site.to_owned(), None));
        }
        for choice in Identity::ALL {
            if chip(ui, identity == Some(choice), choice.label()) {
                actions.push(UiAction::SetSiteIdentity(site.to_owned(), Some(choice)));
            }
        }
    });
    ui.add_space(4.0);
    ui.add(
        egui::Label::new(
            RichText::new(tr("connection-present-as-detail"))
                .size(11.0)
                .color(palette.text_muted),
        )
        .wrap(),
    );
    ui.add_space(4.0);
    if crate::widgets::action_button(
        ui,
        palette,
        Icon::Bug,
        tr("connection-report-broken-site"),
        false,
    )
    .clicked()
    {
        actions.push(UiAction::ReportBrokenSite);
        ui.close();
    }
}

/// What this site may do, in the connection popover: every choice in view,
/// the same as in Settings.
fn site_permissions_rows(
    ui: &mut Ui,
    palette: &Palette,
    origin: &str,
    permissions: &[(
        crate::site_permissions::Kind,
        crate::site_permissions::Decision,
    )],
    actions: &mut Vec<UiAction>,
) {
    use crate::site_permissions::Decision;
    ui.add_space(6.0);
    ui.separator();
    ui.label(
        RichText::new(tr("connection-permissions"))
            .size(11.5)
            .color(palette.text_muted),
    );
    let labels = Decision::CHOICES.map(Decision::choice);
    for &(kind, decision) in permissions {
        ui.add_space(4.0);
        ui.label(RichText::new(kind.label()).size(12.0).color(palette.text));
        let now = Decision::CHOICES
            .iter()
            .position(|&choice| choice == decision)
            .unwrap_or(0);
        let chosen = ui.push_id(kind, |ui| {
            crate::widgets::segmented(ui, now, &labels, palette)
        });
        if let Some(index) = chosen.inner {
            actions.push(UiAction::SetPermission(
                origin.to_owned(),
                kind,
                Decision::CHOICES[index],
            ));
        }
    }
    ui.add_space(2.0);
    ui.label(
        RichText::new(tr("site-permissions-reload"))
            .size(11.5)
            .color(palette.text_muted),
    );
}

/// What kind of connection brought a page, as the address pill tells it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Connection {
    /// HTTPS.
    Secure,
    /// HTTP across a network, readable by anyone on the way.
    Plain,
    /// HTTP to this computer: nothing crosses a network to be read.
    Loopback,
    /// A document on this computer.
    File,
    /// One of Heion's own pages.
    Internal,
    Other,
}

pub(super) fn connection_kind(url: &str) -> Connection {
    if crate::state::internal_rest(url).is_some() {
        return Connection::Internal;
    }
    let Ok(parsed) = url::Url::parse(url) else {
        return Connection::Other;
    };
    match parsed.scheme() {
        "https" => Connection::Secure,
        "http" => {
            let loopback = match parsed.host() {
                Some(url::Host::Domain(name)) => {
                    let name = name.trim_end_matches('.');
                    name.eq_ignore_ascii_case("localhost")
                        || name.to_ascii_lowercase().ends_with(".localhost")
                },
                Some(url::Host::Ipv4(address)) => address.is_loopback(),
                Some(url::Host::Ipv6(address)) => address.is_loopback(),
                None => false,
            };
            if loopback {
                Connection::Loopback
            } else {
                Connection::Plain
            }
        },
        "file" => Connection::File,
        _ => Connection::Other,
    }
}

/// The site a web address belongs to, for the address pill at rest.
///
/// The command bar still edits the full address, and the pill's tooltip
/// shows it.
pub(super) fn pill_site(address: &str) -> Option<String> {
    let url = url::Url::parse(address).ok()?;
    if !matches!(url.scheme(), "http" | "https") {
        return None;
    }
    let host = url.host_str()?;
    Some(host.strip_prefix("www.").unwrap_or(host).to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compact_zoom_opens_below_the_bar_while_devices_are_live() {
        let ctx = egui::Context::default();
        crate::redraw::install_fonts(&ctx);
        let id = Id::unique("compact-zoom");
        // Start a call with the old inline zoom editor already open.
        ctx.data_mut(|d| d.insert_temp(id, true));
        let palette = theme::resolve(
            theme::ThemeMode::Light,
            false,
            theme::AccentColor::Sky,
            &theme::Appearance::default(),
        );
        let browser = BrowserState::new("https://call.example/");
        let mut actions = Vec::new();
        let mut draw = |events| {
            let input = egui::RawInput {
                events,
                ..Default::default()
            };
            let mut center = egui::Pos2::ZERO;
            ctx.run_ui(input, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 3.;
                    ui.set_width(166.); // A 200pt sidebar less margins and field insets.
                    ui.add_space(50.); // Connection and shield.
                    capture::menu(
                        ui,
                        &browser,
                        0,
                        crate::state::Capture::Both,
                        &palette,
                        &mut actions,
                    );
                    let zoom = ZoomPill::new(ui, id, 10., &palette, true).unwrap();
                    assert_eq!(zoom.open_t, 0.);
                    let width = zoom.width(ui);
                    let field = ui.available_width() - width - 3.;
                    assert!(field >= 16., "remaining address width {field}");
                    ui.allocate_exact_size(vec2(field, 28.), Sense::click());
                    center = ui.available_rect_before_wrap().left_center() + vec2(width * 0.5, 0.);
                    zoom.show(ui, &palette, &mut actions);
                });
            })
            .textures_delta
            .clear();
            center
        };
        let pos = draw(vec![]);
        let click = |pressed| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        draw(vec![egui::Event::PointerMoved(pos), click(true)]);
        draw(vec![click(false)]);
        assert_eq!(draw(vec![]), pos);
        assert!(egui::Popup::is_any_open(&ctx));
        assert!(actions.is_empty());
    }

    #[test]
    fn address_focus_reaches_the_shield_by_tab_and_respects_editors_and_popups() {
        let ctx = egui::Context::default();
        let info = Id::unique("site-info");
        let shield = Id::unique("shield");
        let draw = |events, edit| {
            let input = egui::RawInput {
                events,
                ..Default::default()
            };
            ctx.run_ui(input, |ui| {
                let (_, rect) = ui.allocate_space(vec2(25., 25.));
                ui.interact(rect, info, Sense::click());
                let (_, next) = ui.allocate_space(vec2(25., 25.));
                ui.interact(next, shield, Sense::click());
                ctx.data_mut(|data| {
                    data.insert_temp(address_pill_id(), AddressPill { rect, focus: info })
                });
                if edit {
                    ui.text_edit_singleline(&mut String::new()).request_focus();
                }
            })
            .textures_delta
            .clear();
        };
        draw(vec![], false);
        assert!(focus_address_controls(&ctx));
        assert_eq!(ctx.memory(egui::Memory::focused), Some(info));
        draw(
            vec![egui::Event::Key {
                key: Key::Tab,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            }],
            false,
        );
        assert_eq!(ctx.memory(egui::Memory::focused), Some(shield));

        let popup = Id::unique("menu");
        egui::Popup::open_id(&ctx, popup);
        assert!(!focus_address_controls(&ctx));
        egui::Popup::close_id(&ctx, popup);
        draw(vec![], true);
        assert!(ctx.text_edit_focused());
        assert!(!focus_address_controls(&ctx));
        clear_address_pill(&ctx);
        assert_eq!(address_pill_rect(&ctx), None);
        draw(vec![], false);
        clear_address_pill(&ctx);
        assert!(!focus_address_controls(&ctx));
    }

    #[test]
    fn a_typed_zoom_level_reads_with_or_without_its_percent_sign() {
        assert_eq!(parse_zoom("150"), Some(1.5));
        assert_eq!(parse_zoom(" 90% "), Some(0.9));
        assert_eq!(parse_zoom("5000"), Some(10.0));
        assert_eq!(parse_zoom("1"), Some(0.1));
        assert_eq!(parse_zoom("0"), None);
        assert_eq!(parse_zoom("big"), None);
        assert_eq!(parse_zoom(""), None);
    }

    #[test]
    fn the_zoom_figure_shows_only_away_from_actual_size() {
        assert_eq!(zoom_label(1.0), None);
        assert_eq!(zoom_label(1.0004), None);
        assert_eq!(zoom_label(1.25), Some("125%".to_owned()));
        assert_eq!(zoom_label(0.9), Some("90%".to_owned()));
        assert_eq!(zoom_label(1.1 * 1.5), Some("165%".to_owned()));
        assert_eq!(zoom_label(f32::NAN), None);
    }
}
