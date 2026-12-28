use crate::state::{FolderId, Tab, TabFolder};

use super::*;

#[derive(Clone, Copy)]
struct WorkspaceSwitch {
    /// egui's clock when the switch began, so the chrome reads no clock of
    /// its own.
    started: f64,
    forward: bool,
}

pub(crate) fn animate_workspace_switch(ctx: &egui::Context, forward: bool) {
    let motion = WorkspaceSwitch {
        started: ctx.input(|input| input.time),
        forward,
    };
    ctx.data_mut(|data| data.insert_temp(Id::unique("workspace_switch"), motion));
}

fn workspace_motion(ui: &Ui, palette: &Palette) -> (f32, f32) {
    let id = Id::unique("workspace_switch");
    let ctx = ui.ctx();
    let Some(motion) = ctx.data(|data| data.get_temp::<WorkspaceSwitch>(id)) else {
        return (0.0, 1.0);
    };
    let duration = palette.material.animation * 1.35;
    let elapsed = (ctx.input(|input| input.time) - motion.started).max(0.0) as f32;
    if elapsed >= duration {
        ctx.data_mut(|data| data.remove::<WorkspaceSwitch>(id));
        return (0.0, 1.0);
    }
    ui.request_repaint();
    let t = glass::ease_out(elapsed / duration);
    let direction = if motion.forward { 1.0 } else { -1.0 };
    (direction * 28.0 * (1.0 - t), 0.55 + 0.45 * t)
}

pub(super) fn tab_list_origin_id() -> Id {
    Id::unique("tab_list_origin")
}

/// The list every tab in every Space belongs to, for [`motion::note_items`].
pub(super) fn tab_list_id() -> Id {
    Id::unique("tab_list")
}

/// Where a tab's row was last drawn and what it said, so the row can fade out
/// in place once the tab closes.
#[derive(Clone)]
pub(super) struct TabTrace {
    pub rect: Rect,
    pub title: std::sync::Arc<str>,
    pub frame: u64,
    pub space: usize,
}

pub(super) fn tab_trace_id(tab: crate::state::TabId) -> Id {
    Id::unique(("tab_trace", tab))
}

#[derive(Clone)]
struct ClosingTab {
    trace: TabTrace,
    started: f64,
}

fn closing_tabs_id() -> Id {
    Id::unique("closing_tabs")
}

/// Mark tabs that have appeared since the last frame, so their rows grow in,
/// and keep the rows of tabs that have just closed so they can fade out.
fn note_tab_changes(ctx: &egui::Context, spaces: &[crate::state::Workspace], active: usize) {
    let current = spaces
        .iter()
        .flat_map(|space| space.tabs.iter().map(|tab| tab.id))
        .collect();
    let gone = motion::note_items(ctx, tab_list_id(), current);
    if gone.is_empty() {
        return;
    }
    let frame = ctx.cumulative_frame_nr();
    let now = ctx.input(|input| input.time);
    ctx.data_mut(|data| {
        let mut closing: Vec<ClosingTab> = data
            .get_temp::<std::sync::Arc<Vec<ClosingTab>>>(closing_tabs_id())
            .map(|closing| closing.as_ref().clone())
            .unwrap_or_default();
        for tab in gone {
            let Some(trace) = data.get_temp::<TabTrace>(tab_trace_id(tab)) else {
                continue;
            };
            data.remove::<TabTrace>(tab_trace_id(tab));
            // Only a row that was on screen a moment ago, in the Space still
            // shown. Closing a Space or a tab inside a collapsed folder has
            // no row to fade.
            if trace.frame + 1 >= frame && trace.space == active {
                closing.push(ClosingTab {
                    trace,
                    started: now,
                });
            }
        }
        data.insert_temp(closing_tabs_id(), std::sync::Arc::new(closing));
    });
}

/// Fade out the rows of tabs that have just closed, where they were, while the
/// rows below slide up over them. Painted before the rows themselves.
fn paint_closing_tabs(ui: &Ui, palette: &Palette) {
    let ctx = ui.ctx();
    let Some(closing) =
        ctx.data(|data| data.get_temp::<std::sync::Arc<Vec<ClosingTab>>>(closing_tabs_id()))
    else {
        return;
    };
    let duration = palette.material.animation;
    let painter = ui.painter();
    let mut left = Vec::with_capacity(closing.len());
    for tab in closing.iter() {
        let Some(t) = motion::outro(ctx, tab.started, duration) else {
            continue;
        };
        left.push(tab.clone());
        let fade = 1.0 - t;
        let full = tab.trace.rect;
        let rect = Rect::from_center_size(
            full.center(),
            vec2(full.width(), full.height() * (1.0 - 0.35 * t)),
        );
        painter.rect_filled(
            rect,
            palette.corner(Tier::Row),
            palette.surface_hover.gamma_multiply(fade),
        );
        let mut title = egui::text::LayoutJob::simple_singleline(
            tab.trace.title.to_string(),
            FontId::proportional(13.5),
            palette.text_muted.gamma_multiply(fade),
        );
        title.wrap = egui::text::TextWrapping::truncate_at_width((full.width() - 72.0).max(0.0));
        let title = painter.layout_job(title);
        painter.galley(
            pos2(
                full.min.x + 34.0 + 6.0 * t,
                rect.center().y - title.size().y / 2.0,
            ),
            title,
            palette.text_muted,
        );
    }
    ctx.data_mut(|data| {
        if left.is_empty() {
            data.remove::<std::sync::Arc<Vec<ClosingTab>>>(closing_tabs_id());
        } else if left.len() != closing.len() {
            data.insert_temp(closing_tabs_id(), std::sync::Arc::new(left));
        }
    });
}

fn folder_intro_id(id: FolderId) -> Id {
    Id::unique(("folder_intro", id))
}

pub(crate) fn animate_folder_creation(ctx: &egui::Context, id: FolderId) {
    ctx.animate_bool_with_time(folder_intro_id(id), false, 0.0);
}

