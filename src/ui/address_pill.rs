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
    // of the pill that puts it back when clicked.
    let zoom_label = zoom_label(chrome.page_zoom);
    let zoom_galley = zoom_label.as_ref().map(|label| {
        inner.painter().layout_no_wrap(
            label.clone(),
            FontId::proportional(11.5),
            palette.text_muted,
        )
    });
    let right_inset = zoom_galley.as_ref().map_or(0.0, |galley| {
        galley.size().x + 14.0 + inner.spacing().item_spacing.x
    });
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
    if let (Some(galley), Some(label)) = (zoom_galley, zoom_label) {
        let (rect, response) =
            inner.allocate_exact_size(vec2(galley.size().x + 14.0, 20.0), Sense::click());
        let fill = if response.hovered() {
            palette.surface_hover
        } else {
            palette.surface_hover.gamma_multiply(0.6)
        };
        inner.painter().rect_filled(rect, 10.0, fill);
        if response.has_focus() {
            icons::paint_focus(&inner, &palette, rect, Tier::Control);
        }
        inner
            .painter()
            .galley(rect.center() - galley.size() / 2.0, galley, palette.text);
        let hint = crate::l10n::message("chrome-zoom-reset", [("zoom", label.into())]);
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &hint));
        if response
            .on_hover_cursor(CursorIcon::PointingHand)
            .on_hover_text(hint)
            .clicked()
        {
            actions.push(UiAction::ResetZoom);
        }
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
    use super::zoom_label;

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
