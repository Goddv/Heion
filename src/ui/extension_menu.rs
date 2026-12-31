//! The same extensions menu travels with the address bar into the sidebar.
//! A pin is a shortcut to the extension's controls, independent of site access.
use super::*;
use crate::extensions::{Entry, Extensions};
use crate::l10n::message;
use crate::widgets;

pub(super) const BUTTON: f32 = SIDEBAR_ICON + 12.;

pub(super) const STORES: [(&str, &str); 2] = [
    ("extensions-chrome", "https://chromewebstore.google.com/"),
    ("extensions-firefox", "https://addons.mozilla.org/"),
];

fn for_space<'a>(browser: &BrowserState, extensions: &'a Extensions) -> Option<&'a [Entry]> {
    (!browser.workspaces[browser.active_workspace].private).then(|| extensions.all())
}

pub(super) fn pins<'a>(chrome: &'a ChromeContext<'_>) -> impl Iterator<Item = &'a Entry> {
    for_space(chrome.browser, chrome.extensions)
        .into_iter()
        .flatten()
        .filter(|entry| entry.pinned)
}

/// A listing is derived from the active page, never from text being
/// edited in the address bar. Visiting a listing makes no package request.
pub(super) struct Offer {
    link: String,
    installed: Option<u64>,
    busy: bool,
}

impl Offer {
    pub(super) fn current(browser: &BrowserState, extensions: &Extensions) -> Option<Self> {
        let tab = browser.active_tab()?;
        // Skip URL parsing on the ordinary browsing path. The full store
        // validator below still checks the exact host and path.
        if tab.kind != TabKind::Web
            || !(STORES.iter().any(|(_, prefix)| tab.url.starts_with(prefix))
                || tab.url.starts_with("https://chrome.google.com/webstore/"))
        {
            return None;
        }
        let entries = for_space(browser, extensions)?;
        let link = crate::extensions::stores::canonical(&tab.url).ok()?;
        let installed = entries
            .iter()
            .find(|e| e.listing.as_ref() == Some(&link))
            .map(|e| e.id);
        Some(Self {
            link,
            installed,
            busy: browser.extension_installing,
        })
    }

    fn label(&self) -> &'static str {
        tr(if self.installed.is_some() {
            "extensions-installed"
        } else if self.busy {
            "extensions-installing"
        } else {
            "extensions-install-here"
        })
    }

    pub(super) fn width(&self, ui: &Ui) -> f32 {
        ui.painter()
            .layout_no_wrap(
                self.label().into(),
                FontId::proportional(13.),
                Color32::PLACEHOLDER,
            )
            .size()
            .x
            .ceil()
            + 22.
    }

    fn activate(&self, actions: &mut Vec<UiAction>) -> View {
        if self.installed.is_none() && !self.busy {
            actions.push(UiAction::InstallStoreExtension(self.link.clone()));
        }
        View {
            detail: self.installed,
            focus: true,
            review: self.installed.is_none(),
        }
    }
}

pub(super) fn draw(
    ui: &mut Ui,
    chrome: &ChromeContext,
    actions: &mut Vec<UiAction>,
    limit: usize,
    offer: Option<&Offer>,
    inline: bool,
) {
    let menu = Menu {
        palette: &chrome.palette,
        entries: for_space(chrome.browser, chrome.extensions),
        error: chrome.browser.extension_error.as_deref(),
        offer,
    };
    let popup = menu.button(ui, None, actions);
    if inline && let Some(offer) = offer {
        // Keep the click tied to the same listing across navigation.
        let button = ui
            .push_id(&offer.link, |ui| {
                if offer.busy && offer.installed.is_none() {
                    ui.disable();
                }
                widgets::label_button(
                    ui,
                    menu.palette,
                    offer.label(),
                    28.,
                    22.,
                    offer.installed.is_none(),
                )
            })
            .inner;
        widgets::reveal_focus(ui, &button);
        if button.on_hover_text(&offer.link).clicked() {
            let view = offer.activate(actions);
            ui.data_mut(|d| d.insert_temp(popup, view));
            egui::Popup::open_id(ui.ctx(), popup);
            ui.request_repaint();
        }
    }
    for entry in pins(chrome).take(limit) {
        menu.button(ui, Some(entry), actions);
    }
}