fn header(ui: &mut Ui, chrome: &mut ChromeContext, actions: &mut Vec<UiAction>) {
    let active = chrome.browser.active_workspace;
    let browser = &mut chrome.browser;
    let palette = &chrome.palette;
    let (_, row) = ui.allocate_space(vec2(ui.available_width(), 34.0));
    let shown = browser.space_colour(active, chrome.settings.space_colour);
    let editing = browser
        .workspace_edit
        .as_mut()
        .filter(|(index, _)| *index == active);
    let material = editing.as_ref().map(|_| {
        let surface = crate::overlay_glass::Surface::begin(ui);
        paint_tab_selection(ui, row, palette, 1.0);
        surface
    });
    let dot = pos2(row.left() + 11.0, row.center().y);
    ui.painter().circle_filled(dot, 4.0, shown);
    let mut name_rect = row;
    name_rect.min.x += 22.0;
    let editor_id = ui.scope_id().with(("workspace_name", active));
    if let (Some((_, name)), Some(material)) = (editing, material) {
        let done = edit_name(
            ui,
            row,
            (name_rect.left(), 14.0),
            editor_id,
            name,
            palette,
            |name| {
                actions.push(UiAction::RenameWorkspace(active, name));
            },
        );
        material.finish(ui, row, crate::overlay_glass::Role::Tab);
        // A Space that was only just made is asked for its colour as well as
        // its name. The next colour in turn starts out picked, so saving the
        // name straight away keeps it.
        if browser.workspace_is_new {
            let chosen = browser
                .workspaces
                .get(active)
                .and_then(|space| space.colour);
            if let Some(colour) = new_space_colour(ui, palette, shown, chosen) {
                actions.push(UiAction::SetSpaceColour(active, Some(colour)));
            }
        }
        if done {
            browser.workspace_edit = None;
            browser.workspace_is_new = false;
        }
        return;
    }

    let space = &browser.workspaces[active];
    let mut tools = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(row)
            .layout(egui::Layout::right_to_left(egui::Align::Center)),
    );
    tools.spacing_mut().item_spacing.x = 1.0;
    let add = button(&mut tools, Icon::Plus, tr("sidebar-create"), palette);
    crate::overlay_glass::popup(egui::Popup::menu(&add), ui.ctx(), |ui| {
        ui.set_width(200.0);
        if menu_row(ui, palette, Icon::Folder, tr("sidebar-new-folder")).clicked() {
            actions.push(UiAction::NewFolder(None));
            ui.close();
        }
        if menu_row(ui, palette, Icon::Stack, tr("chrome-new-workspace")).clicked() {
            actions.push(UiAction::NewWorkspace);
            ui.close();
        }
        if menu_row(ui, palette, Icon::Lock, tr("space-new-private")).clicked() {
            actions.push(UiAction::NewPrivateWorkspace);
            ui.close();
        }
    });
    if browser.workspaces.len() > 1 {
        if button(
            &mut tools,
            Icon::Forward,
            tr("gesture-next-workspace"),
            palette,
        )
        .clicked()
        {
            actions.push(UiAction::CycleWorkspace { forward: true });
        }
        if button(
            &mut tools,
            Icon::Back,
            tr("gesture-previous-workspace"),
            palette,
        )
        .clicked()
        {
            actions.push(UiAction::CycleWorkspace { forward: false });
        }
    }
    name_rect.max.x = tools.min_rect().left() - 4.0;
    let name = &space.name;
    let response = ui.interact(name_rect, editor_id.with("heading"), Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name));
    let mut label_rect = name_rect;
    if chrome.settings.show_tab_counts {
        let count = ui.painter().text(
            pos2(label_rect.right() - 2.0, label_rect.center().y),
            Align2::RIGHT_CENTER,
            space
                .tabs
                .iter()
                .filter(|tab| tab.kind != TabKind::Tabs)
                .count()
                .to_string(),
            FontId::proportional(11.0),
            palette.text_muted,
        );
        label_rect.max.x = count.left() - 6.0;
    }
    // A private Space wears a lock before its name.
    if space.private {
        let lock = Rect::from_center_size(
            pos2(label_rect.min.x + 7.0, label_rect.center().y),
            vec2(13.0, 13.0),
        );
        icons::draw_icon(ui.painter(), lock, Icon::Lock, palette.accent_ink());
        label_rect.min.x += 19.0;
    }
    crate::overlay_glass::row_label(
        ui,
        label_rect,
        name,
        FontId::proportional(14.0),
        palette.text,
    );
    if response.has_focus() {
        icons::paint_focus(ui, palette, name_rect, Tier::Control);
    }
    let mut rename = response.double_clicked()
        || (response.has_focus()
            && ui.input(|input| input.key_pressed(Key::Enter) || input.key_pressed(Key::Space)));
    let chosen = space.colour;
    crate::overlay_glass::context_menu(&response, |ui| {
        if ui.button(tr("common-rename")).clicked() {
            rename = true;
            ui.close();
        }
        ui.separator();
        ui.label(
            RichText::new(tr("space-colour"))
                .size(11.5)
                .color(palette.text_muted),
        );
        if let Some(colour) = space_colour_swatches(ui, palette, shown, chosen, false) {
            actions.push(UiAction::SetSpaceColour(active, colour));
            ui.close();
        }
        ui.separator();
        if space.private {
            if browser.workspaces.len() > 1 && ui.button(tr("space-close-private")).clicked() {
                actions.push(UiAction::ClosePrivateSpace(active));
                ui.close();
            }
        } else if browser.can_remove_workspace(active)
            && ui.button(tr("sidebar-delete-space")).clicked()
        {
            actions.push(UiAction::RemoveWorkspace(active));
            ui.close();
        }
    });
    if rename {
        browser.folder_edit = None;
        browser.workspace_edit = Some((active, name.clone()));
        browser.workspace_is_new = false;
    }
    response.on_hover_text(name);
}

/// One round colour swatch: it swells a little under the pointer and is
/// ringed when it is the one chosen.
fn colour_swatch(
    ui: &mut Ui,
    palette: &Palette,
    colour: Color32,
    selected: bool,
) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(vec2(24.0, 24.0), Sense::click());
    let t = ui.ctx().animate_bool(response.id, selected);
    let hover = ui
        .ctx()
        .animate_bool(response.id.with("hover"), response.hovered());
    ui.painter()
        .circle_filled(rect.center(), 8.0 + t + hover, colour);
    if t > 0.0 {
        ui.painter()
            .circle_stroke(rect.center(), 11.0, Stroke::new(1.5 * t, palette.text));
    }
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::Role::RadioButton, true, selected, tr("space-colour"))
    });
    response.on_hover_cursor(CursorIcon::PointingHand)
}

/// The colour row under a new Space's name: the swatches, with the one it is
/// shown in marked, so the colour it would get anyway reads as the choice.
fn new_space_colour(
    ui: &mut Ui,
    palette: &Palette,
    shown: Color32,
    chosen: Option<[u8; 3]>,
) -> Option<[u8; 3]> {
    let mut picked = None;
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        ui.add_space(8.0);
        ui.label(
            RichText::new(tr("space-colour"))
                .size(11.5)
                .color(palette.text_muted),
        );
    });
    ui.horizontal_wrapped(|ui| {
        ui.add_space(4.0);
        ui.spacing_mut().item_spacing = vec2(2.0, 2.0);
        for colour in theme::SPACE_SWATCHES {
            let rgb = [colour.r(), colour.g(), colour.b()];
            let selected = chosen.map_or(colour == shown, |chosen| chosen == rgb);
            if colour_swatch(ui, palette, colour, selected).clicked() {
                picked = Some(rgb);
            }
        }
    });
    ui.add_space(4.0);
    picked
}

