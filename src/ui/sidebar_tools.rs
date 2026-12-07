//! The sidebar's tool row and the profile switcher.

use super::*;

pub(super) const SIDEBAR_ICON: f32 = 17.0;

/// The icon a sidebar shortcut is drawn with.
pub(super) fn sidebar_tool_icon(tool: SidebarTool) -> Icon {
    match tool {
        SidebarTool::History => Icon::History,
        SidebarTool::Downloads => Icon::Download,
        SidebarTool::Settings => Icon::Gear,
        SidebarTool::NewTab => Icon::Browser,
        SidebarTool::NewSpace => Icon::Stack,
        SidebarTool::NewFolder => Icon::Folder,
        SidebarTool::ReopenClosedTab => Icon::Recent,
        SidebarTool::Notifications => Icon::Bell,
        SidebarTool::Updates => Icon::Sync,
        SidebarTool::CustomizeLayout => Icon::Sliders,
    }
}

/// What pressing a sidebar shortcut does.
pub(super) fn sidebar_tool_action(tool: SidebarTool) -> UiAction {
    match tool {
        SidebarTool::History => UiAction::OpenHistory,
        SidebarTool::Downloads => UiAction::OpenDownloads,
        SidebarTool::Settings => UiAction::OpenSettings,
        SidebarTool::NewTab => UiAction::OpenCommand(CommandMode::NewTab),
        SidebarTool::NewSpace => UiAction::NewWorkspace,
        SidebarTool::NewFolder => UiAction::NewFolder(None),
        SidebarTool::ReopenClosedTab => UiAction::ReopenClosedTab,
        SidebarTool::Notifications => UiAction::ToggleNotifications,
        SidebarTool::Updates => UiAction::OpenUpdates,
        SidebarTool::CustomizeLayout => UiAction::CustomizeChrome,
    }
}

