//! The sidebar's tool row and the profile switcher.

use super::*;

pub(super) const SIDEBAR_ICON: f32 = 17.0;

const BUTTON: egui::Vec2 = vec2(SIDEBAR_ICON + 12.0, SIDEBAR_ICON + 8.0);
const ROW_GAP: f32 = 4.0;

/// Reserve a place for the avatar and, while tools remain, the add button.
/// A narrow sidebar can still show the default set in one row.
pub(super) struct ToolLayout {
    columns: usize,
    rows: usize,
    gap: f32,
}

impl ToolLayout {
    pub(super) fn new(width: f32, tools: usize) -> Self {
        let count = tools + usize::from(tools < SidebarTool::ALL.len()) + 1;
        let inside = width - 12.0;
        let capacity = ((inside + ROW_GAP) / (BUTTON.x + ROW_GAP)).floor() as usize;
        // Balance wrapped rows so the profile never occupies a row on its own.
        let rows = count.div_ceil(capacity.max(2));
        let columns = count.div_ceil(rows);
        let gap = (inside - BUTTON.x * columns as f32) / (columns - 1) as f32;
        Self {
            columns,
            rows,
            gap: if rows == 1 { gap.min(8.0) } else { gap },
        }
    }

    pub(super) fn height(&self) -> f32 {
        10.0 + self.rows as f32 * (BUTTON.y + ROW_GAP) - ROW_GAP
    }

    fn slot(&self, origin: egui::Pos2, index: usize) -> Rect {
        let offset = vec2(
            (index % self.columns) as f32 * (BUTTON.x + self.gap),
            (index / self.columns) as f32 * (BUTTON.y + ROW_GAP) + 5.0,
        );
        Rect::from_min_size(origin + offset, BUTTON)
    }
}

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
/// Each one is dragged to move it, the row making room as it goes,
/// and right-clicked to take it off. The plus lists the ones not shown.
pub(super) fn draw_sidebar_tools(
    ui: &mut Ui,
    chrome: &mut ChromeContext,
    actions: &mut Vec<UiAction>,
    layout: ToolLayout,
) {
    let palette = chrome.palette;
    let active_kind = chrome.browser.active_tab().map(|tab| tab.kind);
    let tools = chrome.settings.sidebar_tools.clone();
    let bounds = ui.max_rect();
    let mut slots = Vec::with_capacity(tools.len());
    let mut dragged = None;
    let mut remove = None;
    let mut downloads_anchor = None;
    for (index, &tool) in tools.iter().enumerate() {
        let rect = layout.slot(bounds.min, index);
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
            SidebarTool::Updates => active_kind == Some(TabKind::Updates),
            _ => false,
        };
        if current {
            ui.painter().rect_filled(
                rect,
                palette.corner(Tier::Row),
                palette
                    .accent
                    .gamma_multiply(if palette.dark { 0.32 } else { 0.24 }),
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
                palette.accent_ink(),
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
                    None if palette.material.animation <= 0.0 => (0.0, 1.4),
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

    // Include the vertical position once the shortcuts occupy several rows.
    if let Some(from) = dragged
        && let Some(pointer) = ui.ctx().pointer_interact_pos()
        && let Some(to) = slots
            .iter()
            .position(|slot| slot.expand2(vec2(0.0, ROW_GAP * 0.5)).contains(pointer))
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
        let mut slot = ui.new_child(
            egui::UiBuilder::new()
                .id_salt("add_tool")
                .max_rect(layout.slot(bounds.min, tools.len())),
        );
        let add = icons::labelled_button(
            &mut slot,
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

    let avatar = Rect::from_min_size(bounds.max - BUTTON - vec2(0.0, 5.0), BUTTON);
    let mut slot = ui.new_child(egui::UiBuilder::new().id_salt("profile").max_rect(avatar));
    profile_switcher(&mut slot, &palette, chrome.profiles, actions);

    if let Some(anchor) = downloads_anchor {
        draw_downloads_card(ui, chrome, actions, anchor);
    }
}

/// The profile in use, at the right end of the sidebar's foot: its picture,
/// and a menu of every profile to open another, add one or manage them.
pub(super) fn profile_switcher(
    ui: &mut Ui,
    palette: &Palette,
    shown: &crate::profiles::Shown,
    actions: &mut Vec<UiAction>,
) {
    use crate::profiles;
    let registry = &shown.registry;
    let in_use = shown.active.as_str();
    let current = registry
        .get(in_use)
        .cloned()
        .unwrap_or_else(|| profiles::Profile {
            id: in_use.to_owned(),
            ..Default::default()
        });
    let (rect, response) = ui.allocate_exact_size(BUTTON, Sense::click());
    if response.has_focus() {
        icons::paint_focus(ui, palette, rect, Tier::Row);
    }
    if response.hovered() {
        ui.painter()
            .rect_filled(rect, palette.corner(Tier::Row), palette.surface_hover);
    }
    let avatar =
        Rect::from_center_size(rect.center(), vec2(SIDEBAR_ICON + 3.0, SIDEBAR_ICON + 3.0));
    paint_profile_avatar(ui, avatar, shown, &current.id, &current.label());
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
                        .rect_filled(row, palette.corner(Tier::Row), palette.surface_hover);
                }
                if response.has_focus() {
                    icons::paint_focus(ui, palette, row, Tier::Row);
                }
                response.widget_info(|| {
                    egui::WidgetInfo::selected(
                        egui::Role::MenuItem,
                        true,
                        profile.id == in_use,
                        profile.label(),
                    )
                });
                (
                    row,
                    response.on_hover_cursor(CursorIcon::PointingHand).clicked(),
                )
            };
            paint_profile_avatar(
                ui,
                Rect::from_center_size(pos2(row.left() + 16.0, row.center().y), vec2(24.0, 24.0)),
                shown,
                &profile.id,
                &profile.label(),
            );
            menu_label(ui, palette, row, 36.0, 26.0, &profile.label());
            if profile.id == in_use {
                icons::draw_icon(
                    ui.painter(),
                    Rect::from_center_size(
                        pos2(row.right() - 14.0, row.center().y),
                        vec2(14.0, 14.0),
                    ),
                    Icon::Check,
                    palette.accent_ink(),
                );
            } else if clicked {
                actions.push(UiAction::SwitchProfile(profile.id.clone()));
                ui.close();
            }
        }
        ui.separator();
        if menu_row(ui, palette, Icon::UserPlus, tr("profiles-add")).clicked() {
            actions.push(UiAction::OpenSetting("profiles-new-name"));
            ui.close();
        } else if menu_row(ui, palette, Icon::Gear, tr("profiles-manage")).clicked() {
            actions.push(UiAction::OpenSetting("profiles-title"));
            ui.close();
        }
    });
}

