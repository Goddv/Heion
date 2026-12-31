//! Navigation above the page when the window can fit it at full size.
//! Its height is independent of page kind and loading state.
use super::*;

pub(super) const HEIGHT: f32 = 54.;
const CLUSTER: f32 = 104.;
const ADDRESS_MIN: f32 = 292.;
const GAP: f32 = 3.;
const SLOT: f32 = extension_menu::BUTTON + GAP;

fn room(window: Rect, sidebar: f32, end: Option<Rect>) -> Rect {
    let right = end.map_or(window.right(), |buttons| buttons.left().min(window.right()));
    Rect::from_min_max(
        pos2(window.left() + sidebar + 10., window.top()),
        pos2(right - 10., window.top() + HEIGHT),
    )
}

fn fits(row: Rect) -> bool {
    row.width() >= 2. * CLUSTER + ADDRESS_MIN + SLOT
}

pub(super) fn available(ctx: &egui::Context, chrome: &ChromeContext) -> bool {
    let window = ctx.content_rect();
    !chrome.page_fullscreen
        && chrome.sidebar_presence > 0.0
        && window.height() >= 430.
        && fits(room(
            window,
            sidebar_width(ctx, chrome.settings),
            chrome.end_window_controls,
        ))
}

/// Keep the address centred while it fits. Extra pins stay in the menu
/// when showing them would take room reserved for the address or navigation.
fn address_rect(row: Rect, wanted: usize) -> (Rect, usize) {
    let spare = row.width() - 2. * CLUSTER - SLOT;
    let pins = wanted.min(((spare - ADDRESS_MIN) / SLOT).floor() as usize);
    let width = (spare - pins as f32 * SLOT).clamp(0., 680.);
    let end = row.right() - CLUSTER - (pins + 1) as f32 * SLOT;
    let centre = pos2(row.center().x.min(end - width * 0.5), row.center().y);
    (
        Rect::from_center_size(centre, vec2(width, 34.)).round_ui(),
        pins,
    )
}