/// A row of swatches for a Space's colour, with "Automatic" to return to the
/// colour its position gives it. `custom` adds a swatch that opens a colour
/// picker, for places that can hold a popup of their own.
///
/// Returns the new choice when one is made: `Some(None)` for automatic.
pub(super) fn space_colour_swatches(
    ui: &mut Ui,
    palette: &Palette,
    shown: Color32,
    chosen: Option<[u8; 3]>,
    custom: bool,
) -> Option<Option<[u8; 3]>> {
    let mut picked = None;
    let swatch =
        |ui: &mut Ui, colour: Color32, selected: bool| colour_swatch(ui, palette, colour, selected);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(2.0, 2.0);
        for colour in theme::SPACE_SWATCHES {
            let rgb = [colour.r(), colour.g(), colour.b()];
            if swatch(ui, colour, chosen == Some(rgb)).clicked() {
                picked = Some(Some(rgb));
            }
        }
        if custom {
            let preset = chosen.is_some_and(|rgb| {
                theme::SPACE_SWATCHES
                    .iter()
                    .any(|colour| [colour.r(), colour.g(), colour.b()] == rgb)
            });
            let own = chosen.is_some() && !preset;
            let response = swatch(ui, shown, own).on_hover_text(tr("space-colour-custom"));
            icons::draw_icon(
                ui.painter(),
                Rect::from_center_size(response.rect.center(), vec2(10.0, 10.0)),
                Icon::Pencil,
                if super::text::color_is_light(shown) {
                    Color32::from_black_alpha(150)
                } else {
                    Color32::from_white_alpha(210)
                },
            );
            let popup = egui::Popup::from_toggle_button_response(&response)
                .gap(6.0)
                .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside);
            crate::overlay_glass::popup(popup, ui.ctx(), |ui| {
                ui.spacing_mut().slider_width = 232.0;
                let mut colour = shown;
                if egui::color_picker::color_picker_color32(
                    ui,
                    &mut colour,
                    egui::color_picker::Alpha::Opaque,
                ) {
                    picked = Some(Some([colour.r(), colour.g(), colour.b()]));
                }
                if ui.button(tr("common-done")).clicked() {
                    ui.close();
                }
            });
        }
    });
    let automatic = ui.add_enabled(
        chosen.is_some(),
        egui::Button::selectable(chosen.is_none(), tr("space-colour-automatic")),
    );
    if automatic.clicked() {
        picked = Some(None);
    }
    picked
}

fn button(ui: &mut Ui, icon: Icon, label: &str, palette: &Palette) -> egui::Response {
    icons::labelled_button(ui, icon, 13.0, palette, true, label)
}

fn edit_name(
    ui: &mut Ui,
    row: Rect,
    (left, font_size): (f32, f32),
    id: Id,
    name: &mut String,
    palette: &Palette,
    keep: impl FnOnce(String),
) -> bool {
    let field = row.with_min_x(left).with_max_x(row.right() - 53.0);
    let editor = ui.put(
        field,
        TextEdit::singleline(name)
            .id(id)
            .frame(Frame::NONE)
            .margin(Margin::ZERO)
            .align(Align2::LEFT_CENTER)
            .min_size(field.size())
            .desired_width(field.width())
            .hint_text(tr("common-rename"))
            .font(FontId::proportional(font_size))
            .text_color(row_ink(palette, 1.0).0),
    );
    if !editor.has_focus() && !editor.lost_focus() {
        editor.request_focus();
        if let Some(mut state) = TextEdit::load_state(ui.ctx(), id) {
            state
                .cursor
                .set_char_range(Some(egui::text::CCursorRange::two(
                    egui::text::CCursor::new(0),
                    egui::text::CCursor::new(name.chars().count()),
                )));
            state.store(ui.ctx(), id);
        }
    }

    let controls_area = Rect::from_min_max(pos2(field.right(), row.top()), row.max);
    let mut controls = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(controls_area)
            .layout(egui::Layout::right_to_left(egui::Align::Center)),
    );
    controls.spacing_mut().item_spacing.x = 0.0;
    let cancel = button(&mut controls, Icon::Close, tr("common-cancel"), palette).clicked();
    let save = button(&mut controls, Icon::Check, tr("common-save"), palette).clicked();
    if cancel || ui.input(|input| input.key_pressed(Key::Escape)) {
        return true;
    }
    if save || ui.input(|input| input.key_pressed(Key::Enter)) {
        keep(std::mem::take(name));
        return true;
    }
    false
}

enum FolderEdit {
    Unchanged,
    Rename,
    Done,
}

fn folder_row(
    ui: &mut Ui,
    folder: &TabFolder,
    editing: Option<&mut (FolderId, String)>,
    selected_inside: bool,
    drag_at: Option<egui::Pos2>,
    palette: &Palette,
    actions: &mut Vec<UiAction>,
) -> (bool, FolderEdit) {
    let height = 32.0;
    let (_, row) = ui.allocate_space(vec2(ui.available_width(), height));
    let id = ui.scope_id().with(("tab_folder", folder.id));
    let dragged_over = drag_at.is_some_and(|point| row.intersect(ui.clip_rect()).contains(point));
    let intro = 1.0
        - glass::ease_out(ui.ctx().animate_bool_with_time(
            folder_intro_id(folder.id),
            true,
            palette.material.animation * 1.9,
        ));
    let editing = editing.filter(|(id, _)| *id == folder.id);
    let material = editing.as_ref().map(|_| {
        let surface = crate::overlay_glass::Surface::begin(ui);
        paint_tab_selection(ui, row, palette, 1.0);
        surface
    });
    let response = ui.interact(
        row,
        id,
        if editing.is_some() {
            Sense::hover()
        } else {
            Sense::click()
        },
    );
    let ink = if editing.is_some() {
        row_ink(palette, 1.0).0
    } else {
        if dragged_over || response.hovered() || selected_inside {
            ui.painter()
                .rect_filled(row, palette.corner(Tier::Row), palette.surface_hover);
        }
        palette.text
    };
    if intro > 0.0 {
        ui.painter().rect_filled(
            row,
            palette.corner(Tier::Row),
            palette.accent.gamma_multiply(0.18 * intro),
        );
    }
    if dragged_over {
        ui.painter().rect_stroke(
            row,
            palette.corner(Tier::Row),
            Stroke::new(1.0_f32, palette.accent),
            StrokeKind::Inside,
        );
    }
    icons::draw_icon(
        ui.painter(),
        Rect::from_center_size(
            pos2(row.left() + 18.0 - 5.0 * intro, row.center().y),
            vec2(17.0, 17.0),
        ),
        folder_icon(&folder.name).unwrap_or(if folder.collapsed {
            Icon::Folder
        } else {
            Icon::FolderOpen
        }),
        if palette.dark {
            ink
        } else {
            palette.accent_ink()
        },
    );
    let mut text_rect = row;
    text_rect.min.x += 33.0;
    if let (Some((_, draft)), Some(material)) = (editing, material) {
        let done = edit_name(
            ui,
            row,
            (text_rect.left(), 13.0),
            id.with("name"),
            draft,
            palette,
            |name| {
                actions.push(UiAction::RenameFolder(folder.id, name));
            },
        );
        material.finish(ui, row, crate::overlay_glass::Role::Tab);
        return (
            dragged_over,
            if done {
                FolderEdit::Done
            } else {
                FolderEdit::Unchanged
            },
        );
    }

    text_rect.max.x -= 27.0;
    crate::overlay_glass::row_label(ui, text_rect, &folder.name, FontId::proportional(13.0), ink);
    icons::draw_icon(
        ui.painter(),
        Rect::from_center_size(pos2(row.right() - 16.0, row.center().y), vec2(12.0, 12.0)),
        if folder.collapsed {
            Icon::CaretRight
        } else {
            Icon::CaretDown
        },
        ink,
    );
    if response.has_focus() {
        icons::paint_focus(ui, palette, row, Tier::Row);
    }
    response.widget_info(|| {
        egui::WidgetInfo::labeled(
            egui::Role::Button,
            true,
            crate::l10n::message(
                if folder.collapsed {
                    "sidebar-expand-folder"
                } else {
                    "sidebar-collapse-folder"
                },
                [("name", folder.name.as_str().into())],
            ),
        )
    });
    let mut rename = false;
    crate::overlay_glass::context_menu(&response, |ui| {
        if ui.button(tr("common-rename")).clicked() {
            rename = true;
            ui.close();
        }
        if ui.button(tr("sidebar-remove-folder")).clicked() {
            actions.push(UiAction::RemoveFolder(folder.id));
            ui.close();
        }
    });
    if response.on_hover_cursor(CursorIcon::PointingHand).clicked() {
        actions.push(UiAction::ToggleFolder(folder.id));
    }
    (
        dragged_over,
        if rename {
            FolderEdit::Rename
        } else {
            FolderEdit::Unchanged
        },
    )
}