struct Menu<'a> {
    palette: &'a Palette,
    /// Private Spaces never show names, icons, controls or errors.
    entries: Option<&'a [Entry]>,
    error: Option<&'a str>,
    offer: Option<&'a Offer>,
}

#[derive(Clone, Copy)]
struct View {
    detail: Option<u64>,
    focus: bool,
    review: bool,
}

impl Menu<'_> {
    fn button(&self, ui: &mut Ui, shortcut: Option<&Entry>, actions: &mut Vec<UiAction>) -> Id {
        let detail = shortcut.map(|entry| entry.id);
        let id = ui.scope_id().with((
            "extension_button",
            self.entries.is_some(),
            detail,
            self.offer.map(|o| &o.link),
        ));
        let (_, slot) = ui.allocate_space(vec2(BUTTON, SIDEBAR_ICON + 8.));
        let response = ui.interact(slot, id, Sense::click());
        let popup_id = egui::Popup::default_response_id(&response);
        let open = egui::Popup::is_id_open(ui.ctx(), popup_id);
        let ink = icons::tool_ink(ui, &response, self.palette, open);
        let rect = Rect::from_center_size(slot.center(), vec2(SIDEBAR_ICON, SIDEBAR_ICON));
        let label = if let Some(entry) = shortcut {
            badge(ui, self.palette, rect, entry);
            format!("{} · {}", entry.name, status(entry))
        } else {
            icons::draw_icon(ui.painter(), rect, Icon::Extensions, ink);
            tr("extensions-title").to_owned()
        };
        response.widget_info(|| {
            egui::WidgetInfo::labeled(egui::Role::Button, response.enabled(), &label)
        });
        let response = crate::overlay_glass::tooltip(response, self.palette, label);
        if response.clicked()
            && let Some(entry) = shortcut
            && entry.action.as_ref().is_some_and(|a| a.popup.is_empty())
            && !entry.interactive()
            && let Some(host) = &entry.host
        {
            host.click();
            return popup_id;
        }
        if !open && !response.clicked() {
            return popup_id;
        }

        let mut view = ui
            .data(|data| data.get_temp::<View>(popup_id))
            .filter(|_| open)
            .unwrap_or(View {
                detail,
                focus: true,
                review: false,
            });
        let screen = ui.ctx().content_rect();
        let width = (screen.width() - 40.).clamp(184., 312.);
        let height = (screen.bottom() - slot.bottom() - 38.).clamp(64., 480.);
        let popup = egui::Popup::menu(&response)
            .accessible_name(tr("extensions-title"))
            .gap(6.)
            .width(width)
            .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside);
        crate::overlay_glass::popup(popup, ui.ctx(), |ui| {
            ui.set_width(width);
            // egui remembers the height of the last panel. Let detail grow
            // past a short list before deciding which controls need scrolling.
            ui.set_max_height(height);
            ui.spacing_mut().item_spacing.y = 3.;
            // egui menus wrap arrow navigation within the open panel. Keep
            // Tab and Shift-Tab on those same controls while it is open.
            if ui.input(|input| input.key_pressed(Key::Tab)) {
                let reverse = ui.input(|input| input.modifiers.shift);
                ui.memory_mut(|m| {
                    m.move_focus(if reverse {
                        egui::FocusDirection::Up
                    } else {
                        egui::FocusDirection::Down
                    });
                });
            }
            Frame::NONE
                .inner_margin(Margin::symmetric(7, 5))
                .show(ui, |ui| {
                    egui::ScrollArea::vertical()
                        .id_salt(("extensions", view.detail))
                        .max_height(height - 10.)
                        .show(ui, |ui| self.panel(ui, &mut view, actions));
                });
        });
        if egui::Popup::is_id_open(ui.ctx(), popup_id) {
            ui.data_mut(|data| data.insert_temp(popup_id, view));
        } else if ui.input(|input| input.key_pressed(Key::Escape)) {
            response.request_focus();
        }
        popup_id
    }

    fn panel(&self, ui: &mut Ui, view: &mut View, actions: &mut Vec<UiAction>) {
        let palette = self.palette;
        // Only a user-initiated install opens the new, disabled entry.
        if view.review
            && let Some(id) = self.offer.and_then(|o| o.installed)
        {
            *view = View {
                detail: Some(id),
                focus: true,
                review: false,
            };
        }
        let selected = self
            .entries
            .and_then(|entries| entries.iter().find(|entry| Some(entry.id) == view.detail));
        let focus = !ui.is_sizing_pass() && std::mem::take(&mut view.focus);
        ui.horizontal(|ui| {
            if selected.is_some() {
                let back =
                    icons::labelled_button(ui, Icon::Back, 16., palette, true, tr("common-back"));
                if focus {
                    back.request_focus();
                }
                widgets::reveal_focus(ui, &back);
                if back.clicked() {
                    *view = View {
                        detail: None,
                        focus: true,
                        review: false,
                    };
                    ui.request_repaint();
                }
            }
            ui.label(
                RichText::new(tr("extensions-title"))
                    .size(15.)
                    .strong()
                    .color(palette.text),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let close =
                    icons::labelled_button(ui, Icon::Close, 16., palette, true, tr("common-close"));
                if self.entries.is_none() && focus {
                    close.request_focus();
                }
                widgets::reveal_focus(ui, &close);
                if close.clicked() {
                    ui.close();
                }
            });
        });
        let Some(entries) = self.entries else {
            note(ui, palette, tr("extensions-private"));
            return;
        };
        ui.separator();
        let listing = self.offer.filter(|_| selected.is_none());
        if let Some(offer) = listing {
            let response = ui
                .add_enabled_ui(!offer.busy || offer.installed.is_some(), |ui| {
                    let icon = if offer.installed.is_some() {
                        Icon::Check
                    } else {
                        Icon::Download
                    };
                    menu_row(ui, palette, icon, offer.label())
                })
                .inner;
            if focus && response.enabled() {
                response.request_focus();
            }
            if response.on_hover_text(&offer.link).clicked() {
                *view = offer.activate(actions);
                ui.request_repaint();
            }
            ui.separator();
        }
        if let Some(entry) = selected {
            ui.push_id(entry.id, |ui| details(ui, palette, entry, actions));
        } else if entries.is_empty() {
            note(ui, palette, tr("extensions-empty"));
        } else {
            for (index, entry) in entries.iter().enumerate() {
                if row(
                    ui,
                    palette,
                    entry,
                    focus && listing.is_none() && index == 0,
                    actions,
                ) {
                    *view = View {
                        detail: Some(entry.id),
                        focus: true,
                        review: false,
                    };
                    ui.request_repaint();
                }
            }
        }
        if let Some(reason) = self.error {
            let error = message("extensions-error", [("reason", reason.into())]);
            let ink = theme::contrasting_ink(palette.surface, palette.danger, 4.5);
            ui.add(egui::Label::new(RichText::new(error).size(12.).color(ink)).wrap());
        }
        ui.separator();
        if selected.is_none() {
            for (key, url) in STORES {
                if menu_row(ui, palette, Icon::ExternalLink, tr(key)).clicked() {
                    actions.push(UiAction::OpenAddress(url.to_owned()));
                    ui.close();
                }
            }
        }
        let manage = menu_row(ui, palette, Icon::Gear, tr("extensions-manage"));
        if entries.is_empty() && listing.is_none() && focus {
            manage.request_focus();
        }
        if manage.clicked() {
            actions.push(UiAction::OpenSetting("extensions-title"));
            ui.close();
        }
    }
}

