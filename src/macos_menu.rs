//! The menu bar: App, File, Edit, View, History, Spaces and Window.
//!
//! The menus are for finding things and clicking them. They do not take the
//! keystrokes they list: [`RunningApp::handle_intercepted_key_bindings`]
//! already answers those, knowing whether a text field or the page has the
//! keys, and a menu that answered first would take ⌘C from a text field or
//! run ⌘W twice. So the main menu declines every key equivalent, except the
//! few Heion has no handler for (Hide, Hide Others, Minimize), which AppKit
//! answers as usual.
//!
//! A click on an item is sent to the event loop as [`WakerEvent::Menu`] and
//! carried out by [`RunningApp::menu_command`], which reaches for the same
//! [`UiAction`] or helper the shortcut does.

use std::cell::OnceCell;

use objc2::{
    DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send,
    rc::Retained,
    runtime::{Bool, Sel},
    sel,
};
use objc2_app_kit::{NSApplication, NSEvent, NSEventModifierFlags, NSMenu, NSMenuItem};
use objc2_foundation::{NSObject, NSString};
use servo::{ClipboardAction, InputEvent};
use winit::event_loop::EventLoopProxy;

use super::*;
use crate::l10n::{message, text as tr};

/// Something chosen from the menu bar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Command {
    About,
    Settings,
    Quit,
    NewTab,
    NewSpace,
    NewPrivateSpace,
    ReopenClosedTab,
    OpenLocation,
    CloseTab,
    ImportBookmarks,
    ExportBookmarks,
    Undo,
    Redo,
    Cut,
    Copy,
    Paste,
    SelectAll,
    Find,
    FindNext,
    FindPrevious,
    FillLogin,
    ToggleSidebar,
    Reload,
    Stop,
    QuietMode,
    SplitView,
    Share,
    ZoomIn,
    ZoomOut,
    ActualSize,
    Back,
    Forward,
    ShowHistory,
    ShowDownloads,
    ToggleFavourite,
    PreviousSpace,
    NextSpace,
    ShowAllTabs,
    SwitchTab,
    NextTab,
    PreviousTab,
}

impl Command {
    const ALL: [Command; 41] = [
        Command::About,
        Command::Settings,
        Command::Quit,
        Command::NewTab,
        Command::NewSpace,
        Command::NewPrivateSpace,
        Command::ReopenClosedTab,
        Command::OpenLocation,
        Command::CloseTab,
        Command::ImportBookmarks,
        Command::ExportBookmarks,
        Command::Undo,
        Command::Redo,
        Command::Cut,
        Command::Copy,
        Command::Paste,
        Command::SelectAll,
        Command::Find,
        Command::FindNext,
        Command::FindPrevious,
        Command::FillLogin,
        Command::ToggleSidebar,
        Command::Reload,
        Command::Stop,
        Command::ZoomIn,
        Command::ZoomOut,
        Command::ActualSize,
        Command::Back,
        Command::Forward,
        Command::ShowHistory,
        Command::ShowDownloads,
        Command::ToggleFavourite,
        Command::PreviousSpace,
        Command::NextSpace,
        Command::ShowAllTabs,
        Command::NextTab,
        Command::PreviousTab,
        Command::QuietMode,
        Command::SplitView,
        Command::Share,
        Command::SwitchTab,
    ];

    /// The item's tag: its place in [`Command::ALL`], from one, since AppKit
    /// gives every item a tag of zero unless told otherwise.
    fn tag(self) -> isize {
        Self::ALL
            .iter()
            .position(|command| *command == self)
            .unwrap_or(0) as isize
            + 1
    }

    fn from_tag(tag: isize) -> Option<Self> {
        Self::ALL.get(usize::try_from(tag - 1).ok()?).copied()
    }