/// The fixed row that opens tab management: its icon and name, how many
/// tabs are asleep, and the accent bar when its page is in front.
fn manager_row(
    ui: &mut Ui,
    chrome: &ChromeContext,
    palette: &Palette,
    actions: &mut Vec<UiAction>,
) {
    let height = if chrome.settings.compact_sidebar {
        28.0
    } else {
        34.0
    };
    let (row, response) =
        ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::click());
    let selected = chrome
        .browser
        .active_tab()
        .is_some_and(|tab| tab.kind == TabKind::Tabs);
    let select_t = glass::ease_out(ui.ctx().animate_bool_with_time(
        response.id.with("selected"),
        selected,
        palette.material.animation,
    ));
    if select_t > 0.0 {
        paint_tab_selection(ui, row, palette, select_t);
    } else if response.hovered() {
        ui.painter()
            .rect_filled(row, palette.corner(Tier::Row), palette.surface_hover);
    }
    if response.has_focus() {
        icons::paint_focus(ui, palette, row, Tier::Row);
    }
    let (ink, ink_muted) = row_ink(palette, select_t);
    icons::draw_icon(
        ui.painter(),
        Rect::from_center_size(pos2(row.left() + 19.0, row.center().y), vec2(15.0, 15.0)),
        Icon::Tabs,
        if selected { ink } else { palette.text_muted },
    );
    let asleep = chrome
        .browser
        .workspaces
        .iter()
        .flat_map(|space| &space.tabs)
        .filter(|tab| tab.is_asleep())
        .count();
    let mut trailing = 9.0;
    if asleep > 0 {
        let count =
            ui.painter()
                .layout_no_wrap(asleep.to_string(), FontId::proportional(11.0), ink_muted);
        let right = row.right() - 9.0;
        ui.painter().galley(
            pos2(
                right - count.size().x,
                row.center().y - count.size().y / 2.0,
            ),
            count.clone(),
            ink_muted,
        );
        icons::draw_icon(
            ui.painter(),
            Rect::from_center_size(
                pos2(right - count.size().x - 9.0, row.center().y),
                vec2(11.0, 11.0),
            ),
            Icon::Moon,
            ink_muted,
        );
        trailing += count.size().x + 18.0;
    }
    let mut title = egui::text::LayoutJob::simple_singleline(
        tr("tabs-title").to_owned(),
        FontId::proportional(13.0),
        ink,
    );
    title.wrap =
        egui::text::TextWrapping::truncate_at_width((row.width() - 34.0 - trailing).max(0.0));
    let title = ui.painter().layout_job(title);
    ui.painter().galley(
        pos2(row.left() + 34.0, row.center().y - title.size().y / 2.0),
        title,
        ink,
    );
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::Role::Tab, true, selected, tr("tabs-title"))
    });
    if response.on_hover_cursor(CursorIcon::PointingHand).clicked() {
        actions.push(UiAction::OpenTabManager);
    }
}

fn heading(ui: &mut Ui, label: &str, palette: &Palette) {
    ui.horizontal(|ui| {
        ui.add_space(8.0);
        ui.label(
            RichText::new(label)
                .size(11.5)
                .strong()
                .color(palette.text_muted),
        );
    });
}

fn pinned_tile(
    ui: &mut Ui,
    style: TabRowStyle<'_>,
    palette: &Palette,
    favicon: Option<&crate::favicons::SiteIcon>,
    actions: &mut Vec<UiAction>,
) -> TabRowOut {
    let (rect, response) = ui.allocate_exact_size(vec2(42.0, 42.0), Sense::click_and_drag());
    let material = (style.native_overlay && rect.intersect(ui.clip_rect()).is_positive())
        .then(|| crate::overlay_glass::Surface::begin(ui));
    let (ink, _) = row_ink(palette, if style.selected { 1.0 } else { 0.0 });
    if style.selected {
        paint_tab_selection(ui, rect, palette, 1.0);
    } else if response.hovered() || material.is_none() {
        let fill = if response.hovered() {
            palette.surface_hover
        } else {
            palette.surface
        };
        ui.painter()
            .rect_filled(rect, palette.corner(Tier::Row), fill);
    }
    if response.has_focus() {
        icons::paint_focus(ui, palette, rect, Tier::Row);
    }
    response.clone().on_hover_cursor(CursorIcon::PointingHand);
    if let Some(favicon) = favicon {
        favicon.paint(
            ui.painter(),
            Rect::from_center_size(rect.center(), vec2(20.0, 20.0)),
            palette.dark,
            1.0,
        );
    } else {
        ui.painter().text(
            rect.center(),
            Align2::CENTER_CENTER,
            initial(style.title, style.url),
            FontId::proportional(15.0),
            ink,
        );
    }
    let place = Rect::from_center_size(rect.right_bottom() - vec2(10.0, 10.0), vec2(20.0, 20.0));
    let colour = if style.sound.muted {
        palette.text
    } else {
        palette.accent
    };
    let badge = (colour, palette.ink_on(colour).0);
    let speaker = tab_volume::over(ui, style.source(), place, badge, palette, actions);
    let on_speaker = speaker.as_ref().is_some_and(tab_volume::Speaker::hovered);
    if speaker.as_ref().is_none_or(tab_volume::Speaker::is_folded)
        && let Some(icon) = style.speaker()
    {
        let hover = f32::from(on_speaker);
        ui.painter()
            .circle_filled(place.center(), 8.5 + 1.5 * hover, badge.0);
        icons::draw_icon(
            ui.painter(),
            Rect::from_center_size(place.center(), vec2(12.0, 12.0)),
            icon,
            badge.1,
        );
    }
    if let Some(material) = material {
        material.finish(ui, rect, crate::overlay_glass::Role::Tab);
    }
    response.widget_info(|| {
        egui::WidgetInfo::selected(
            egui::Role::Tab,
            true,
            style.selected,
            accessible_title(&style),
        )
    });
    tab_context_menu(&response, &style, actions);
    let drop_at = style
        .dragging
        .filter(|tab| *tab != style.tab_id)
        .and_then(|_| {
            ui.input(|input| input.pointer.latest_pos())
                .filter(|pos| rect.intersect(ui.clip_rect()).contains(*pos))
                .map(|pos| {
                    if pos.x < rect.center().x {
                        DropAt::Before
                    } else {
                        DropAt::After
                    }
                })
        });
    if let Some(edge) = drop_at {
        let x = if matches!(edge, DropAt::Before) {
            rect.left()
        } else {
            rect.right()
        };
        ui.painter().vline(
            x,
            rect.y_range().shrink(5.0),
            Stroke::new(2.0, palette.accent),
        );
    }
    let out = TabRowOut {
        clicked: response.clicked(),
        close_clicked: response.middle_clicked(),
        drag_started: response.drag_started(),
        drop_at,
    };
    if style.dragging.is_none() && !on_speaker {
        crate::overlay_glass::tooltip(response, palette, style.title);
    }
    out
}