fn note(ui: &mut Ui, palette: &Palette, text: &str) {
    ui.add(egui::Label::new(RichText::new(text).size(12.5).color(palette.text_muted)).wrap());
}

fn status(entry: &Entry) -> &'static str {
    tr(if entry.enabled {
        "extensions-enabled"
    } else {
        "extensions-disabled"
    })
}

fn pin_label(entry: &Entry) -> &'static str {
    tr(if entry.pinned {
        "extensions-unpin"
    } else {
        "extensions-pin"
    })
}

fn pin(entry: &Entry) -> UiAction {
    UiAction::SetExtensionPinned {
        id: entry.id,
        pinned: !entry.pinned,
    }
}

fn badge(ui: &Ui, palette: &Palette, rect: Rect, entry: &Entry) {
    if let Some((image, template)) = extension_popup::icon(ui, entry) {
        let ink = if template {
            palette.text
        } else {
            Color32::WHITE
        };
        let tint = if entry.enabled {
            ink
        } else {
            ink.gamma_multiply(0.57)
        };
        ui.painter().image(
            image.id(),
            rect,
            Rect::from_min_max(pos2(0., 0.), pos2(1., 1.)),
            tint,
        );
    } else {
        let ink = if entry.enabled {
            palette.accent_ink()
        } else {
            palette.text_muted
        };
        ui.painter()
            .rect_filled(rect, rect.height() * 0.3, ink.gamma_multiply(0.13));
        ui.painter().text(
            rect.center(),
            Align2::CENTER_CENTER,
            initial(&entry.name, ""),
            FontId::proportional(rect.height() * 0.7),
            ink,
        );
    }
    if let Some(host) = &entry.host {
        let view = host.view(ui.ctx());
        if !view.badge.is_empty() {
            let color = view
                .color
                .filter(|c| c.a() == 255)
                .unwrap_or(palette.accent);
            let area = Rect::from_center_size(
                rect.right_bottom() - vec2(2., 2.),
                vec2(8. + 5. * view.badge.len() as f32, 13.),
            );
            ui.painter().rect_filled(area, 6., color);
            ui.painter().text(
                area.center(),
                Align2::CENTER_CENTER,
                &view.badge,
                FontId::proportional(10.),
                theme::contrasting_ink(color, palette.text, 4.5),
            );
        }
    }
}