/// The shortcuts at the foot of the sidebar, then a plus to add more.
///
/// Each one is dragged sideways to move it, the row making room as it goes,
/// and right-clicked to take it off. The plus lists the ones not shown.
pub(super) fn draw_sidebar_tools(
    ui: &mut Ui,
    chrome: &mut ChromeContext,
    actions: &mut Vec<UiAction>,
) {
    let palette = chrome.palette;
    let active_kind = chrome.browser.active_tab().map(|tab| tab.kind);
    let tools = chrome.settings.sidebar_tools.clone();
    let size = vec2(SIDEBAR_ICON + 12.0, SIDEBAR_ICON + 8.0);
    let mut slots = Vec::with_capacity(tools.len());
    let mut dragged = None;
    let mut remove = None;
    let mut downloads_anchor = None;
    for (index, &tool) in tools.iter().enumerate() {
        let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
        slots.push(rect);
        // Keyed by the shortcut rather than its place, so a drag carries on
        // with the same one as the row reorders under it.
        let response = ui.interact(
            rect,
            Id::unique("heion_sidebar_tool").with(tool as u8),
            Sense::click_and_drag(),
        );
        let lifted = response.dragged();
        if lifted {
            ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
            dragged = Some(index);
        }
        // The shortcut to the page in front is marked, as Stitch marks it.
        let current = match tool {
            SidebarTool::Settings => active_kind == Some(TabKind::Settings),
            SidebarTool::History => active_kind == Some(TabKind::History),
            SidebarTool::Downloads => active_kind == Some(TabKind::Downloads),
            _ => false,
        };
        if current {
            ui.painter().rect_filled(
                rect,
                palette.corner(Tier::Row),
                palette.accent.gamma_multiply(0.16),
            );
        }
        icons::paint_icon_button(
            ui,
            &response,
            sidebar_tool_icon(tool),
            SIDEBAR_ICON,
            &palette,
        );
        if current {
            // The page in front, marked the way the address pill marks it.
            icons::draw_icon(
                ui.painter(),
                Rect::from_center_size(rect.center(), vec2(SIDEBAR_ICON, SIDEBAR_ICON)),
                sidebar_tool_icon(tool),
                palette.accent,
            );
        }
        let mut hint = tool.label().to_owned();
        if tool == SidebarTool::Downloads {
            downloads_anchor = Some(rect);
            let active = chrome.downloads.active_count();
            if active > 0 {
                // A ring round the icon fills as the downloads arrive; one
                // whose size is unknown goes round instead.
                let centre = rect.center();
                let radius = rect.height() * 0.5 - 1.0;
                ui.painter().circle_stroke(
                    centre,
                    radius,
                    Stroke::new(2.0, palette.accent.gamma_multiply(0.25)),
                );
                let (start, sweep) = match chrome.downloads.overall_fraction() {
                    Some(fraction) => (
                        -std::f32::consts::FRAC_PI_2,
                        fraction * std::f32::consts::TAU,
                    ),
                    None => {
                        let time = ui.input(|input| input.time) as f32;
                        (time * 4.0, 1.4)
                    },
                };
                let points: Vec<_> = (0..=32)
                    .map(|step| {
                        let angle = start + sweep * step as f32 / 32.0;
                        centre + radius * vec2(angle.cos(), angle.sin())
                    })
                    .collect();
                ui.painter()
                    .add(egui::Shape::line(points, Stroke::new(2.0, palette.accent)));
                ui.ctx()
                    .request_repaint_after(std::time::Duration::from_millis(100));
                hint = crate::l10n::message("chrome-downloads-active", [("count", active.into())]);
            }
        }
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &hint));
        crate::overlay_glass::context_menu(&response, |ui| {
            if ui.button(tr("sidebar-tool-remove")).clicked() {
                remove = Some(index);
                ui.close();
            }
        });
        let response = if lifted {
            response
        } else {
            crate::overlay_glass::tooltip(response, &palette, hint)
        };
        if response.clicked() {
            actions.push(sidebar_tool_action(tool));
        }
        if response.drag_stopped() {
            actions.push(UiAction::PersistSettings);
        }
    }

    // A shortcut being dragged moves into whichever slot the pointer is over.
    if let Some(from) = dragged
        && let Some(pointer) = ui.ctx().pointer_interact_pos()
        && let Some(to) = slots
            .iter()
            .position(|slot| (slot.left()..=slot.right()).contains(&pointer.x))
        && to != from
    {
        let tool = chrome.settings.sidebar_tools.remove(from);
        chrome.settings.sidebar_tools.insert(to, tool);
    }
    if let Some(index) = remove {
        chrome.settings.sidebar_tools.remove(index);
        actions.push(UiAction::SettingsChanged);
    }

    let missing: Vec<SidebarTool> = SidebarTool::ALL
        .into_iter()
        .filter(|tool| !chrome.settings.sidebar_tools.contains(tool))
        .collect();
    if !missing.is_empty() {
        let add = icons::labelled_button(
            ui,
            Icon::Plus,
            SIDEBAR_ICON,
            &palette,
            true,
            tr("sidebar-tool-add"),
        );
        let popup = egui::Popup::from_toggle_button_response(&add)
            .gap(6.0)
            .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside);
        crate::overlay_glass::popup(popup, ui.ctx(), |ui| {
            ui.set_width(210.0);
            ui.label(
                RichText::new(tr("sidebar-tool-add"))
                    .size(11.5)
                    .color(palette.text_muted),
            );
            for tool in missing {
                let response = menu_row(ui, &palette, sidebar_tool_icon(tool), tool.label());
                if response.clicked() {
                    chrome.settings.sidebar_tools.push(tool);
                    actions.push(UiAction::SettingsChanged);
                    ui.close();
                }
            }
        });
    }

    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
        profile_switcher(ui, &palette, actions);
    });

    if let Some(anchor) = downloads_anchor {
        draw_downloads_card(ui, chrome, actions, anchor);
    }
}