pub(super) fn favourites(ui: &mut Ui, chrome: &ChromeContext, actions: &mut Vec<UiAction>) {
    let sites = &chrome.library.favourites;
    if !chrome.settings.show_essentials || sites.is_empty() {
        return;
    }
    let palette = &chrome.palette;
    heading(ui, tr("common-favourites"), palette);
    let gap = 6.0;
    let columns = ((ui.available_width() + gap) / 49.0)
        .floor()
        .clamp(3.0, 6.0) as usize;
    let width = ((ui.available_width() - gap * (columns - 1) as f32) / columns as f32).floor();
    // Keep the sidebar quick to scan. The star menu retains the full library.
    for row in sites
        .iter()
        .take(columns * 2)
        .collect::<Vec<_>>()
        .chunks(columns)
    {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            for site in row {
                let selected = chrome
                    .browser
                    .active_tab()
                    .is_some_and(|tab| tab.url == site.url);
                let (rect, response) = ui.allocate_exact_size(vec2(width, 40.0), Sense::click());
                let fill = if selected || response.hovered() {
                    palette.surface_hover
                } else {
                    palette.surface
                };
                ui.painter()
                    .rect_filled(rect, palette.corner(Tier::Row), fill);
                ui.painter().rect_stroke(
                    rect,
                    palette.corner(Tier::Row),
                    Stroke::new(1.0_f32, palette.border),
                    StrokeKind::Inside,
                );
                crate::rim::touch(
                    ui.painter(),
                    rect,
                    f32::from(palette.radius(Tier::Row)),
                    palette.dark,
                );
                if response.has_focus() {
                    icons::paint_focus(ui, palette, rect, Tier::Control);
                }
                let open = chrome
                    .browser
                    .workspaces
                    .iter()
                    .flat_map(|space| &space.tabs)
                    .find(|tab| tab.url == site.url);
                let icon_rect = Rect::from_center_size(rect.center(), vec2(18.0, 18.0));
                if let Some(favicon) = open.and_then(|tab| chrome.tab_icon(ui.ctx(), tab)) {
                    favicon.paint(ui.painter(), icon_rect, palette.dark, 1.0);
                } else if !chrome.settings.show_tab_favicons
                    || !paint_site_icon(ui, chrome.saved_favicons, &site.url, icon_rect)
                {
                    ui.painter().text(
                        rect.center(),
                        Align2::CENTER_CENTER,
                        initial(&site.title, &site.url),
                        FontId::proportional(15.0),
                        palette.text,
                    );
                }
                response.widget_info(|| {
                    egui::WidgetInfo::selected(
                        egui::Role::ListBoxOption,
                        true,
                        selected,
                        &site.title,
                    )
                });
                crate::overlay_glass::context_menu(&response, |ui| {
                    if ui.button(tr("chrome-remove-from-favourites")).clicked() {
                        actions.push(UiAction::RemoveFavourite(site.url.clone()));
                        ui.close();
                    }
                });
                if response
                    .on_hover_cursor(CursorIcon::PointingHand)
                    .on_hover_text(&site.title)
                    .clicked()
                {
                    actions.push(open.map_or_else(
                        || UiAction::OpenAddress(site.url.clone()),
                        |tab| UiAction::SelectTab(tab.id),
                    ));
                }
            }
        });
    }
    ui.add_space(8.0);
    ui.separator();
    ui.add_space(6.0);
}

/// A pin keeps its old folder so unpinning can put it back. While pinned
/// it lives either in the tile grid or alongside the other open tabs.
fn in_open_tabs(tab: &Tab, show_pinned_section: bool) -> bool {
    tab.kind != TabKind::Tabs
        && if tab.pinned {
            !show_pinned_section
        } else {
            tab.folder.is_none()
        }
}