/// The name opens controls. Pinning never activates an extension.
fn row(
    ui: &mut Ui,
    palette: &Palette,
    entry: &Entry,
    focus: bool,
    actions: &mut Vec<UiAction>,
) -> bool {
    let (_, rect) = ui.allocate_space(vec2(ui.available_width(), 43.));
    let id = ui.scope_id().with(("extension_entry", entry.id));
    let body = rect.with_max_x(rect.right() - 34.);
    let open = ui.interact(body, id, Sense::click());
    if focus {
        open.request_focus();
    }
    widgets::reveal_focus(ui, &open);
    icons::tool_ink(ui, &open, palette, false);
    let centre = body.center().y;
    badge(
        ui,
        palette,
        Rect::from_center_size(pos2(body.left() + 17., centre), vec2(20., 20.)),
        entry,
    );
    let left = body.left() + 34.;
    let mut name = egui::text::LayoutJob::simple_singleline(
        entry.name.clone(),
        FontId::proportional(13.5),
        palette.text,
    );
    name.wrap = egui::text::TextWrapping::truncate_at_width((body.right() - left - 22.).max(1.));
    let name = ui.painter().layout_job(name);
    ui.painter()
        .galley(pos2(left, centre - 16.), name, palette.text);
    ui.painter().text(
        pos2(left, centre + 8.),
        Align2::LEFT_CENTER,
        status(entry),
        FontId::proportional(11.5),
        palette.text_muted,
    );
    icons::draw_icon(
        ui.painter(),
        Rect::from_center_size(pos2(body.right() - 11., centre), vec2(13., 13.)),
        Icon::CaretRight,
        palette.text_muted,
    );
    open.widget_info(|| {
        egui::WidgetInfo::labeled(
            egui::Role::MenuItem,
            true,
            format!("{} · {}", entry.name, status(entry)),
        )
    });

    let slot = Rect::from_center_size(pos2(rect.right() - 16., centre), vec2(30., 30.));
    let button = ui.interact(slot, id.with("pin"), Sense::click());
    widgets::reveal_focus(ui, &button);
    let ink = icons::tool_ink(ui, &button, palette, entry.pinned);
    icons::draw_icon(ui.painter(), slot.shrink(6.5), Icon::Pin, ink);
    let label = format!("{} · {}", pin_label(entry), entry.name);
    button.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &label));
    if crate::overlay_glass::tooltip(button, palette, label).clicked() {
        actions.push(pin(entry));
    }
    open.clicked()
}