    /// The item's title.
    fn title(self) -> String {
        let key = match self {
            Command::About => return message("menu-about", [("app", heion_core::APP_NAME.into())]),
            Command::Quit => return message("menu-quit", [("app", heion_core::APP_NAME.into())]),
            Command::Settings => "menu-settings",
            Command::NewTab => "menu-new-tab",
            Command::NewPrivateSpace => "space-new-private",
            Command::NewSpace => "menu-new-space",
            Command::ReopenClosedTab => "menu-reopen-closed-tab",
            Command::OpenLocation => "menu-open-location",
            Command::CloseTab => "menu-close-tab",
            Command::ImportBookmarks => "menu-import-bookmarks",
            Command::ExportBookmarks => "menu-export-bookmarks",
            Command::Undo => "menu-undo",
            Command::Redo => "menu-redo",
            Command::Cut => "menu-cut",
            Command::Copy => "menu-copy",
            Command::Paste => "menu-paste",
            Command::SelectAll => "menu-select-all",
            Command::Find => "menu-find",
            Command::FindNext => "menu-find-next",
            Command::FindPrevious => "menu-find-previous",
            Command::FillLogin => "menu-fill-login",
            Command::ToggleSidebar => "menu-toggle-sidebar",
            Command::Reload => "menu-reload",
            Command::Stop => "menu-stop",
            Command::QuietMode => "menu-quiet-mode",
            Command::SplitView => "menu-split-view",
            Command::Share => "share-menu",
            Command::ZoomIn => "menu-zoom-in",
            Command::ZoomOut => "menu-zoom-out",
            Command::ActualSize => "menu-actual-size",
            Command::Back => "menu-back",
            Command::Forward => "menu-forward",
            Command::ShowHistory => "menu-show-history",
            Command::ShowDownloads => "menu-show-downloads",
            Command::ToggleFavourite => "menu-toggle-favourite",
            Command::PreviousSpace => "menu-previous-space",
            Command::NextSpace => "menu-next-space",
            Command::ShowAllTabs => "menu-show-all-tabs",
            Command::SwitchTab => "command-switch-tab",
            Command::NextTab => "menu-next-tab",
            Command::PreviousTab => "menu-previous-tab",
        };
        tr(key).to_owned()
    }

    /// The shortcut the menu shows, as AppKit spells a key equivalent, and
    /// its modifiers. Each is one the shortcut handler already answers.
    fn shortcut(self) -> (&'static str, NSEventModifierFlags) {
        const NONE: NSEventModifierFlags = NSEventModifierFlags(0);
        let cmd = NSEventModifierFlags::Command;
        let cmd_shift = NSEventModifierFlags(cmd.0 | NSEventModifierFlags::Shift.0);
        let cmd_option = NSEventModifierFlags(cmd.0 | NSEventModifierFlags::Option.0);
        let control = NSEventModifierFlags::Control;
        let control_shift = NSEventModifierFlags(control.0 | NSEventModifierFlags::Shift.0);
        match self {
            Command::Settings => (",", cmd),
            Command::Quit => ("q", cmd),
            Command::NewTab => ("t", cmd),
            Command::NewPrivateSpace => ("n", cmd_shift),
            Command::ReopenClosedTab => ("t", cmd_shift),
            Command::OpenLocation => ("l", cmd),
            Command::CloseTab => ("w", cmd),
            Command::Undo => ("z", cmd),
            Command::Redo => ("z", cmd_shift),
            Command::Cut => ("x", cmd),
            Command::Copy => ("c", cmd),
            Command::Paste => ("v", cmd),
            Command::SelectAll => ("a", cmd),
            Command::Find => ("f", cmd),
            Command::FindNext => ("g", cmd),
            Command::FindPrevious => ("g", cmd_shift),
            Command::FillLogin => ("l", cmd_shift),
            Command::ToggleSidebar => ("s", cmd),
            Command::Reload => ("r", cmd),
            Command::Stop => (".", cmd),
            Command::QuietMode => ("r", cmd_shift),
            Command::SplitView => ("\\", cmd),
            Command::ZoomIn => ("+", cmd),
            Command::ZoomOut => ("-", cmd),
            Command::ActualSize => ("0", cmd),
            Command::Back => ("[", cmd),
            Command::Forward => ("]", cmd),
            Command::ShowHistory => ("y", cmd),
            Command::ToggleFavourite => ("d", cmd),
            // NSUpArrowFunctionKey and NSDownArrowFunctionKey.
            Command::PreviousSpace => ("\u{f700}", cmd_option),
            Command::NextSpace => ("\u{f701}", cmd_option),
            Command::SwitchTab => ("a", cmd_shift),
            Command::NextTab => ("\t", control),
            Command::PreviousTab => ("\t", control_shift),
            Command::About
            | Command::NewSpace
            | Command::ImportBookmarks
            | Command::ExportBookmarks
            | Command::ShowDownloads
            | Command::Share
            | Command::ShowAllTabs => ("", NONE),
        }
    }
}