/// The profile in use, at the right end of the sidebar's foot: its picture,
/// and a menu of every profile to open another, add one or manage them.
pub(super) fn profile_switcher(ui: &mut Ui, palette: &Palette, actions: &mut Vec<UiAction>) {
    use crate::profiles;
    // Shared with the Profiles section of Settings, so a change made there
    // shows here at once.
    let id = Id::unique("heion_profiles");
    let registry = ui
        .ctx()
        .data(|data| data.get_temp::<profiles::Registry>(id))
        .unwrap_or_else(|| {
            let registry = profiles::load();
            ui.ctx()
                .data_mut(|data| data.insert_temp(id, registry.clone()));
            registry
        });
    let in_use = profiles::active();
    let current = registry
        .get(in_use)
        .cloned()
        .unwrap_or_else(|| profiles::Profile {
            id: in_use.to_owned(),
            ..Default::default()
        });
    let size = vec2(SIDEBAR_ICON + 12.0, SIDEBAR_ICON + 8.0);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    if response.hovered() {
        ui.painter()
            .rect_filled(rect, palette.corner(Tier::Row), palette.surface_hover);
    }
    let avatar =
        Rect::from_center_size(rect.center(), vec2(SIDEBAR_ICON + 3.0, SIDEBAR_ICON + 3.0));
    paint_profile_avatar(ui, avatar, &current.id, &current.label());
    let label = tr("profiles-title");
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label));
    let response = crate::overlay_glass::tooltip(response, palette, current.label())
        .on_hover_cursor(CursorIcon::PointingHand);
    let popup = egui::Popup::menu(&response)
        .gap(6.0)
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside);
    crate::overlay_glass::popup(popup, ui.ctx(), |ui| {
        // A menu sizes itself to what it is given, which here is the whole
        // window; held to the width of a menu instead.
        ui.set_width(220.0);
        ui.label(RichText::new(label).size(11.5).color(palette.text_muted));
        for profile in &registry.profiles {
            let (row, clicked) = {
                let (row, response) =
                    ui.allocate_exact_size(vec2(ui.available_width(), 34.0), Sense::click());
                if response.hovered() {
                    ui.painter()
                        .rect_filled(row, CornerRadius::same(7), palette.surface_hover);
                }
                (
                    row,
                    response.on_hover_cursor(CursorIcon::PointingHand).clicked(),
                )
            };
            paint_profile_avatar(
                ui,
                Rect::from_center_size(pos2(row.left() + 16.0, row.center().y), vec2(24.0, 24.0)),
                &profile.id,
                &profile.label(),
            );
            ui.painter().text(
                pos2(row.left() + 36.0, row.center().y),
                Align2::LEFT_CENTER,
                profile.label(),
                FontId::proportional(13.0),
                palette.text,
            );
            if profile.id == in_use {
                icons::draw_icon(
                    ui.painter(),
                    Rect::from_center_size(
                        pos2(row.right() - 14.0, row.center().y),
                        vec2(14.0, 14.0),
                    ),
                    Icon::Check,
                    palette.accent,
                );
            } else if clicked {
                actions.push(UiAction::SwitchProfile(profile.id.clone()));
                ui.close();
            }
        }
        ui.separator();
        if menu_row(ui, palette, Icon::UserPlus, tr("profiles-add")).clicked()
            || menu_row(ui, palette, Icon::Gear, tr("profiles-manage")).clicked()
        {
            actions.push(UiAction::OpenSettingsSection(
                crate::state::SettingsSection::General,
            ));
            ui.close();
        }
    });
}

/// One row of a small menu: an icon in its own column, then the label, with
/// a hover fill across the row.
pub(crate) fn menu_row(ui: &mut Ui, palette: &Palette, icon: Icon, label: &str) -> egui::Response {
    let width = ui.available_width().max(170.0);
    let (row, response) = ui.allocate_exact_size(vec2(width, 28.0), Sense::click());
    if response.hovered() {
        ui.painter()
            .rect_filled(row, CornerRadius::same(7), palette.surface_hover);
    }
    icons::draw_icon(
        ui.painter(),
        Rect::from_center_size(pos2(row.left() + 14.0, row.center().y), vec2(15.0, 15.0)),
        icon,
        palette.text_muted,
    );
    ui.painter().text(
        pos2(row.left() + 32.0, row.center().y),
        Align2::LEFT_CENTER,
        label,
        FontId::proportional(13.0),
        palette.text,
    );
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::MenuItem, true, label));
    response.on_hover_cursor(CursorIcon::PointingHand)
}

// ── Autohide reveal ────────────────────────────────────────────────────────