pub(super) fn body(
    ui: &mut Ui,
    chrome: &mut ChromeContext,
    actions: &mut Vec<UiAction>,
    native_overlay: bool,
) {
    let active = chrome.browser.active_workspace;
    let palette = chrome.palette;
    note_tab_changes(ui.ctx(), &chrome.browser.workspaces, active);
    header(ui, chrome, actions);
    ui.add_space(7.0);
    let space = &chrome.browser.workspaces[active];
    let mut folder_edit = chrome.browser.folder_edit.take();
    let ctx = ui.ctx().clone();
    let drag_id = Id::unique("heion_tab_drag");
    let dragging = ctx.data(|data| data.get_temp::<TabId>(drag_id));
    let pointer = ctx.input(|input| input.pointer.latest_pos());
    let drag_at = dragging.and(pointer);
    let mut folder_tabs = HashMap::<_, Vec<_>>::new();
    for (index, tab) in space.tabs.iter().enumerate() {
        if let Some(folder) = tab.folder.filter(|_| !tab.pinned) {
            folder_tabs.entry(folder).or_default().push((index, tab));
        }
    }

    let split_beside = chrome.browser.split_beside();
    let beside = split_beside.map(|(other, _)| other);
    let stacked = chrome.browser.split_layout.stacked;
    let active_is_web = chrome
        .browser
        .active_tab()
        .is_some_and(|tab| tab.kind == TabKind::Web);
    let draw_tab = |ui: &mut Ui, index, tab: &Tab, actions: &mut Vec<UiAction>| {
        let is_active = chrome.browser.active_tab == Some(tab.id);
        let split = if beside == Some(tab.id) {
            TabSplit::Beside
        } else if beside.is_some() && is_active {
            TabSplit::Member
        } else if active_is_web && !is_active && tab.kind == TabKind::Web {
            TabSplit::Offer
        } else {
            TabSplit::No
        };
        let split_pane = split_beside.and_then(|(_, active_first)| match split {
            TabSplit::Member => Some((active_first, stacked)),
            TabSplit::Beside => Some((!active_first, stacked)),
            _ => None,
        });
        let preview =
            (chrome.settings.tab_previews && !tab.pinned).then(|| super::tab_preview::Preview {
                title: &tab.title,
                url: &tab.url,
                picture: chrome.tab_previews.get(&tab.id).copied(),
                state: super::tabs_page::state_of(chrome, tab),
                last_seen: chrome.browser.last_seen.get(&tab.id).copied(),
                in_split: split_pane.is_some(),
            });
        let style = TabRowStyle {
            split,
            split_pane,
            preview,
            tab_id: tab.id,
            title: &tab.title,
            url: &tab.url,
            selected: chrome.browser.active_tab == Some(tab.id),
            loading: tab.loading,
            audible: tab.playing && tab.audible,
            sound: tab.sound,
            asleep: tab.kind == TabKind::Web && tab.webview.is_none() && !tab.pinned,
            web: tab.kind == TabKind::Web,
            pinned: tab.pinned,
            workspace: active,
            folder: tab.folder.filter(|_| !tab.pinned),
            spaces: &chrome.browser.workspaces,
            glyph: internal_glyph(tab.kind),
            always_show_close: chrome.settings.always_show_tab_close,
            compact: chrome.settings.compact_sidebar,
            dragging,
            native_overlay,
        };
        let favicon = || chrome.tab_icon(&ctx, tab);
        let out = if tab.pinned && chrome.settings.show_pinned_section {
            pinned_tile(ui, style, &palette, favicon().as_ref(), actions)
        } else {
            tab_row(ui, style, &palette, favicon, actions)
        };
        if out.drag_started {
            ctx.data_mut(|data| data.insert_temp(drag_id, tab.id));
        }
        if out.close_clicked {
            actions.push(UiAction::CloseTab(tab.id));
        } else if out.clicked {
            actions.push(UiAction::SelectTab(tab.id));
        }
        out.drop_at.map(|drop| match drop {
            DropAt::Before => TabDrop::Insert(index, tab.folder.filter(|_| !tab.pinned)),
            DropAt::After => TabDrop::Insert(index + 1, tab.folder.filter(|_| !tab.pinned)),
            DropAt::Onto => TabDrop::GroupWith(tab.id),
        })
    };

    // The address and Space controls stay anchored while the
    // incoming list slides in. Move its hit targets with its ink.
    let (shift, opacity) = workspace_motion(ui, &palette);
    let viewport = ui.available_rect_before_wrap();
    let mut list = ui.new_child(
        egui::UiBuilder::new()
            .id_salt("workspace_list")
            .max_rect(viewport.translate(vec2(shift, 0.0))),
    );
    list.shrink_clip_rect(viewport);
    list.multiply_opacity(opacity);
    egui::ScrollArea::vertical()
        .id_salt(("space_tabs", active))
        .auto_shrink([false, false])
        .show(&mut list, |ui| {
            ui.spacing_mut().item_spacing.y = 3.0;
            // Rows measure their slide from the top of the list's content,
            // which moves with scrolling, so scrolling never reads as motion.
            ctx.data_mut(|data| data.insert_temp(tab_list_origin_id(), ui.max_rect().top()));
            paint_closing_tabs(ui, &palette);
            let mut target = None;
            let mut pins = space
                .tabs
                .iter()
                .enumerate()
                .filter(|(_, tab)| tab.pinned)
                .peekable();
            if chrome.settings.show_pinned_section && pins.peek().is_some() {
                heading(ui, tr("sidebar-pinned-tabs"), &palette);
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
                    for (index, tab) in pins {
                        target = draw_tab(ui, index, tab, actions).or(target.take());
                    }
                });
                ui.add_space(8.0);
            }
            for folder in &space.folders {
                let tabs = folder_tabs.get(&folder.id).map_or(&[][..], Vec::as_slice);
                let selected_inside = folder.collapsed
                    && tabs
                        .iter()
                        .any(|(_, tab)| chrome.browser.active_tab == Some(tab.id));
                let (over, edit) = folder_row(
                    ui,
                    folder,
                    folder_edit.as_mut(),
                    selected_inside,
                    drag_at,
                    &palette,
                    actions,
                );
                match edit {
                    FolderEdit::Unchanged => {},
                    FolderEdit::Rename => folder_edit = Some((folder.id, folder.name.clone())),
                    FolderEdit::Done => folder_edit = None,
                }
                if over {
                    target = Some(TabDrop::Insert(space.tabs.len(), Some(folder.id)));
                }
                if tabs.is_empty() {
                    continue;
                }
                let collapse_id = ui.scope_id().with(("folder_contents", folder.id));
                let mut collapse = egui::collapsing_header::CollapsingState::load_with_default_open(
                    &ctx,
                    collapse_id,
                    !folder.collapsed,
                );
                collapse.set_open(!folder.collapsed);
                if palette.material.animation <= 0.0 {
                    ctx.animate_bool_with_time(collapse_id, !folder.collapsed, 0.0);
                }
                collapse.show_body_unindented(ui, |ui| {
                    for &(index, tab) in tabs {
                        if let Some(drop) = draw_tab(ui, index, tab, actions) {
                            target = Some(drop);
                        }
                    }
                });
            }
            if !space.folders.is_empty() {
                ui.add_space(5.0);
                ui.separator();
                ui.add_space(5.0);
            }
            // Tab management heads the open tabs, always there: it is not a
            // tab, so it cannot be closed, dragged or put in a folder.
            if chrome.settings.show_open_tabs {
                heading(ui, tr("sidebar-open-tabs"), &palette);
            }
            manager_row(ui, chrome, &palette, actions);
            if chrome.settings.show_open_tabs {
                let tabs = space
                    .tabs
                    .iter()
                    .enumerate()
                    .filter(|(_, tab)| in_open_tabs(tab, chrome.settings.show_pinned_section));
                for (index, tab) in tabs {
                    target = draw_tab(ui, index, tab, actions).or(target);
                }
                ui.add_space(8.0);
            }
            let (row, new) =
                ui.allocate_exact_size(vec2(ui.available_width(), 34.0), Sense::click());
            if new.hovered() {
                ui.painter()
                    .rect_filled(row, palette.corner(Tier::Row), palette.surface_hover);
            }
            if new.has_focus() {
                icons::paint_focus(ui, &palette, row, Tier::Row);
            }
            icons::draw_icon(
                ui.painter(),
                Rect::from_center_size(pos2(row.left() + 19.0, row.center().y), vec2(14.0, 14.0)),
                Icon::Plus,
                palette.text_muted,
            );
            let key = if cfg!(target_os = "macos") {
                "⌘T"
            } else {
                "Ctrl+T"
            };
            ui.painter().text(
                pos2(row.right() - 9.0, row.center().y),
                Align2::RIGHT_CENTER,
                key,
                FontId::proportional(11.0),
                palette.text_muted,
            );
            let mut title = egui::text::LayoutJob::simple_singleline(
                tr("common-new-tab").to_owned(),
                FontId::proportional(13.0),
                palette.text,
            );
            title.wrap = egui::text::TextWrapping::truncate_at_width((row.width() - 93.0).max(0.0));
            let title = ui.painter().layout_job(title);
            ui.painter().galley(
                pos2(row.left() + 34.0, row.center().y - title.size().y / 2.0),
                title,
                palette.text,
            );
            new.widget_info(|| {
                egui::WidgetInfo::labeled(egui::Role::Button, true, tr("sidebar-shortcut-new-tab"))
            });
            if new.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                actions.push(UiAction::OpenCommand(CommandMode::NewTab));
            }
            if drag_at.is_some_and(|pos| row.intersect(ui.clip_rect()).contains(pos)) {
                target = Some(TabDrop::Insert(space.tabs.len(), None));
            }
            if let (Some(tab), Some(pos)) = (
                dragging.and_then(|id| space.tabs.iter().find(|tab| tab.id == id)),
                pointer,
            ) {
                let viewport = ui.clip_rect();
                if viewport.contains(pos) {
                    if pos.y < viewport.top() + 24.0 {
                        ui.scroll_with_delta(vec2(0.0, 6.0));
                    } else if pos.y > viewport.bottom() - 24.0 {
                        ui.scroll_with_delta(vec2(0.0, -6.0));
                    }
                }
                paint_tab_ghost(
                    ui.painter(),
                    Rect::from_min_size(
                        pos2(viewport.left() + 4.0, pos.y - 15.0),
                        vec2(viewport.width() - 8.0, 30.0),
                    ),
                    &tab.title,
                    chrome.tab_icon(ui.ctx(), tab).as_ref(),
                    &palette,
                );
                ctx.request_repaint();
            }
            if let Some(tab) = dragging
                && !ctx.input(|input| input.pointer.primary_down())
            {
                ctx.data_mut(|data| data.remove::<TabId>(drag_id));
                if ctx.input(|input| input.pointer.primary_released()) {
                    match target {
                        Some(TabDrop::GroupWith(onto)) => {
                            actions.push(UiAction::GroupTabs { onto, dragged: tab });
                        },
                        Some(TabDrop::Insert(index, folder)) => actions.push(UiAction::MoveTab {
                            tab,
                            workspace: active,
                            index,
                            folder,
                        }),
                        None => {},
                    }
                }
            }
        });
    chrome.browser.folder_edit = folder_edit;
}