/// Key equivalents AppKit keeps: Hide, Hide Others and Minimize. Heion's
/// own handler has nothing for them.
fn native_key(event: &NSEvent) -> bool {
    let cmd = NSEventModifierFlags::Command.0;
    let option = NSEventModifierFlags::Option.0;
    let held = event.modifierFlags().0
        & (cmd | option | NSEventModifierFlags::Shift.0 | NSEventModifierFlags::Control.0);
    let key = event
        .charactersIgnoringModifiers()
        .map(|text| text.to_string().to_lowercase())
        .unwrap_or_default();
    match key.as_str() {
        "h" => held == cmd || held == cmd | option,
        "m" => held == cmd,
        _ => false,
    }
}

define_class!(
    /// The menu bar itself, which leaves keystrokes to the window.
    #[unsafe(super(NSMenu, NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "HeionMainMenu"]
    struct MainMenu;

    impl MainMenu {
        #[unsafe(method(performKeyEquivalent:))]
        fn perform_key_equivalent(&self, event: &NSEvent) -> Bool {
            if !native_key(event) {
                return Bool::NO;
            }
            // SAFETY: the superclass's own implementation, with the event it
            // was given.
            unsafe { msg_send![super(self), performKeyEquivalent: event] }
        }
    }
);

define_class!(
    /// Where a chosen item goes: on to the event loop.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "HeionMenuTarget"]
    #[ivars = EventLoopProxy<WakerEvent>]
    struct Target;

    impl Target {
        #[unsafe(method(chosen:))]
        fn chosen(&self, item: &NSMenuItem) {
            if let Some(command) = Command::from_tag(item.tag()) {
                let _ = self.ivars().send_event(WakerEvent::Menu(command));
            }
        }
    }
);

thread_local! {
    /// The target outlives every item: AppKit holds menu targets weakly.
    static TARGET: OnceCell<Retained<Target>> = const { OnceCell::new() };
}

fn menu(mtm: MainThreadMarker, title: &str) -> Retained<NSMenu> {
    NSMenu::initWithTitle(NSMenu::alloc(mtm), &NSString::from_str(title))
}

fn add_item(
    menu: &NSMenu,
    mtm: MainThreadMarker,
    title: &str,
    action: Sel,
    key: &str,
    modifiers: NSEventModifierFlags,
) -> Retained<NSMenuItem> {
    // SAFETY: a fresh item with a title, a selector and a key equivalent.
    let item = unsafe {
        NSMenuItem::initWithTitle_action_keyEquivalent(
            NSMenuItem::alloc(mtm),
            &NSString::from_str(title),
            Some(action),
            &NSString::from_str(key),
        )
    };
    item.setKeyEquivalentModifierMask(modifiers);
    menu.addItem(&item);
    item
}

fn add_command(menu: &NSMenu, mtm: MainThreadMarker, target: &Target, command: Command) {
    let (key, modifiers) = command.shortcut();
    let item = add_item(menu, mtm, &command.title(), sel!(chosen:), key, modifiers);
    item.setTag(command.tag());
    // SAFETY: the target responds to `chosen:` and is kept alive in TARGET.
    unsafe { item.setTarget(Some(target)) };
}

fn add_separator(menu: &NSMenu, mtm: MainThreadMarker) {
    menu.addItem(&NSMenuItem::separatorItem(mtm));
}

fn add_submenu(bar: &NSMenu, mtm: MainThreadMarker, submenu: &NSMenu) {
    let holder = NSMenuItem::new(mtm);
    holder.setSubmenu(Some(submenu));
    bar.addItem(&holder);
}