fn details(ui: &mut Ui, palette: &Palette, entry: &Entry, actions: &mut Vec<UiAction>) {
    ui.horizontal(|ui| {
        let (_, icon) = ui.allocate_space(vec2(24., 24.));
        badge(ui, palette, icon, entry);
        ui.add(
            egui::Label::new(
                RichText::new(&entry.name)
                    .size(14.)
                    .strong()
                    .color(palette.text),
            )
            .wrap(),
        );
    });
    let info = message(
        "extensions-details",
        [
            ("version", entry.version.as_str().into()),
            ("manifest", entry.manifest_version.into()),
            ("styles", entry.styles.into()),
            ("rules", entry.rules.into()),
        ],
    );
    if !entry.enabled || !entry.interactive() {
        note(ui, palette, &info);
        for key in entry.capabilities() {
            note(ui, palette, tr(key));
        }
    }
    if entry.enabled {
        if let Some(host) = &entry.host
            && !entry.interactive()
        {
            let view = host.view(ui.ctx());
            let failed = view.failed;
            if !view.title.is_empty() {
                note(ui, palette, &view.title);
            }
            if !view.badge.is_empty() {
                note(
                    ui,
                    palette,
                    &format!("{} · {}", tr("extensions-badge"), view.badge),
                );
            }
            drop(view);
            if failed {
                note(ui, palette, tr("extensions-stopped"));
            } else if entry.action.as_ref().is_some_and(|a| a.popup.is_empty())
                && menu_row(ui, palette, Icon::Play, tr("extensions-run")).clicked()
            {
                host.click();
            }
        }
        extension_popup::show(ui, palette, entry, actions);
    }
    if entry.enabled && entry.interactive() {
        ui.separator();
    }
    let mut enabled = entry.enabled;
    if widgets::toggle_row(
        ui,
        &mut enabled,
        tr("extensions-enabled"),
        (entry.has_content() || entry.styles != 0 || entry.rules != 0)
            .then(|| tr("extensions-reload")),
        palette,
    ) {
        actions.push(UiAction::SetExtensionEnabled {
            id: entry.id,
            enabled,
        });
    }
    if menu_row(ui, palette, Icon::Pin, pin_label(entry)).clicked() {
        actions.push(pin(entry));
    }
    if !entry.hosts.is_empty() {
        ui.separator();
        ui.label(
            RichText::new(tr("extensions-sites"))
                .size(12.5)
                .strong()
                .color(palette.text),
        );
        for host in &entry.hosts {
            note(ui, palette, host);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Event, Modifiers, PointerButton, RawInput};
    use std::fs;

    fn installed(dir: &std::path::Path) -> Extensions {
        fs::write(
            dir.join("manifest.json"),
            r#"{
            "name":"Reader", "manifest_version":3, "version":"1.0",
            "content_scripts":[{"matches":["https://example.com/*"],"css":["reader.css"]}]
        }"#,
        )
        .unwrap();
        fs::write(dir.join("reader.css"), "p { color: red }").unwrap();
        let mut extensions = Extensions::from_path(Some(dir.join("extensions.json")));
        extensions.install(dir).unwrap();
        extensions
    }

    #[test]
    fn puzzle_and_pinned_shortcuts_open_controls_without_activating_them() {
        let root = tempfile::tempdir().unwrap();
        let mut extensions = installed(root.path());
        for pinned in [false, true] {
            extensions.set_pinned(1, pinned).unwrap();
            extensions.set_enabled(1, pinned).unwrap();
            let entry = &extensions.all()[0];
            let ctx = egui::Context::default();
            crate::redraw::install_fonts(&ctx);
            let palette = theme::resolve(
                theme::ThemeMode::Auto,
                pinned,
                theme::AccentColor::Sky,
                &theme::Appearance::default(),
            );
            let menu = Menu {
                palette: &palette,
                entries: Some(extensions.all()),
                error: None,
                offer: None,
            };
            let mut actions = Vec::new();
            let mut frame = |events| {
                let input = RawInput {
                    events,
                    screen_rect: Some(Rect::from_min_size(pos2(0., 0.), vec2(320., 460.))),
                    ..Default::default()
                };
                let mut output = ctx.run_ui(input, |ui| {
                    menu.button(ui, pinned.then_some(entry), &mut actions);
                });
                output.textures_delta.clear();
                output.shapes
            };
            frame(vec![]);
            let key = |key| Event::Key {
                key,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: Modifiers::NONE,
            };
            frame(vec![key(Key::Tab)]);
            frame(vec![]);
            let launcher = ctx.memory(egui::Memory::focused).unwrap();
            let enter = || {
                [true, false].map(|pressed| Event::Key {
                    key: Key::Enter,
                    physical_key: None,
                    pressed,
                    repeat: false,
                    modifiers: Modifiers::NONE,
                })
            };
            for event in enter() {
                frame(vec![event]);
            }
            assert!(egui::Popup::is_any_open(&ctx));
            if !pinned {
                frame(vec![]);
                for event in enter() {
                    frame(vec![event]);
                }
            }
            for label in [
                pin_label(entry),
                tr("extensions-enabled"),
                tr("extensions-manage"),
            ] {
                let pos = frame(vec![])
                    .into_iter()
                    .find_map(|s| match s.shape {
                        Shape::Text(t) if t.galley.text() == label => {
                            Some(t.pos + t.galley.size() * 0.5)
                        },
                        _ => None,
                    })
                    .expect("visible extension control");
                let click = |pressed| Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed,
                    modifiers: Modifiers::NONE,
                };
                frame(vec![Event::PointerMoved(pos), click(true)]);
                frame(vec![click(false)]);
                assert_eq!(
                    egui::Popup::is_any_open(&ctx),
                    label != tr("extensions-manage")
                );
            }
            ctx.memory_mut(|m| m.request_focus(launcher));
            for event in enter() {
                frame(vec![event]);
            }
            assert!(egui::Popup::is_any_open(&ctx));
            for modifiers in [Modifiers::NONE, Modifiers::SHIFT] {
                frame(vec![Event::ModifiersChanged(modifiers)]);
                // Wrap past both ends, including in the shorter list view.
                for _ in 0..6 {
                    for pressed in [true, false] {
                        frame(vec![Event::Key {
                            key: Key::Tab,
                            physical_key: None,
                            pressed,
                            repeat: false,
                            modifiers,
                        }]);
                    }
                    let active = ctx.memory(egui::Memory::focused).expect("focused control");
                    assert_eq!(
                        ctx.read_response(active).unwrap().layer_id.id,
                        launcher.with("popup")
                    );
                }
            }
            frame(vec![key(Key::Escape)]);
            assert!(!egui::Popup::is_any_open(&ctx));
            assert_eq!(ctx.memory(egui::Memory::focused), Some(launcher));
            assert!(matches!(actions.as_slice(), [
                UiAction::SetExtensionPinned { id: 1, pinned: pin },
                UiAction::SetExtensionEnabled { id: 1, enabled },
                UiAction::OpenSetting("extensions-title"),
            ] if *pin != pinned && *enabled != pinned));
        }
    }

    #[test]
    fn listing_action_follows_the_selected_tab_and_never_grants_site_access() {
        let listing = "https://addons.mozilla.org/fr/firefox/addon/hide-x-sidebar/?src=search";
        let url = "https://addons.mozilla.org/firefox/addon/hide-x-sidebar/";
        let root = tempfile::tempdir().unwrap();
        let extensions = installed(root.path());
        let mut browser = BrowserState::new(listing);
        let mut actions = Vec::new();
        let offer = Offer::current(&browser, &extensions).unwrap();
        assert_eq!(offer.label(), tr("extensions-install-here"));
        assert!(offer.activate(&mut actions).review);
        assert!(
            matches!(actions.as_slice(), [UiAction::InstallStoreExtension(link)] if link == url)
        );
        actions.clear();
        browser.extension_installing = true;
        Offer::current(&browser, &extensions)
            .unwrap()
            .activate(&mut actions);
        assert!(actions.is_empty());
        browser.extension_installing = false;
        for link in [
            "https://addons.mozilla.org/",
            "https://example.com/#https://addons.mozilla.org/firefox/addon/reader/",
            "https://chromewebstore.google.com.evil.example/detail/abcdefghijklmnopabcdefghijklmnop",
        ] {
            let id = browser.add_tab(0, link);
            browser.select_tab(id);
            assert!(Offer::current(&browser, &extensions).is_none());
        }
        let private = browser.add_private_workspace("Private");
        let id = browser.add_tab(private, listing);
        browser.select_tab(id);
        assert!(Offer::current(&browser, &extensions).is_none());
    }

    #[test]
    fn private_menu_never_offers_management_or_shows_install_errors() {
        let root = tempfile::tempdir().unwrap();
        let mut extensions = installed(root.path());
        extensions.set_pinned(1, true).unwrap();
        let mut browser = BrowserState::new("heion://newtab");
        assert!(for_space(&browser, &extensions).unwrap()[0].pinned);
        let private = browser.add_private_workspace("Private");
        let secret = browser.add_tab(private, "https://example.com/");
        browser.select_tab(secret);
        let entries = for_space(&browser, &extensions);
        assert!(entries.is_none());
        let ctx = egui::Context::default();
        crate::redraw::install_fonts(&ctx);
        let palette = theme::resolve(
            theme::ThemeMode::Light,
            false,
            theme::AccentColor::Sky,
            &theme::Appearance::default(),
        );
        let menu = Menu {
            palette: &palette,
            entries,
            error: Some("example error"),
            offer: None,
        };
        let mut view = View {
            detail: Some(1),
            focus: false,
            review: false,
        };
        let mut actions = Vec::new();
        let mut output = ctx.run_ui(Default::default(), |ui| {
            menu.panel(ui, &mut view, &mut actions);
        });
        output.textures_delta.clear();
        let labels: Vec<_> = output
            .shapes
            .iter()
            .filter_map(|s| match &s.shape {
                Shape::Text(t) => Some(t.galley.text()),
                _ => None,
            })
            .collect();
        assert!(labels.contains(&tr("extensions-private")));
        assert!(!labels.contains(&"Reader"));
        assert!(!labels.contains(&tr("extensions-manage")));
        assert!(!labels.iter().any(|label| label.contains("example error")));
        assert!(actions.is_empty());
    }
}