enum TabDrop {
    Insert(usize, Option<FolderId>),
    GroupWith(TabId),
}

/// An icon that says what a folder holds, read from its name: a briefcase for
/// "Work", a book for "Reading", a fork and knife for "Recipes". `None` keeps
/// the plain folder. Matched on whole words and word starts, in each
/// language Heion speaks, so "Workshop" is a work folder and "Network" is not.
pub(crate) fn folder_icon(name: &str) -> Option<Icon> {
    const TOPICS: &[(Icon, &[&str])] = &[
        (
            Icon::Briefcase,
            &[
                "work",
                "job",
                "office",
                "career",
                "business",
                "client",
                "meeting",
                "travail",
                "bureau",
                "работ",
                "робот",
                "仕事",
                "会社",
            ],
        ),
        (
            Icon::BookOpen,
            &[
                "read", "book", "article", "library", "lecture", "livre", "чит", "книг", "чита",
                "読",
            ],
        ),
        (
            Icon::Graduation,
            &[
                "study", "school", "uni", "college", "course", "class", "learn", "homework",
                "étude", "école", "cours", "учеб", "навч", "школ", "勉強", "学",
            ],
        ),
        (
            Icon::Code,
            &[
                "code",
                "dev",
                "program",
                "github",
                "rust",
                "docs",
                "api",
                "код",
                "разраб",
                "розроб",
                "開発",
            ],
        ),
        (Icon::Bug, &["bug", "issue", "debug"]),
        (
            Icon::Flask,
            &[
                "research",
                "science",
                "lab",
                "paper",
                "recherche",
                "наук",
                "исслед",
                "дослід",
                "研究",
            ],
        ),
        (Icon::Brain, &["ai", "ml", "idea", "think"]),
        (
            Icon::Lightbulb,
            &["inspiration", "ideas", "idée", "идеи", "ідеї", "アイデア"],
        ),
        (
            Icon::Cart,
            &[
                "shop",
                "buy",
                "store",
                "cart",
                "wishlist",
                "achat",
                "courses",
                "покуп",
                "магаз",
                "買",
            ],
        ),
        (
            Icon::Gift,
            &["gift", "present", "cadeau", "подар", "ギフト"],
        ),
        (
            Icon::Airplane,
            &[
                "travel",
                "trip",
                "flight",
                "holiday",
                "vacation",
                "voyage",
                "vacances",
                "путеш",
                "подор",
                "отпуск",
                "旅",
            ],
        ),
        (
            Icon::Car,
            &["car", "auto", "drive", "voiture", "машин", "авто", "車"],
        ),
        (
            Icon::Game,
            &["game", "gaming", "play", "jeu", "игр", "ігр", "ゲーム"],
        ),
        (
            Icon::Film,
            &[
                "movie",
                "film",
                "cinema",
                "watch",
                "video",
                "кино",
                "фильм",
                "фільм",
                "映画",
            ],
        ),
        (
            Icon::Television,
            &["tv", "series", "show", "stream", "сериал", "серіал"],
        ),
        (
            Icon::Music,
            &[
                "music",
                "song",
                "playlist",
                "musique",
                "музык",
                "музик",
                "音楽",
            ],
        ),
        (
            Icon::Newspaper,
            &[
                "news",
                "journal",
                "blog",
                "actu",
                "новост",
                "новин",
                "ニュース",
            ],
        ),
        (
            Icon::ForkKnife,
            &[
                "recipe",
                "food",
                "cook",
                "restaurant",
                "eat",
                "recette",
                "cuisine",
                "рецеп",
                "еда",
                "їж",
                "料理",
            ],
        ),
        (
            Icon::Barbell,
            &[
                "fitness",
                "gym",
                "sport",
                "workout",
                "training",
                "спорт",
                "трен",
                "スポーツ",
            ],
        ),
        (
            Icon::Heartbeat,
            &["health", "medical", "doctor", "santé", "здоров", "医"],
        ),
        (
            Icon::Wallet,
            &[
                "finance",
                "money",
                "bank",
                "budget",
                "invest",
                "tax",
                "bill",
                "argent",
                "банк",
                "деньг",
                "грош",
                "фінан",
                "финан",
                "お金",
            ],
        ),
        (
            Icon::ChartLine,
            &["stocks", "market", "analytics", "stats", "crypto"],
        ),
        (
            Icon::Chats,
            &[
                "social",
                "chat",
                "message",
                "friends",
                "community",
                "соц",
                "друз",
                "チャット",
            ],
        ),
        (
            Icon::Users,
            &[
                "team",
                "family",
                "people",
                "équipe",
                "famille",
                "семь",
                "сім",
                "команд",
                "家族",
            ],
        ),
        (Icon::Home, &["home", "house", "maison", "дом", "дім", "家"]),
        (
            Icon::Palette,
            &["design", "art", "creative", "inspo", "дизайн", "デザイン"],
        ),
        (
            Icon::Camera,
            &["photo", "picture", "camera", "фото", "写真"],
        ),
        (
            Icon::PawPrint,
            &[
                "pet",
                "dog",
                "cat",
                "animal",
                "chien",
                "chat",
                "собак",
                "кошк",
                "кот",
                "кіт",
                "ペット",
            ],
        ),
        (
            Icon::Plant,
            &[
                "garden",
                "plant",
                "nature",
                "jardin",
                "сад",
                "растен",
                "рослин",
            ],
        ),
        (
            Icon::Rocket,
            &[
                "project",
                "launch",
                "startup",
                "side",
                "projet",
                "проект",
                "プロジェクト",
            ],
        ),
        (
            Icon::Wrench,
            &[
                "tool",
                "util",
                "fix",
                "diy",
                "repair",
                "outil",
                "инструм",
                "інструм",
                "ツール",
            ],
        ),
        (Icon::Cloud, &["cloud", "drive", "storage"]),
        (
            Icon::Heart,
            &[
                "fav",
                "love",
                "like",
                "personal",
                "perso",
                "избран",
                "обран",
                "любим",
                "お気に入り",
            ],
        ),
        (Icon::Star, &["important", "starred", "best", "top"]),
        (
            Icon::Calendar,
            &[
                "plan",
                "calendar",
                "schedule",
                "event",
                "agenda",
                "календ",
                "план",
                "予定",
            ],
        ),
        (Icon::Sparkle, &["new", "nouveau", "нов", "新"]),
    ];
    let name = name.to_lowercase();
    // Words split at anything that is not a letter or digit, so "Side-project"
    // and "work/docs" each read as two words.
    let words: Vec<&str> = name
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .collect();
    let ascii = |key: &str| key.is_ascii();
    TOPICS.iter().find_map(|(icon, keys)| {
        keys.iter()
            .any(|key| {
                words.iter().any(|word| {
                    if ascii(key) && key.len() <= 3 {
                        // Short keys only as a whole word: "ai" must not
                        // light up "email", nor "car" "cards".
                        *word == *key
                    } else if ascii(key) {
                        word.starts_with(key)
                    } else {
                        // Cyrillic stems and Japanese words sit inside
                        // longer words, with no spaces in Japanese at all.
                        word.contains(key)
                    }
                })
            })
            .then_some(*icon)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::TabSound;

    /// A single tab, in a row or a pinned tile, for trying its speaker.
    struct Stage {
        ctx: egui::Context,
        browser: BrowserState,
        palette: Palette,
        pinned: bool,
    }

    impl Stage {
        fn new(pinned: bool) -> Self {
            let ctx = egui::Context::default();
            crate::redraw::install_fonts(&ctx);
            let mut palette = theme::resolve(
                theme::ThemeMode::Dark,
                true,
                theme::AccentColor::Blue,
                &theme::Appearance::default(),
            );
            palette.material.animation = 0.0;
            Self {
                ctx,
                browser: BrowserState::new("https://example.org/"),
                palette,
                pinned,
            }
        }

        fn tab(&self) -> TabId {
            self.browser.active_tab.unwrap()
        }

        /// Draw one frame, and return what it asks for.
        fn frame(&self, sound: TabSound, events: Vec<egui::Event>) -> Vec<UiAction> {
            let mut actions = Vec::new();
            let input = egui::RawInput {
                events,
                ..Default::default()
            };
            let mut frame = self.ctx.run_ui(input, |ui| {
                let area = Rect::from_min_size(pos2(40.0, 40.0), vec2(240.0, 42.0));
                let mut row = ui.new_child(egui::UiBuilder::new().max_rect(area));
                let style = TabRowStyle {
                    tab_id: self.tab(),
                    title: "Test",
                    url: "https://example.org/",
                    selected: false,
                    loading: false,
                    audible: true,
                    sound,
                    asleep: false,
                    web: true,
                    pinned: self.pinned,
                    workspace: 0,
                    folder: None,
                    spaces: &self.browser.workspaces,
                    glyph: None,
                    always_show_close: false,
                    compact: false,
                    dragging: None,
                    native_overlay: false,
                    split: TabSplit::No,
                    split_pane: None,
                    preview: None,
                };
                let out = if self.pinned {
                    pinned_tile(&mut row, style, &self.palette, None, &mut actions)
                } else {
                    tab_row(&mut row, style, &self.palette, || None, &mut actions)
                };
                if cfg!(servo_tab_volume) {
                    assert!(!out.clicked && !out.close_clicked && !out.drag_started);
                }
            });
            frame.textures_delta.clear();
            actions
        }

        fn click(&self, sound: TabSound, pos: egui::Pos2) -> Vec<UiAction> {
            let button = |pressed| egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::NONE,
            };
            let mut actions = self.frame(sound, vec![egui::Event::PointerMoved(pos)]);
            actions.extend(self.frame(sound, vec![button(true)]));
            actions.extend(self.frame(sound, vec![button(false)]));
            actions.extend(self.frame(sound, Vec::new()));
            actions
        }

        fn press(&self, sound: TabSound, key: egui::Key) -> Vec<UiAction> {
            let event = |pressed| egui::Event::Key {
                key,
                physical_key: None,
                pressed,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            };
            let mut actions = self.frame(sound, vec![event(true)]);
            actions.extend(self.frame(sound, vec![event(false)]));
            actions
        }
    }

    #[test]
    fn a_speaker_opens_its_slider_and_only_changes_the_target_tab() {
        for pinned in [false, true] {
            let stage = Stage::new(pinned);
            let speaker = if pinned {
                pos2(72.0, 72.0)
            } else {
                pos2(240.0, 57.0)
            };
            let mut sound = TabSound::default();

            // The first click opens the slider and leaves the sound alone.
            assert!(stage.click(sound, speaker).is_empty());
            if !cfg!(servo_tab_volume) {
                continue;
            }
            // The next one mutes the tab.
            let actions = stage.click(sound, speaker);
            assert!(matches!(
                actions[..],
                [UiAction::SetTabSound(id, TabSound { level: 1.0, muted: true })]
                    if id == stage.tab()
            ));
            sound.muted = true;
            // The slider turns the sound on again, at the level under the pointer.
            let towards = if pinned { 60.0 } else { -60.0 };
            let actions = stage.click(sound, speaker + vec2(towards, 0.0));
            assert!(!actions.is_empty());
            for action in &actions {
                assert!(matches!(
                    action,
                    UiAction::SetTabSound(id, TabSound { level, muted: false })
                        if *id == stage.tab() && (0.3..0.7).contains(level)
                ));
            }
            // A press on the page closes it, so the next click opens it again.
            note_page_pressed(&stage.ctx);
            assert!(stage.click(sound, speaker).is_empty());
        }
    }

    #[test]
    fn a_speaker_works_with_the_keyboard() {
        if !cfg!(servo_tab_volume) {
            return;
        }
        let stage = Stage::new(false);
        let speaker = Id::unique(("tab_speaker", stage.tab()));
        let focused = || stage.ctx.memory(egui::Memory::focused);
        let mut sound = TabSound::default();
        stage.frame(sound, Vec::new());
        for _ in 0..4 {
            if focused() != Some(speaker) {
                stage.press(sound, egui::Key::Tab);
            }
        }
        assert_eq!(focused(), Some(speaker));

        assert!(stage.press(sound, egui::Key::Space).is_empty());
        assert_eq!(focused(), Some(speaker.with("slider")));
        let actions = stage.press(sound, egui::Key::ArrowLeft);
        assert!(matches!(
            actions[..],
            [UiAction::SetTabSound(
                _,
                TabSound {
                    level: 0.95,
                    muted: false
                }
            )]
        ));
        sound.level = 0.95;
        // Tab goes on to the speaker, which is the mute button now.
        stage.press(sound, egui::Key::Tab);
        assert_eq!(focused(), Some(speaker));
        let actions = stage.press(sound, egui::Key::Space);
        assert!(matches!(
            actions[..],
            [UiAction::SetTabSound(
                _,
                TabSound {
                    level: 0.95,
                    muted: true
                }
            )]
        ));

        // Once closed, the arrow keys no longer change anything.
        stage.press(sound, egui::Key::Escape);
        assert!(stage.press(sound, egui::Key::ArrowLeft).is_empty());
    }

    #[test]
    fn hiding_the_pin_grid_keeps_pins_in_open_tabs() {
        let mut browser = crate::state::BrowserState::new("https://example.org/");
        let mut tab = Tab::new(TabId::default(), "https://example.org/");
        assert!(in_open_tabs(&tab, true));
        tab.folder = Some(browser.add_folder(0, "Work".into()));
        assert!(!in_open_tabs(&tab, false));
        tab.pinned = true;
        assert!(in_open_tabs(&tab, false));
        assert!(!in_open_tabs(&tab, true));
        tab.folder = None;
        assert!(in_open_tabs(&tab, false));
        assert!(!in_open_tabs(
            &Tab::new_tab_manager(TabId::default()),
            false
        ));
    }

    #[test]
    fn folders_take_an_icon_from_their_name() {
        assert_eq!(folder_icon("Work"), Some(Icon::Briefcase));
        assert_eq!(folder_icon("Reading list"), Some(Icon::BookOpen));
        assert_eq!(folder_icon("Side-project"), Some(Icon::Rocket));
        assert_eq!(folder_icon("Recipes"), Some(Icon::ForkKnife));
        assert_eq!(folder_icon("Работа"), Some(Icon::Briefcase));
        assert_eq!(folder_icon("Путешествия"), Some(Icon::Airplane));
        assert_eq!(folder_icon("Network"), None);
        assert_eq!(folder_icon("Email"), None);
        assert_eq!(folder_icon("Stuff"), None);
    }
}
