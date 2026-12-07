//! The address pill and the connection panel its lock opens.

use super::*;

/// `height` because the bar and the sidebar want different ones: in the bar it
/// sits in a row of 25pt buttons, and a 36pt pill beside those reads as
/// misaligned however well its centre lines up — it has 2pt of air where they
/// have seven, so it looks like it is falling out of the top of the window.
/// Where the notification bell sits, stashed by the address bar for the toast
/// stack to grow out of. The two are drawn at opposite ends of the frame.
pub(super) const BELL_ANCHOR: &str = "heion_bell_anchor";

pub(super) fn address_pill_id() -> Id {
    Id::unique("heion_address_pill_rect")
}

/// Where the address field was last drawn, if it was.
pub(crate) fn address_pill_rect(ctx: &egui::Context) -> Option<Rect> {
    ctx.data(|data| data.get_temp::<Rect>(address_pill_id()))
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
    // Where the address bar is, for the bar that grows out of it when a
    // new tab is opened.
    ctx.data_mut(|data| data.insert_temp(address_pill_id(), pill_rect));

    let radius = f32::from(palette.radius(Tier::Panel)).min(height * 0.5);
    let docked_glass = chrome.native_glass.sidebar.is_some()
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
        ui.painter().rect_stroke(
            pill_rect,
            radius,
            Stroke::new(1.0_f32, palette.border),
            StrokeKind::Inside,
        );
    }
    let radius = radius as u8;

    let mut inner = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(pill_rect.shrink2(vec2(12.0, 0.0)))
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
    );
    // What the leading icon says about the connection. While typing it goes
    // back to a magnifying glass, since it is describing the box and not a
    // page any more.
    let (icon, tint, hint) = if chrome.browser.address_bar.is_empty() {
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
    let badge = Rect::from_center_size(
        pos2(inner.max_rect().min.x + 8.0, pill_rect.center().y),
        vec2(15.0, 15.0),
    );
    icons::draw_icon(inner.painter(), badge, icon, tint);
    if !hint.is_empty() {
        let response = inner.interact(badge.expand(5.0), pill_id.with("security"), Sense::click());
        if response.hovered() {
            inner
                .painter()
                .circle_filled(badge.center(), 12.0, palette.surface_hover);
            icons::draw_icon(inner.painter(), badge, icon, tint);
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
        crate::overlay_glass::popup(popup, ui.ctx(), |ui| {
            connection_panel(
                ui,
                &palette,
                (&url, certificate),
                (icon, tint, hint),
                actions,
            );
        });
    }
    inner.add_space(22.0);

    // ── The bell, beside the security badge, and only once a page has
    // actually raised something. A permanently dead bell is furniture.
    //
    // A laid-out widget rather than a painted one, so the address field's
    // available width already accounts for it. That is what keeps it inside
    // the glass: at the other end it had to share the spinner's reserved slot
    // and hung 21pt outside the pill whenever a page was loading.
    if chrome.notifications.count > 0 {
        let count = chrome.notifications.count;
        let response = icons::icon_button(
            &mut inner,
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
            inner
                .painter()
                .circle_filled(badge.center(), badge.width() / 2.0, palette.accent);
            inner.painter().text(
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

    // The page's zoom, when it is not at actual size: a figure at the end
    // of the pill that opens into − and + buttons, a field to type a level
    // into, and a way back to actual size.
    let zoom_id = pill_id.with("zoom");
    let zoom = ZoomPill::new(&inner, zoom_id, chrome.page_zoom, &palette);
    let right_inset = zoom
        .as_ref()
        .map_or(0.0, |zoom| zoom.width + inner.spacing().item_spacing.x);
    let width = (inner.available_width() - right_inset).max(1.0);
    let address = &chrome.browser.address_bar;
    // A built-in page reads by its name, the way the sidebar already shows
    // it, rather than as a `heion://` address nobody typed.
    let site = pill_site(address).or_else(|| {
        address
            .starts_with("heion://")
            .then(|| chrome.browser.active_tab().map(|tab| tab.title.clone()))
            .flatten()
            .filter(|title| !title.is_empty())
    });
    let label = if address.is_empty() {
        tr("chrome-search-or-url")
    } else {
        site.as_deref().unwrap_or(address)
    };
    let result = inner.add_sized(
        vec2(width, height - 4.0),
        egui::Button::new(RichText::new(label).size(13.0).color(palette.text))
            .truncate()
            .frame(false),
    );
    let tooltip = if address.is_empty() {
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

/// What the connection to the page in front is: secure or not, and for a
/// secure one the TLS it agreed and the certificate it showed.
/// The zoom figure at the end of the address pill, closed or opened into
/// its controls.
struct ZoomPill {
    id: Id,
    /// The figure, as the closed pill shows it.
    label: String,
    galley: std::sync::Arc<egui::Galley>,
    /// How far open, 0 to 1.
    open_t: f32,
    open: bool,
    width: f32,
}

fn page_pressed_id() -> Id {
    Id::unique("heion_page_pressed")
}

/// The page was clicked: what a click elsewhere closes in the chrome
/// closes, though egui saw no click.
pub(crate) fn note_page_pressed(ctx: &egui::Context) {
    ctx.data_mut(|data| data.insert_temp(page_pressed_id(), true));
}

/// How wide the opened controls are: −, the field, +, actual size.
const ZOOM_CONTROLS_WIDTH: f32 = 136.0;

impl ZoomPill {
    fn new(ui: &Ui, id: Id, page_zoom: f32, palette: &Palette) -> Option<Self> {
        let open = ui
            .ctx()
            .data(|data| data.get_temp::<bool>(id))
            .unwrap_or(false);
        // Kept open at actual size, so the controls do not vanish from
        // under the pointer when − or + lands on 100%.
        let label = zoom_label(page_zoom).or_else(|| open.then(|| "100%".to_owned()))?;
        let open_t = glass::ease_out(ui.ctx().animate_bool_with_time(
            id.with("open"),
            open,
            palette.material.animation,
        ));
        let galley =
            ui.painter()
                .layout_no_wrap(label.clone(), FontId::proportional(11.5), palette.text);
        let closed = galley.size().x + 14.0;
        let width = closed + (ZOOM_CONTROLS_WIDTH - closed) * open_t;
        Some(Self {
            id,
            label,
            galley,
            open_t,
            open,
            width,
        })
    }

    fn set_open(&self, ctx: &egui::Context, open: bool) {
        ctx.data_mut(|data| data.insert_temp(self.id, open));
    }

    fn show(self, ui: &mut Ui, palette: &Palette, actions: &mut Vec<UiAction>) {
        let ctx = ui.ctx().clone();
        // Taken every frame, so a click on the page before the pill opened
        // cannot close it the moment it does.
        let page_pressed = ctx
            .data_mut(|data| data.remove_temp::<bool>(page_pressed_id()))
            .unwrap_or(false);
        let sense = if self.open {
            Sense::hover()
        } else {
            Sense::click()
        };
        let (rect, response) = ui.allocate_exact_size(vec2(self.width, 22.0), sense);
        let fill = if response.hovered() || self.open {
            palette.surface_hover
        } else {
            palette.surface_hover.gamma_multiply(0.6)
        };
        ui.painter().rect_filled(rect, 11.0, fill);

        // The figure fades out over the first half of the opening and the
        // controls fade in over the second, so the two never overlap.
        let figure = (1.0 - self.open_t * 2.0).clamp(0.0, 1.0);
        if figure > 0.0 {
            ui.painter().with_clip_rect(rect).galley(
                rect.center() - self.galley.size() / 2.0,
                self.galley.clone(),
                palette.text.gamma_multiply(figure),
            );
        }
        if !self.open {
            if response.has_focus() {
                icons::paint_focus(ui, palette, rect, Tier::Control);
            }
            let hint =
                crate::l10n::message("chrome-zoom-adjust", [("zoom", self.label.clone().into())]);
            response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &hint));
            if response
                .on_hover_cursor(CursorIcon::PointingHand)
                .on_hover_text(hint)
                .clicked()
            {
                self.set_open(&ctx, true);
                // Ready to type over.
                ctx.data_mut(|data| data.remove::<String>(self.id.with("typed")));
                ctx.request_repaint();
            }
            return;
        }

        let controls = (self.open_t * 2.0 - 1.0).clamp(0.0, 1.0);
        let mut row = ui.new_child(egui::UiBuilder::new().max_rect(rect));
        row.set_clip_rect(rect.intersect(ui.clip_rect()));
        row.multiply_opacity(controls);
        // The level as a number, to type over. What is typed is kept
        // apart from the figure, which moves under it as the page zooms.
        let typed_id = self.id.with("typed");
        let current = self.label.trim_end_matches('%').to_owned();
        let mut typed = ctx
            .data(|data| data.get_temp::<String>(typed_id))
            .unwrap_or_else(|| current.clone());
        let font = FontId::proportional(11.5);
        // The number is as wide as what it holds, with the sign right
        // after it, and the whole row sits in the middle of the pill.
        let measure = |text: &str| {
            row.fonts_mut(|fonts| {
                fonts
                    .layout_no_wrap(text.to_owned(), font.clone(), palette.text)
                    .size()
                    .x
            })
        };
        let field_width = measure(&typed).max(measure("0")) + 2.0;
        let percent_width = measure("%") + 2.0;
        const BUTTON: f32 = 22.0;
        // − and + sit at the two ends; the figure, its sign and the way
        // back to actual size are one group in the middle.
        const RESET: f32 = 18.0;
        // A thin space between the figure and its sign.
        const GAP: f32 = 4.5;
        let group = field_width + GAP + percent_width + RESET;
        // Every piece is placed on the pill's own midline, rather than left
        // to a row layout that lines text up by its baseline and buttons by
        // their boxes.
        let mid = rect.center().y;
        let mut x = rect.center().x - group / 2.0;
        let mut slot = |width: f32| {
            let slot =
                Rect::from_center_size(pos2(x + width / 2.0, mid), vec2(width, rect.height()));
            x += width;
            slot
        };
        let button = |row: &mut Ui, slot: Rect, icon: Icon, name: &str, key: &str| {
            let response = row.interact(slot, self.id.with(key), Sense::click());
            icons::paint_icon_button(row, &response, icon, 10.0, palette);
            response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name));
            response.on_hover_text(name).clicked()
        };

        let end = |x: f32| Rect::from_center_size(pos2(x, mid), vec2(BUTTON, rect.height()));
        let out = end(rect.min.x + 2.0 + BUTTON / 2.0);
        if button(&mut row, out, Icon::Minus, tr("menu-zoom-out"), "out") {
            actions.push(UiAction::Zoom(crate::app::ZoomStep::Out));
        }

        // The figure and its reset share a small pill of their own, so they
        // read as one thing between − and +.
        let card = Rect::from_center_size(
            pos2(rect.center().x, mid),
            vec2(group + 12.0, rect.height() - 6.0),
        );
        row.painter().rect(
            card,
            card.height() / 2.0,
            palette.surface,
            Stroke::new(1.0_f32, palette.border),
            StrokeKind::Inside,
        );
        let field_slot = slot(field_width);
        // Exactly one line tall on the midline: egui would otherwise grow
        // the field to its minimum control height, downwards.
        let line = row.fonts_mut(|fonts| fonts.row_height(&font));
        let field_rect =
            Rect::from_center_size(field_slot.center(), vec2(field_slot.width(), line));
        row.spacing_mut().interact_size.y = 0.0;
        let field = row.put(
            field_rect,
            egui::TextEdit::singleline(&mut typed)
                .id(self.id.with("field"))
                .align(egui::Align2::RIGHT_CENTER)
                .margin(egui::Margin::ZERO)
                .min_size(field_rect.size())
                .font(font.clone())
                .text_color(palette.text)
                .frame(egui::Frame::NONE)
                .char_limit(4),
        );
        slot(GAP);
        let percent = slot(percent_width);
        row.painter().text(
            pos2(percent.min.x, mid),
            Align2::LEFT_CENTER,
            "%",
            font,
            palette.text_muted,
        );
        field.widget_info(|| {
            egui::WidgetInfo::text_edit(true, &current, &typed, tr("chrome-zoom-level"))
        });
        if field.changed() {
            ctx.data_mut(|data| data.insert_temp(typed_id, typed.clone()));
        }
        let entered = field.lost_focus() && ctx.input(|input| input.key_pressed(egui::Key::Enter));
        if entered {
            if let Some(level) = parse_zoom(&typed) {
                actions.push(UiAction::SetZoom(level));
            }
            ctx.data_mut(|data| data.remove::<String>(typed_id));
        } else if !field.has_focus() && !field.changed() {
            ctx.data_mut(|data| data.remove::<String>(typed_id));
        }

        let reset = slot(RESET);
        if button(
            &mut row,
            reset,
            Icon::Reset,
            tr("menu-actual-size"),
            "reset",
        ) {
            actions.push(UiAction::Zoom(crate::app::ZoomStep::Reset));
        }
        let into = end(rect.max.x - 2.0 - BUTTON / 2.0);
        if button(&mut row, into, Icon::Plus, tr("menu-zoom-in"), "in") {
            actions.push(UiAction::Zoom(crate::app::ZoomStep::In));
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
        let escape = !field.has_focus() && ctx.input(|input| input.key_pressed(egui::Key::Escape));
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

pub(super) fn connection_panel(
    ui: &mut Ui,
    palette: &Palette,
    (url, certificate): (&str, Option<crate::site_security::Lookup>),
    (icon, tint, hint): (Icon, Color32, &str),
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
                ui.add(egui::Spinner::new().size(12.0).color(palette.accent));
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
    use super::{parse_zoom, zoom_label};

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