/// One row of a small menu: an icon in its own column, then the label, with
/// a hover fill across the row.
pub(crate) fn menu_row(ui: &mut Ui, palette: &Palette, icon: Icon, label: &str) -> egui::Response {
    menu_row_inset(ui, palette, icon, label, 6.)
}

pub(super) fn menu_row_inset(
    ui: &mut Ui,
    palette: &Palette,
    icon: Icon,
    label: &str,
    end: f32,
) -> egui::Response {
    let width = ui.available_width().max(170.0);
    let (row, response) = ui.allocate_exact_size(vec2(width, 30.), Sense::click());
    if response.gained_focus() {
        response.scroll_to_me_animation(None, egui::style::ScrollAnimation::none());
    }
    let over = glass::ease_out(ui.ctx().animate_bool_with_time(
        response.id.with("menu_hover"),
        response.hovered() || response.has_focus(),
        palette.material.animation.min(0.11),
    ));
    if over > 0. {
        ui.painter().rect_filled(
            row,
            palette.rounding(Tier::Row, row),
            palette.accent.gamma_multiply(over * 0.16),
        );
    }
    icons::draw_icon(
        ui.painter(),
        Rect::from_center_size(pos2(row.left() + 15., row.center().y), vec2(16., 16.)),
        icon,
        theme::mix(palette.text_muted, palette.accent_ink(), over),
    );
    if response.has_focus() {
        icons::paint_focus(ui, palette, row, Tier::Row);
    }
    menu_label(ui, palette, row, 34., end, label);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::MenuItem, true, label));
    response.on_hover_cursor(CursorIcon::PointingHand)
}

fn menu_label(ui: &Ui, palette: &Palette, row: Rect, left: f32, right: f32, text: &str) {
    let mut job = egui::text::LayoutJob::simple_singleline(
        text.to_owned(),
        FontId::proportional(13.0),
        palette.text,
    );
    job.wrap = egui::text::TextWrapping::truncate_at_width((row.width() - left - right).max(0.0));
    let label = ui.painter().layout_job(job);
    let at = pos2(row.left() + left, row.center().y - label.size().y * 0.5);
    ui.painter().galley(at, label, palette.text);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn short_menu_reveals_its_last_command_when_it_gains_focus() {
        let ctx = egui::Context::default();
        let palette = theme::resolve(
            theme::ThemeMode::Dark,
            true,
            theme::AccentColor::Blue,
            &theme::Appearance::default(),
        );
        let mut last = None;
        let mut visible = false;
        for frame in 0..4 {
            let mut output = ctx.run_ui(Default::default(), |ui| {
                if frame == 1
                    && let Some(id) = last
                {
                    ui.memory_mut(|memory| memory.request_focus(id));
                }
                egui::ScrollArea::vertical()
                    .max_height(90.0)
                    .show(ui, |ui| {
                        for _ in 0..10 {
                            menu_row(ui, &palette, Icon::Search, "Menu item");
                        }
                        let row = menu_row(ui, &palette, Icon::Gear, "Settings");
                        last = Some(row.id);
                        visible = ui.clip_rect().contains_rect(row.rect);
                    });
            });
            output.textures_delta.clear();
            if frame == 0 {
                assert!(!visible);
            }
        }
        assert!(visible);
    }

    #[test]
    fn tools_leave_the_profile_reachable_at_every_sidebar_width() {
        for width in [178.0, 226.0, 358.0] {
            for tools in 0..=SidebarTool::ALL.len() {
                let layout = ToolLayout::new(width, tools);
                if tools == SidebarTool::DEFAULT.len() {
                    assert_eq!(layout.rows, 1);
                }
                let buttons = tools + usize::from(tools < SidebarTool::ALL.len());
                assert!(buttons > (layout.rows - 1) * layout.columns);
                let bounds = Rect::from_min_size(pos2(0.0, 0.0), vec2(width, layout.height()))
                    .shrink2(vec2(6.0, 0.0));
                let avatar = Rect::from_min_size(bounds.max - BUTTON - vec2(0.0, 5.0), BUTTON);
                for i in 0..buttons {
                    let slot = layout.slot(bounds.min, i);
                    assert!(bounds.expand(0.01).contains_rect(slot));
                    assert!(!slot.intersects(avatar));
                }
            }
        }
    }
}