pub(super) fn draw(
    root: &mut Ui,
    chrome: &mut ChromeContext,
    actions: &mut Vec<UiAction>,
    page: Rect,
) {
    let window = root.ctx().content_rect();
    let inset = theme::content_margin(&chrome.palette);
    let row = room(
        window,
        page.left() - window.left() - inset,
        chrome.end_window_controls,
    );
    let band = Rect::from_min_max(
        pos2(page.left() - inset, window.top()),
        pos2(window.right(), page.top()),
    );
    let slide = page.top() - row.bottom();
    // System titlebar heights vary. Follow the measured buttons when
    // there's room for the entire address field above the page.
    #[cfg(target_os = "macos")]
    let row = if let Some(controls) = chrome.window_controls {
        let dy = controls.center().y - row.center().y;
        let limit = (HEIGHT - 34.0) * 0.5;
        row.translate(vec2(0., dy.clamp(-limit, limit)))
    } else {
        row
    };
    let row = row.translate(vec2(0., slide));
    let presence = chrome.sidebar_presence;
    let prepare = |ui: &mut Ui| {
        ui.shrink_clip_rect(band);
        if presence < 1.0 {
            ui.multiply_opacity(presence);
            ui.disable();
        }
    };
    let offer = extension_menu::Offer::current(chrome.browser, chrome.extensions);
    let mut available = row;
    if let Some(offer) = &offer {
        let width = offer.width(root) + GAP;
        // Narrow toolbars still offer the install action in the puzzle menu.
        if row.width() - width >= 2. * CLUSTER + ADDRESS_MIN + SLOT {
            available.max.x -= width;
        }
    }
    let (address, pins) = address_rect(available, extension_menu::pins(chrome).count());
    let mut left = root.new_child(
        egui::UiBuilder::new()
            .id_salt("navigation")
            .max_rect(Rect::from_min_size(row.min, vec2(CLUSTER, HEIGHT)))
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
    );
    prepare(&mut left);
    left.spacing_mut().item_spacing.x = 2.;
    sidebar::navigation(&mut left, chrome, actions);

    let mut centre = root.new_child(
        egui::UiBuilder::new()
            .id_salt("site")
            .max_rect(address)
            .layout(egui::Layout::top_down(egui::Align::Min)),
    );
    prepare(&mut centre);
    draw_address_pill(&mut centre, chrome, actions, address.height());

    let mut extensions = root.new_child(
        egui::UiBuilder::new()
            .id_salt("extension_actions")
            .max_rect(Rect::from_min_max(
                pos2(address.right() + 8., row.top()),
                pos2(row.right() - CLUSTER + 8., row.bottom()),
            ))
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
    );
    prepare(&mut extensions);
    extensions.spacing_mut().item_spacing.x = GAP;
    extension_menu::draw(
        &mut extensions,
        chrome,
        actions,
        pins,
        offer.as_ref(),
        available != row,
    );

    let mut right = root.new_child(
        egui::UiBuilder::new()
            .id_salt("page_actions")
            .max_rect(Rect::from_min_max(
                pos2(row.right() - CLUSTER, row.top()),
                row.max,
            ))
            .layout(egui::Layout::right_to_left(egui::Align::Center)),
    );
    prepare(&mut right);
    right.spacing_mut().item_spacing.x = GAP;
    let palette = chrome.palette;
    let web = chrome
        .browser
        .active_tab()
        .is_some_and(|tab| tab.kind == TabKind::Web);
    let more = icons::labelled_button(&mut right, Icon::More, 19., &palette, true, tr("menu-view"));
    crate::overlay_glass::popup(egui::Popup::menu(&more), root.ctx(), |ui| {
        ui.set_width(245.);
        ui.spacing_mut().item_spacing.y = 2.;
        egui::ScrollArea::vertical()
            .max_height((window.height() - HEIGHT - 28.).max(60.))
            .show(ui, |ui| {
                let entry = |ui: &mut Ui, icon, key, action| {
                    if menu_row(ui, &palette, icon, tr(key)).clicked() {
                        ui.close();
                        Some(action)
                    } else {
                        None
                    }
                };
                if chrome.browser.active_tab().is_some_and(|tab| {
                    crate::find::has_search(tab.kind, !chrome.downloads.items.is_empty())
                }) {
                    actions.extend(entry(ui, Icon::Search, "menu-find", UiAction::FindInPage));
                }
                if web {
                    actions.extend(entry(
                        ui,
                        Icon::ExternalLink,
                        "share-menu",
                        UiAction::Share(None, more.rect),
                    ));
                    if chrome.browser.split_beside().is_some() {
                        let stack = !chrome.browser.split_layout.stacked;
                        actions.extend(entry(ui, Icon::Shuffle, "split-swap", UiAction::SwapSplit));
                        actions.extend(entry(
                            ui,
                            Icon::Stack,
                            if stack {
                                "split-stacked"
                            } else {
                                "split-side-by-side"
                            },
                            UiAction::StackSplit(stack),
                        ));
                    }
                    ui.separator();
                }
                actions.extend(entry(
                    ui,
                    Icon::Tabs,
                    "menu-show-all-tabs",
                    UiAction::OpenTabManager,
                ));
                actions.extend(entry(
                    ui,
                    Icon::Recent,
                    "menu-reopen-closed-tab",
                    UiAction::ReopenClosedTab,
                ));
                actions.extend(entry(
                    ui,
                    Icon::Lock,
                    "space-new-private",
                    UiAction::NewPrivateWorkspace,
                ));
                ui.separator();
                actions.extend(entry(
                    ui,
                    Icon::Clock,
                    "menu-show-history",
                    UiAction::OpenHistory,
                ));
                actions.extend(entry(
                    ui,
                    Icon::Download,
                    "menu-show-downloads",
                    UiAction::OpenDownloads,
                ));
                ui.separator();
                actions.extend(entry(
                    ui,
                    Icon::Sliders,
                    "layout-customize",
                    UiAction::CustomizeChrome,
                ));
                actions.extend(entry(
                    ui,
                    Icon::Gear,
                    "common-settings",
                    UiAction::OpenSettings,
                ));
            });
    });
    let split = chrome.browser.split_beside();
    let can_split = web && (split.is_some() || chrome.browser.split_candidate().is_some());
    let (slot, response) = right.allocate_exact_size(
        vec2(29., 26.),
        if can_split {
            Sense::click()
        } else {
            Sense::hover()
        },
    );
    let label = tr(if split.is_some() {
        "sidebar-close-split-view"
    } else if can_split {
        "menu-split-view"
    } else {
        "split-needs-two-pages"
    });
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, can_split, label));
    let ink = icons::tool_ink(&right, &response, &palette, split.is_some());
    tab_row::paint_split_badge(
        right.painter(),
        Rect::from_center_size(slot.center(), vec2(16., 13.)),
        split.is_none_or(|(_, first)| first),
        split.is_some() && chrome.browser.split_layout.stacked,
        split.is_some(),
        &palette,
        ink,
    );
    if crate::overlay_glass::tooltip(response, &palette, label).clicked() && can_split {
        actions.push(UiAction::ToggleSplit);
    }
    let star = draw_favourite_star(&mut right, chrome, actions);
    draw_favourites_card(root, chrome, actions, star);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn address_and_both_clusters_stay_clear_of_window_controls() {
        for width in [700., 800., 980., 1250., 1900.] {
            for sidebar in [200., 248., 380.] {
                for reserved in [0., 150.] {
                    let win = Rect::from_min_size(pos2(7., 3.), vec2(width, 550.));
                    let end = Rect::from_min_size(
                        win.right_top() - vec2(reserved, 0.),
                        vec2(reserved, 40.),
                    );
                    let row = room(win, sidebar, Some(end));
                    for wanted in [0, 1, 4, 16] {
                        let (field, pins) = address_rect(row, wanted);
                        assert_eq!(fits(row), field.width() >= ADDRESS_MIN);
                        if fits(row) {
                            assert!(pins <= wanted);
                            assert!(pins == wanted || field.width() < ADDRESS_MIN + SLOT);
                            assert!(field.left() >= row.left() + CLUSTER);
                            assert!(
                                field.right() + (pins + 1) as f32 * SLOT <= row.right() - CLUSTER
                            );
                            assert!(row.right() < end.left());
                            assert!(field.width() <= 680.);
                            assert!(field.bottom() < win.top() + HEIGHT);
                        }
                    }
                }
            }
        }
    }
}