/// Put Heion's menu bar in place of winit's default one. Called once the
/// application has finished launching, since winit installs its own then.
pub(crate) fn install(proxy: EventLoopProxy<WakerEvent>) {
    let Some(mtm) = MainThreadMarker::new() else {
        return;
    };
    let target = Target::alloc(mtm).set_ivars(proxy);
    // SAFETY: NSObject's designated initialiser.
    let target: Retained<Target> = unsafe { msg_send![super(target), init] };
    let bar = MainMenu::alloc(mtm).set_ivars(());
    // SAFETY: NSMenu's designated initialiser, with a title.
    let bar: Retained<MainMenu> =
        unsafe { msg_send![super(bar), initWithTitle: &*NSString::from_str("")] };
    let app_name = heion_core::APP_NAME;

    let app = menu(mtm, app_name);
    add_command(&app, mtm, &target, Command::About);
    add_separator(&app, mtm);
    add_command(&app, mtm, &target, Command::Settings);
    add_separator(&app, mtm);
    let services = menu(mtm, tr("menu-services"));
    add_item(
        &app,
        mtm,
        tr("menu-services"),
        sel!(submenuAction:),
        "",
        NSEventModifierFlags(0),
    )
    .setSubmenu(Some(&services));
    add_separator(&app, mtm);
    let cmd = NSEventModifierFlags::Command;
    add_item(
        &app,
        mtm,
        &message("menu-hide", [("app", app_name.into())]),
        sel!(hide:),
        "h",
        cmd,
    );
    add_item(
        &app,
        mtm,
        tr("menu-hide-others"),
        sel!(hideOtherApplications:),
        "h",
        NSEventModifierFlags(cmd.0 | NSEventModifierFlags::Option.0),
    );
    add_item(
        &app,
        mtm,
        tr("menu-show-all"),
        sel!(unhideAllApplications:),
        "",
        NSEventModifierFlags(0),
    );
    add_separator(&app, mtm);
    add_command(&app, mtm, &target, Command::Quit);

    let file = menu(mtm, tr("menu-file"));
    for command in [
        Command::NewTab,
        Command::NewSpace,
        Command::NewPrivateSpace,
        Command::ReopenClosedTab,
        Command::OpenLocation,
    ] {
        add_command(&file, mtm, &target, command);
    }
    add_separator(&file, mtm);
    add_command(&file, mtm, &target, Command::CloseTab);
    add_command(&file, mtm, &target, Command::Share);
    add_separator(&file, mtm);
    add_command(&file, mtm, &target, Command::ImportBookmarks);
    add_command(&file, mtm, &target, Command::ExportBookmarks);

    let edit = menu(mtm, tr("menu-edit"));
    add_command(&edit, mtm, &target, Command::Undo);
    add_command(&edit, mtm, &target, Command::Redo);
    add_separator(&edit, mtm);
    for command in [
        Command::Cut,
        Command::Copy,
        Command::Paste,
        Command::SelectAll,
    ] {
        add_command(&edit, mtm, &target, command);
    }
    add_separator(&edit, mtm);
    for command in [Command::Find, Command::FindNext, Command::FindPrevious] {
        add_command(&edit, mtm, &target, command);
    }
    add_separator(&edit, mtm);
    add_command(&edit, mtm, &target, Command::FillLogin);

    let view = menu(mtm, tr("menu-view"));
    add_command(&view, mtm, &target, Command::ToggleSidebar);
    add_separator(&view, mtm);
    add_command(&view, mtm, &target, Command::Reload);
    add_command(&view, mtm, &target, Command::Stop);
    add_command(&view, mtm, &target, Command::QuietMode);
    add_command(&view, mtm, &target, Command::SplitView);
    add_separator(&view, mtm);
    for command in [Command::ZoomIn, Command::ZoomOut, Command::ActualSize] {
        add_command(&view, mtm, &target, command);
    }

    let history = menu(mtm, tr("menu-history"));
    add_command(&history, mtm, &target, Command::Back);
    add_command(&history, mtm, &target, Command::Forward);
    add_separator(&history, mtm);
    add_command(&history, mtm, &target, Command::ShowHistory);
    add_command(&history, mtm, &target, Command::ShowDownloads);

    let spaces = menu(mtm, tr("menu-spaces"));
    add_command(&spaces, mtm, &target, Command::ToggleFavourite);
    add_separator(&spaces, mtm);
    add_command(&spaces, mtm, &target, Command::PreviousSpace);
    add_command(&spaces, mtm, &target, Command::NextSpace);
    add_separator(&spaces, mtm);
    add_command(&spaces, mtm, &target, Command::ShowAllTabs);

    let window = menu(mtm, tr("menu-window"));
    add_item(
        &window,
        mtm,
        tr("menu-minimize"),
        sel!(performMiniaturize:),
        "m",
        cmd,
    );
    add_item(
        &window,
        mtm,
        tr("menu-zoom-window"),
        sel!(performZoom:),
        "",
        NSEventModifierFlags(0),
    );
    add_separator(&window, mtm);
    add_command(&window, mtm, &target, Command::SwitchTab);
    add_command(&window, mtm, &target, Command::NextTab);
    add_command(&window, mtm, &target, Command::PreviousTab);
    add_separator(&window, mtm);
    add_item(
        &window,
        mtm,
        tr("menu-bring-all-to-front"),
        sel!(arrangeInFront:),
        "",
        NSEventModifierFlags(0),
    );

    for submenu in [&app, &file, &edit, &view, &history, &spaces, &window] {
        add_submenu(&bar, mtm, submenu);
    }
    let application = NSApplication::sharedApplication(mtm);
    application.setMainMenu(Some(&bar));
    application.setServicesMenu(Some(&services));
    application.setWindowsMenu(Some(&window));
    TARGET.with(|cell| {
        let _ = cell.set(target);
    });
}

impl RunningApp {
    /// Carry out what was chosen from the menu bar, as its shortcut would.
    pub(super) fn menu_command(&mut self, command: Command) {
        let state = self.state.clone();
        match command {
            Command::About => self.apply_action(UiAction::OpenSettingsSection(
                crate::state::SettingsSection::About,
            )),
            Command::Settings => self.apply_action(UiAction::OpenSettings),
            Command::Quit => {
                state.quit_requested.set(true);
                state.window.request_redraw();
            },
            Command::NewTab => self.apply_action(UiAction::OpenCommand(ui::CommandMode::NewTab)),
            Command::NewSpace => self.apply_action(UiAction::NewWorkspace),
            Command::NewPrivateSpace => self.apply_action(UiAction::NewPrivateWorkspace),
            Command::ReopenClosedTab => self.apply_action(UiAction::ReopenClosedTab),
            Command::OpenLocation => {
                self.apply_action(UiAction::OpenCommand(ui::CommandMode::CurrentTab));
            },
            Command::CloseTab => {
                let active = state.browser.borrow().active_tab;
                if let Some(tab) = active {
                    self.apply_action(UiAction::CloseTab(tab));
                }
            },
            Command::ImportBookmarks => self.apply_action(UiAction::ImportBookmarks),
            Command::ExportBookmarks => self.apply_action(UiAction::ExportBookmarks),
            Command::Undo
            | Command::Redo
            | Command::Cut
            | Command::Copy
            | Command::Paste
            | Command::SelectAll => self.edit(command),
            Command::Find => self.open_find(),
            Command::FindNext => self.step_find(true),
            Command::FindPrevious => self.step_find(false),
            Command::FillLogin => self.apply_action(UiAction::FillSavedLogin),
            Command::ToggleSidebar => self.apply_action(UiAction::ToggleSidebar),
            Command::Reload => self.apply_action(UiAction::Reload),
            Command::Stop => self.apply_action(UiAction::StopLoading),
            Command::ZoomIn | Command::ZoomOut | Command::ActualSize => {
                if let Some(webview) = state.active_webview() {
                    let step = match command {
                        Command::ZoomIn => crate::app::ZoomStep::In,
                        Command::ZoomOut => crate::app::ZoomStep::Out,
                        _ => crate::app::ZoomStep::Reset,
                    };
                    state.zoom_page(&webview, step);
                    state.window.request_redraw();
                }
            },
            Command::Back => self.apply_action(UiAction::Back),
            Command::Forward => self.apply_action(UiAction::Forward),
            Command::ShowHistory => self.apply_action(UiAction::OpenHistory),
            Command::ShowDownloads => self.apply_action(UiAction::OpenDownloads),
            Command::ToggleFavourite => self.apply_action(UiAction::ToggleFavourite),
            Command::QuietMode => self.apply_action(UiAction::ToggleQuiet),
            Command::SplitView => self.apply_action(UiAction::ToggleSplit),
            // At the top of the page, under the address.
            Command::Share => {
                let content = self.content_rect_points;
                let at = egui::Rect::from_center_size(
                    egui::pos2(content.center().x, content.min.y + 8.0),
                    egui::vec2(1.0, 1.0),
                );
                self.apply_action(UiAction::Share(None, at));
            },
            Command::PreviousSpace => {
                self.apply_gesture(gestures::GestureAction::PreviousWorkspace);
            },
            Command::NextSpace => self.apply_gesture(gestures::GestureAction::NextWorkspace),
            Command::ShowAllTabs => self.apply_action(UiAction::OpenTabManager),
            Command::SwitchTab => {
                self.apply_action(UiAction::OpenCommand(ui::CommandMode::TabSearch));
            },
            Command::NextTab | Command::PreviousTab => {
                let tab = state
                    .browser
                    .borrow()
                    .adjacent_tab(command == Command::NextTab);
                if let Some(tab) = tab {
                    self.apply_action(UiAction::SelectTab(tab));
                }
            },
        }
        state.window.request_redraw();
    }

    /// An Edit item, sent where typing goes: to the page as the engine's own
    /// editing action or keystroke, or to the chrome's focused field as the
    /// event egui would have made of the shortcut.
    fn edit(&mut self, command: Command) {
        if self.keyboard_to_page() {
            let Some(webview) = self.state.active_webview() else {
                return;
            };
            let clipboard = match command {
                Command::Cut => Some(ClipboardAction::Cut),
                Command::Copy => Some(ClipboardAction::Copy),
                Command::Paste => Some(ClipboardAction::Paste),
                _ => None,
            };
            if let Some(action) = clipboard {
                webview.notify_input_event(InputEvent::EditingAction(action));
                return;
            }
            let (character, code, shift) = match command {
                Command::Undo => ("z", keyboard_types::Code::KeyZ, false),
                Command::Redo => ("z", keyboard_types::Code::KeyZ, true),
                _ => ("a", keyboard_types::Code::KeyA, false),
            };
            let mut modifiers = keyboard_types::Modifiers::META;
            if shift {
                modifiers |= keyboard_types::Modifiers::SHIFT;
            }
            for key_state in [keyboard_types::KeyState::Down, keyboard_types::KeyState::Up] {
                let event = servo::KeyboardEvent::new_without_event(
                    key_state,
                    keyboard_types::Key::Character(character.into()),
                    code,
                    keyboard_types::Location::Standard,
                    modifiers,
                    false,
                    false,
                );
                self.send_key_to_page(&webview, event);
            }
            return;
        }
        let event = match command {
            Command::Cut => egui::Event::Cut,
            Command::Copy => egui::Event::Copy,
            Command::Paste => match self.egui_glow.egui_winit.clipboard_text() {
                Some(text) => egui::Event::Paste(text),
                None => return,
            },
            _ => egui::Event::Key {
                key: if command == Command::SelectAll {
                    egui::Key::A
                } else {
                    egui::Key::Z
                },
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: if command == Command::Redo {
                    egui::Modifiers::COMMAND | egui::Modifiers::SHIFT
                } else {
                    egui::Modifiers::COMMAND
                },
            },
        };
        self.egui_glow
            .egui_winit
            .egui_input_mut()
            .events
            .push(event);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_command_comes_back_from_its_tag_with_a_title() {
        for command in Command::ALL {
            assert_eq!(Command::from_tag(command.tag()), Some(command));
            let title = command.title();
            assert!(
                !title.is_empty() && !title.starts_with("menu-"),
                "{command:?}: {title}"
            );
        }
        assert_eq!(Command::from_tag(0), None);
        assert_eq!(Command::from_tag(Command::ALL.len() as isize + 1), None);
    }
}
