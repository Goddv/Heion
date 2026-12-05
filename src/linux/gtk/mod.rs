//! The GTK 4 frontend, built with libadwaita so it is a GNOME application in
//! every respect the desktop cares about: its header bars, its sidebar, its
//! dark style and accent, its dialogs and its keyboard shortcuts.
//!
//! The layout is Heion's: a sidebar of Spaces and their tabs beside the page,
//! with pinned tabs above the rest and favourites above both. The sidebar is
//! an `AdwOverlaySplitView`, so it folds over the page on a narrow window and
//! can be hidden outright, which is the Full Page layout.

mod history;
mod preferences;

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

use adw::prelude::*;
use gtk::{gdk, gio, glib};
use gtk4 as gtk;
use libadwaita as adw;
use servo_gtk::WebView;

use super::model::{Browser, Command, Effect, TabId};
use super::pages::{self, Look};
use super::prefs::{Layout, Prefs};
use crate::l10n::text as tr;
use crate::theme::ThemeMode;

const APP_ID: &str = "app.heion.Heion";
/// The icon the packages install (hicolor `heion`).
const ICON: &str = "heion";

pub fn run() -> Result<(), Box<dyn std::error::Error>> {
    // The X11 window class, matched against the desktop file's
    // StartupWMClass. Wayland uses the application id.
    glib::set_prgname(Some("heion"));
    let app = adw::Application::builder()
        .application_id(APP_ID)
        .flags(gio::ApplicationFlags::HANDLES_OPEN)
        .build();
    let ui: Rc<RefCell<Option<Rc<Ui>>>> = Rc::default();

    let slot = ui.clone();
    app.connect_activate(move |app| {
        Ui::get_or_build(&slot, app).window.present();
    });
    let slot = ui.clone();
    app.connect_open(move |app, files, _hint| {
        let ui = Ui::get_or_build(&slot, app);
        for file in files {
            let effects = ui.browser.borrow_mut().apply(Command::NewTab {
                url: Some(file.uri().to_string()),
                select: true,
            });
            ui.run(effects);
        }
        ui.window.present();
    });
    // GTK is initialised by the time `startup` runs, and not before: anything
    // that touches the display or windows in general belongs here.
    app.connect_startup(|app| {
        gtk::Window::set_default_icon_name(ICON);
        install_accels(app);
    });

    // GApplication rejects options it does not know, and `--frontend=` is
    // Heion's, already read by the time we get here.
    let args: Vec<String> = std::env::args()
        .filter(|arg| !arg.starts_with(super::frontend::ARG_PREFIX))
        .collect();
    let status = app.run_with_args(&args);
    if let Some(ui) = ui.borrow().as_ref() {
        ui.browser.borrow_mut().flush();
    }
    if status == glib::ExitCode::SUCCESS {
        Ok(())
    } else {
        Err("the GTK application exited with an error".into())
    }
}

/// Keyboard shortcuts, as `(action, accelerators)`. Shown in the menus and
/// handled before the page sees the key, like any browser.
const ACCELS: &[(&str, &[&str])] = &[
    ("win.new-tab", &["<Control>t"]),
    ("win.close-tab", &["<Control>w", "<Control>F4"]),
    ("win.reopen-tab", &["<Control><Shift>t"]),
    ("win.focus-address", &["<Control>l", "<Alt>d", "F6"]),
    ("win.reload", &["<Control>r", "F5"]),
    ("win.back", &["<Alt>Left", "BackSpace"]),
    ("win.forward", &["<Alt>Right"]),
    ("win.home", &["<Alt>Home"]),
    ("win.next-tab", &["<Control>Tab", "<Control>Page_Down"]),
    (
        "win.previous-tab",
        &["<Control><Shift>Tab", "<Control>Page_Up"],
    ),
    ("win.next-space", &["<Control><Alt>Right"]),
    ("win.previous-space", &["<Control><Alt>Left"]),
    ("win.new-space", &["<Control><Shift>n"]),
    ("win.favourite", &["<Control>d"]),
    ("win.history", &["<Control>h", "<Control>y"]),
    (
        "win.zoom-in",
        &["<Control>plus", "<Control>equal", "<Control>KP_Add"],
    ),
    ("win.zoom-out", &["<Control>minus", "<Control>KP_Subtract"]),
    ("win.zoom-reset", &["<Control>0", "<Control>KP_0"]),
    ("win.toggle-sidebar", &["<Control>s", "F9"]),
    ("win.fullscreen", &["F11"]),
    ("win.preferences", &["<Control>comma"]),
    ("app.quit", &["<Control>q"]),
];

fn install_accels(app: &adw::Application) {
    for (action, accels) in ACCELS {
        app.set_accels_for_action(action, accels);
    }
    for index in 1..=9u32 {
        app.set_accels_for_action(
            &format!("win.select-tab({})", index - 1),
            &[&format!("<Control>{index}"), &format!("<Alt>{index}")],
        );
    }
    let quit = gio::SimpleAction::new("quit", None);
    let weak = app.downgrade();
    quit.connect_activate(move |_, _| {
        if let Some(app) = weak.upgrade() {
            for window in app.windows() {
                window.close();
            }
        }
    });
    app.add_action(&quit);
}

/// The views a tab row is made of, kept to update it in place.
struct Row {
    label: gtk::Label,
    spinner: gtk::Spinner,
}

pub(super) struct Ui {
    window: adw::ApplicationWindow,
    browser: RefCell<Browser>,
    views: RefCell<HashMap<TabId, WebView>>,
    rows: RefCell<HashMap<TabId, Row>>,
    /// Tab ids in sidebar order, for the row a click or drop lands on.
    order: RefCell<Vec<TabId>>,
    stack: gtk::Stack,
    split: adw::OverlaySplitView,
    toasts: adw::ToastOverlay,
    address: gtk::Entry,
    forward: gtk::Button,
    reload: gtk::Button,
    star: gtk::Button,
    tabs: gtk::ListBox,
    favourites: gtk::FlowBox,
    space_button: gtk::MenuButton,
    pulsing: Rc<Cell<bool>>,
}

impl Ui {
    fn get_or_build(slot: &Rc<RefCell<Option<Rc<Ui>>>>, app: &adw::Application) -> Rc<Ui> {
        if let Some(ui) = slot.borrow().as_ref() {
            return ui.clone();
        }
        let ui = Ui::build(app);
        *slot.borrow_mut() = Some(ui.clone());
        ui
    }

    fn build(app: &adw::Application) -> Rc<Ui> {
        let browser = Browser::load();
        apply_style(&browser.prefs);

        // ── Sidebar ────────────────────────────────────────────────────────
        let space_button = gtk::MenuButton::builder()
            .always_show_arrow(true)
            .tooltip_text(tr("settings-spaces"))
            .build();
        space_button.add_css_class("flat");
        let new_tab_button = gtk::Button::builder()
            .icon_name("tab-new-symbolic")
            .tooltip_text(tr("common-new-tab"))
            .action_name("win.new-tab")
            .build();
        let sidebar_header = adw::HeaderBar::builder()
            .title_widget(&space_button)
            .show_end_title_buttons(false)
            .build();
        sidebar_header.pack_end(&new_tab_button);

        let favourites = gtk::FlowBox::builder()
            .selection_mode(gtk::SelectionMode::None)
            .max_children_per_line(6)
            .min_children_per_line(3)
            .homogeneous(true)
            .row_spacing(6)
            .column_spacing(6)
            .margin_start(10)
            .margin_end(10)
            .margin_top(6)
            .margin_bottom(6)
            .build();
        let tabs = gtk::ListBox::builder()
            .selection_mode(gtk::SelectionMode::Single)
            .activate_on_single_click(true)
            .build();
        tabs.add_css_class("navigation-sidebar");
        let new_tab_row = gtk::Button::builder()
            .action_name("win.new-tab")
            .child(
                &adw::ButtonContent::builder()
                    .icon_name("list-add-symbolic")
                    .label(tr("common-new-tab-action"))
                    .halign(gtk::Align::Start)
                    .build(),
            )
            .margin_start(6)
            .margin_end(6)
            .margin_bottom(6)
            .build();
        new_tab_row.add_css_class("flat");

        let sidebar_box = gtk::Box::new(gtk::Orientation::Vertical, 0);
        sidebar_box.append(&favourites);
        sidebar_box.append(&tabs);
        sidebar_box.append(&new_tab_row);
        let sidebar_scroll = gtk::ScrolledWindow::builder()
            .hscrollbar_policy(gtk::PolicyType::Never)
            .vexpand(true)
            .child(&sidebar_box)
            .build();
        let sidebar = adw::ToolbarView::new();
        sidebar.add_top_bar(&sidebar_header);
        sidebar.set_content(Some(&sidebar_scroll));

        // ── Page ───────────────────────────────────────────────────────────
        let toggle = gtk::ToggleButton::builder()
            .icon_name("sidebar-show-symbolic")
            .tooltip_text(tr("common-sidebar"))
            .build();
        let back = nav_button("go-previous-symbolic", tr("common-back"), "win.back");
        let forward = nav_button("go-next-symbolic", tr("common-forward"), "win.forward");
        let reload = nav_button("view-refresh-symbolic", "Reload", "win.reload");
        let address = gtk::Entry::builder()
            .hexpand(true)
            .input_purpose(gtk::InputPurpose::Url)
            .placeholder_text(tr("common-search-hint"))
            .primary_icon_name("system-search-symbolic")
            .build();
        address.set_progress_pulse_step(0.12);
        let clamp = adw::Clamp::builder()
            .maximum_size(760)
            .tightening_threshold(520)
            .child(&address)
            .hexpand(true)
            .build();
        let star = nav_button(
            "non-starred-symbolic",
            tr("common-favourites"),
            "win.favourite",
        );
        let menu = gtk::MenuButton::builder()
            .icon_name("open-menu-symbolic")
            .menu_model(&main_menu())
            .primary(true)
            .tooltip_text("Menu")
            .build();
        let header = adw::HeaderBar::new();
        header.pack_start(&toggle);
        header.pack_start(&back);
        header.pack_start(&forward);
        header.pack_start(&reload);
        header.set_title_widget(Some(&clamp));
        header.pack_end(&menu);
        header.pack_end(&star);

        let stack = gtk::Stack::builder()
            .transition_type(gtk::StackTransitionType::Crossfade)
            .transition_duration(120)
            .hexpand(true)
            .vexpand(true)
            .build();
        let toasts = adw::ToastOverlay::new();
        toasts.set_child(Some(&stack));
        let page = adw::ToolbarView::new();
        page.add_top_bar(&header);
        page.set_content(Some(&toasts));

        let split = adw::OverlaySplitView::builder()
            .sidebar(&sidebar)
            .content(&page)
            .min_sidebar_width(200.0)
            .max_sidebar_width(f64::from(browser.prefs.sidebar_width.max(200.0)))
            .show_sidebar(browser.prefs.layout == Layout::Sidebar)
            .build();
        split
            .bind_property("show-sidebar", &toggle, "active")
            .bidirectional()
            .sync_create()
            .build();

        let window = adw::ApplicationWindow::builder()
            .application(app)
            .default_width(1280)
            .default_height(820)
            .title(heion_core::APP_NAME)
            .icon_name(ICON)
            .content(&split)
            .build();
        let breakpoint = adw::Breakpoint::new(
            adw::BreakpointCondition::parse("max-width: 720sp").expect("valid breakpoint"),
        );
        breakpoint.add_setter(&split, "collapsed", Some(&true.to_value()));
        window.add_breakpoint(breakpoint);

        let ui = Rc::new(Ui {
            window,
            browser: RefCell::new(browser),
            views: RefCell::default(),
            rows: RefCell::default(),
            order: RefCell::default(),
            stack,
            split,
            toasts,
            address,
            forward,
            reload,
            star,
            tabs,
            favourites,
            space_button,
            pulsing: Rc::default(),
        });
        ui.connect();
        ui.install_actions();
        ui.install_shortcuts();
        let effects = ui.browser.borrow_mut().start();
        ui.run(effects);
        ui.refresh_favourites();
        ui.refresh_chrome_prefs();
        ui
    }

    fn connect(self: &Rc<Self>) {
        let weak = Rc::downgrade(self);
        self.address.connect_activate(move |entry| {
            if let Some(ui) = weak.upgrade() {
                let input = entry.text().to_string();
                ui.dispatch(Command::Navigate { tab: None, input });
                if let Some(view) = ui.current_view() {
                    view.grab_focus();
                }
            }
        });

        let weak = Rc::downgrade(self);
        self.tabs.connect_row_activated(move |_, row| {
            if let Some(ui) = weak.upgrade() {
                let id = ui.order.borrow().get(row.index() as usize).copied();
                if let Some(tab) = id {
                    ui.dispatch(Command::Select { tab });
                    if ui.split.is_collapsed() {
                        ui.split.set_show_sidebar(false);
                    }
                }
            }
        });

        let weak = Rc::downgrade(self);
        self.tabs.set_header_func(move |row, before| {
            let Some(ui) = weak.upgrade() else { return };
            let browser = ui.browser.borrow();
            let order = ui.order.borrow();
            let pinned = |index: i32| {
                order
                    .get(index as usize)
                    .and_then(|id| browser.tab(*id))
                    .is_some_and(|tab| tab.pinned)
            };
            let this_pinned = pinned(row.index());
            let starts_section = match before {
                None => false,
                Some(before) => pinned(before.index()) && !this_pinned,
            };
            row.set_header(
                starts_section
                    .then(|| gtk::Separator::new(gtk::Orientation::Horizontal))
                    .as_ref(),
            );
        });

        let weak = Rc::downgrade(self);
        adw::StyleManager::default().connect_dark_notify(move |_| {
            if let Some(ui) = weak.upgrade() {
                ui.reload_internal_pages();
            }
        });

        let weak = Rc::downgrade(self);
        self.window.connect_close_request(move |_| {
            if let Some(ui) = weak.upgrade() {
                ui.browser.borrow_mut().flush();
            }
            glib::Propagation::Proceed
        });

        let weak = Rc::downgrade(self);
        glib::timeout_add_seconds_local(5, move || match weak.upgrade() {
            Some(ui) => {
                ui.browser.borrow_mut().flush();
                glib::ControlFlow::Continue
            },
            None => glib::ControlFlow::Break,
        });
    }

    /// Handle the browser's shortcuts before the page or a text field sees
    /// them. GTK's application accelerators run after the focused widget,
    /// and the page widget passes every key on.
    fn install_shortcuts(&self) {
        let controller = gtk::ShortcutController::new();
        controller.set_propagation_phase(gtk::PropagationPhase::Capture);
        for (action, accels) in ACCELS {
            for accel in *accels {
                // Backspace is "back" only outside text: leave it to fields
                // and the page.
                if *accel == "BackSpace" {
                    continue;
                }
                if let Some(trigger) = gtk::ShortcutTrigger::parse_string(accel) {
                    controller.add_shortcut(gtk::Shortcut::new(
                        Some(trigger),
                        Some(gtk::NamedAction::new(action)),
                    ));
                }
            }
        }
        for index in 1..=9u32 {
            for accel in [format!("<Control>{index}"), format!("<Alt>{index}")] {
                if let Some(trigger) = gtk::ShortcutTrigger::parse_string(&accel) {
                    let shortcut = gtk::Shortcut::new(
                        Some(trigger),
                        Some(gtk::NamedAction::new("win.select-tab")),
                    );
                    shortcut.set_arguments(Some(&(index - 1).to_variant()));
                    controller.add_shortcut(shortcut);
                }
            }
        }
        self.window.add_controller(controller);
    }

    fn install_actions(self: &Rc<Self>) {
        let simple: &[(&str, fn(&Rc<Ui>))] = &[
            ("new-tab", |ui| {
                ui.dispatch(Command::NewTab {
                    url: None,
                    select: true,
                })
            }),
            ("close-tab", |ui| {
                if let Some(tab) = ui.selected_id() {
                    ui.close_with_undo(tab);
                }
            }),
            ("reopen-tab", |ui| ui.dispatch(Command::ReopenClosed)),
            ("focus-address", |ui| {
                ui.address.grab_focus();
                ui.address.select_region(0, -1);
            }),
            ("reload", |ui| {
                if let Some(view) = ui.current_view() {
                    ui.reload_view(&view);
                }
            }),
            ("back", |ui| {
                if let Some(view) = ui.current_view() {
                    view.go_back();
                }
            }),
            ("forward", |ui| {
                if let Some(view) = ui.current_view() {
                    view.go_forward();
                }
            }),
            ("home", |ui| ui.dispatch(Command::Home)),
            ("next-tab", |ui| ui.dispatch(Command::Cycle { step: 1 })),
            ("previous-tab", |ui| {
                ui.dispatch(Command::Cycle { step: -1 })
            }),
            ("next-space", |ui| {
                ui.dispatch(Command::CycleSpace { step: 1 })
            }),
            ("previous-space", |ui| {
                ui.dispatch(Command::CycleSpace { step: -1 })
            }),
            ("new-space", |ui| ui.ask_space_name(None)),
            ("rename-space", |ui| {
                let active = ui.browser.borrow().active;
                ui.ask_space_name(Some(active));
            }),
            ("remove-space", |ui| {
                let active = ui.browser.borrow().active;
                ui.dispatch(Command::RemoveSpace { index: active });
            }),
            ("favourite", |ui| ui.dispatch(Command::ToggleFavourite)),
            ("history", |ui| history::present(ui)),
            ("zoom-in", |ui| ui.zoom_by(1.1)),
            ("zoom-out", |ui| ui.zoom_by(1.0 / 1.1)),
            ("zoom-reset", |ui| {
                if let Some(tab) = ui.selected_id() {
                    ui.dispatch(Command::Zoom { tab, factor: 1.0 });
                }
            }),
            ("toggle-sidebar", |ui| {
                ui.split.set_show_sidebar(!ui.split.shows_sidebar())
            }),
            ("fullscreen", |ui| {
                ui.window.set_fullscreened(!ui.window.is_fullscreen())
            }),
            ("preferences", |ui| preferences::present(ui)),
            ("about", |ui| ui.about()),
        ];
        for (name, handler) in simple {
            let action = gio::SimpleAction::new(name, None);
            let weak = Rc::downgrade(self);
            let handler = *handler;
            action.connect_activate(move |_, _| {
                if let Some(ui) = weak.upgrade() {
                    handler(&ui);
                }
            });
            self.window.add_action(&action);
        }

        let with_tab: &[(&str, fn(&Rc<Ui>, TabId))] = &[
            ("tab-close", |ui, tab| ui.close_with_undo(tab)),
            ("tab-pin", |ui, tab| ui.dispatch(Command::TogglePin { tab })),
            ("tab-duplicate", |ui, tab| {
                ui.dispatch(Command::Duplicate { tab })
            }),
            ("tab-close-others", |ui, tab| {
                ui.dispatch(Command::CloseOthers { tab })
            }),
            ("tab-reload", |ui, tab| {
                let view = ui.views.borrow().get(&tab).cloned();
                if let Some(view) = view {
                    ui.reload_view(&view);
                }
            }),
        ];
        for (name, handler) in with_tab {
            let action = gio::SimpleAction::new(name, Some(glib::VariantTy::UINT64));
            let weak = Rc::downgrade(self);
            let handler = *handler;
            action.connect_activate(move |_, param| {
                if let (Some(ui), Some(tab)) = (weak.upgrade(), param.and_then(|p| p.get::<u64>()))
                {
                    handler(&ui, tab);
                }
            });
            self.window.add_action(&action);
        }

        let select = gio::SimpleAction::new("select-tab", Some(glib::VariantTy::UINT32));
        let weak = Rc::downgrade(self);
        select.connect_activate(move |_, param| {
            if let (Some(ui), Some(index)) = (weak.upgrade(), param.and_then(|p| p.get::<u32>())) {
                ui.dispatch(Command::SelectIndex {
                    index: index as usize,
                });
            }
        });
        self.window.add_action(&select);

        let space = gio::SimpleAction::new("switch-space", Some(glib::VariantTy::UINT32));
        let weak = Rc::downgrade(self);
        space.connect_activate(move |_, param| {
            if let (Some(ui), Some(index)) = (weak.upgrade(), param.and_then(|p| p.get::<u32>())) {
                ui.dispatch(Command::SwitchSpace {
                    index: index as usize,
                });
            }
        });
        self.window.add_action(&space);

        let open = gio::SimpleAction::new("open-favourite", Some(glib::VariantTy::STRING));
        let weak = Rc::downgrade(self);
        open.connect_activate(move |_, param| {
            if let (Some(ui), Some(url)) = (weak.upgrade(), param.and_then(|p| p.get::<String>())) {
                ui.dispatch(Command::NewTab {
                    url: Some(url),
                    select: true,
                });
            }
        });
        self.window.add_action(&open);

        let forget = gio::SimpleAction::new("remove-favourite", Some(glib::VariantTy::STRING));
        let weak = Rc::downgrade(self);
        forget.connect_activate(move |_, param| {
            if let (Some(ui), Some(url)) = (weak.upgrade(), param.and_then(|p| p.get::<String>())) {
                ui.dispatch(Command::RemoveFavourite { url });
            }
        });
        self.window.add_action(&forget);
    }

    // ── Running commands ───────────────────────────────────────────────────

    pub(super) fn dispatch(self: &Rc<Self>, command: Command) {
        let effects = self.browser.borrow_mut().apply(command);
        self.run(effects);
    }

    fn run(self: &Rc<Self>, effects: Vec<Effect>) {
        for effect in effects {
            match effect {
                Effect::Show { tab, url } => self.show(tab, &url),
                Effect::Load { tab, url } => {
                    let view = self.views.borrow().get(&tab).cloned();
                    match view {
                        Some(view) => self.load(&view, &url),
                        None => {
                            if self.selected_id() == Some(tab) {
                                self.show(tab, &url);
                            }
                        },
                    }
                },
                Effect::Discard { tab } => {
                    // Dropping the last reference to the view drops its
                    // runner, which closes the child's stdin and ends it.
                    if let Some(view) = self.views.borrow_mut().remove(&tab) {
                        self.stack.remove(&view);
                    }
                    self.rows.borrow_mut().remove(&tab);
                },
                Effect::Sidebar => self.refresh_sidebar(),
                Effect::TabChanged { tab } => self.refresh_tab(tab),
                Effect::Zoom { tab, factor } => {
                    if let Some(view) = self.views.borrow().get(&tab) {
                        view.set_zoom_level(factor);
                    }
                },
                Effect::Prefs => {
                    apply_style(&self.browser.borrow().prefs);
                    self.refresh_chrome_prefs();
                    self.reload_internal_pages();
                },
                Effect::Library => {
                    self.refresh_favourites();
                    self.refresh_star();
                },
            }
        }
    }

    fn show(self: &Rc<Self>, tab: TabId, url: &str) {
        let existing = self.views.borrow().get(&tab).cloned();
        let view = match existing {
            Some(view) => view,
            None => {
                let view = self.make_view(tab);
                self.load(&view, url);
                view
            },
        };
        self.stack.set_visible_child(&view);
        self.select_row(tab);
        self.refresh_tab(tab);
        if pages::is_internal(url) {
            self.address.grab_focus();
        } else {
            view.grab_focus();
        }
    }

    fn make_view(self: &Rc<Self>, tab: TabId) -> WebView {
        let view = WebView::new();
        view.set_hexpand(true);
        view.set_vexpand(true);
        let zoom = self.browser.borrow().tab(tab).map_or(1.0, |t| t.zoom);
        view.set_zoom_level(zoom);

        let weak = Rc::downgrade(self);
        view.connect_uri_notify(move |view| {
            if let (Some(ui), Some(url)) = (weak.upgrade(), view.uri()) {
                ui.dispatch(Command::UrlChanged {
                    tab,
                    url: url.to_string(),
                });
            }
        });
        let weak = Rc::downgrade(self);
        view.connect_title_notify(move |view| {
            if let Some(ui) = weak.upgrade() {
                let title = view.title().map(|t| t.to_string()).unwrap_or_default();
                ui.dispatch(Command::TitleChanged { tab, title });
            }
        });
        let weak = Rc::downgrade(self);
        view.connect_is_loading_notify(move |view| {
            if let Some(ui) = weak.upgrade() {
                ui.dispatch(Command::Loading {
                    tab,
                    loading: view.is_loading(),
                });
            }
        });
        let weak = Rc::downgrade(self);
        view.connect_create_web_view(move |_, url| {
            if let Some(ui) = weak.upgrade() {
                ui.dispatch(Command::NewTab {
                    url: Some(url.to_owned()),
                    select: true,
                });
            }
        });
        self.stack.add_named(&view, Some(&tab.to_string()));
        self.views.borrow_mut().insert(tab, view.clone());
        view
    }

    fn look(&self) -> Look<'static> {
        Look {
            dark: adw::StyleManager::default().is_dark(),
            accent: "#3584e4",
        }
    }

    fn load(&self, view: &WebView, url: &str) {
        if pages::is_internal(url) {
            let look = self.look();
            let html = pages::html(url, &mut self.browser.borrow_mut(), &look);
            view.load_html(&html, None);
        } else {
            view.load_url(url);
        }
    }

    fn reload_view(&self, view: &WebView) {
        let tab = self
            .views
            .borrow()
            .iter()
            .find(|(_, v)| *v == view)
            .map(|(id, _)| *id);
        let url = tab.and_then(|tab| self.browser.borrow().tab(tab).map(|t| t.url.clone()));
        match url {
            Some(url) if pages::is_internal(&url) => self.load(view, &url),
            _ => view.reload(),
        }
    }

    fn reload_internal_pages(&self) {
        let views: Vec<(TabId, WebView)> = self
            .views
            .borrow()
            .iter()
            .map(|(id, v)| (*id, v.clone()))
            .collect();
        for (tab, view) in views {
            let url = self.browser.borrow().tab(tab).map(|t| t.url.clone());
            if let Some(url) = url.filter(|url| pages::is_internal(url)) {
                self.load(&view, &url);
            }
        }
    }

    fn selected_id(&self) -> Option<TabId> {
        self.browser.borrow().space().selected
    }

    fn current_view(&self) -> Option<WebView> {
        let tab = self.selected_id()?;
        self.views.borrow().get(&tab).cloned()
    }

    fn zoom_by(self: &Rc<Self>, step: f64) {
        let current = self
            .browser
            .borrow()
            .selected()
            .map(|tab| (tab.id, tab.zoom));
        if let Some((tab, zoom)) = current {
            self.dispatch(Command::Zoom {
                tab,
                factor: zoom * step,
            });
        }
    }

    fn close_with_undo(self: &Rc<Self>, tab: TabId) {
        let internal = self
            .browser
            .borrow()
            .tab(tab)
            .is_none_or(|t| pages::is_internal(&t.url));
        self.dispatch(Command::Close { tab });
        if internal {
            return;
        }
        let toast = adw::Toast::builder()
            .title("Tab closed")
            .button_label("Undo")
            .timeout(4)
            .build();
        let weak = Rc::downgrade(self);
        toast.connect_button_clicked(move |_| {
            if let Some(ui) = weak.upgrade() {
                ui.dispatch(Command::ReopenClosed);
            }
        });
        self.toasts.add_toast(toast);
    }

    // ── Drawing the chrome ─────────────────────────────────────────────────

    fn refresh_sidebar(self: &Rc<Self>) {
        let browser = self.browser.borrow();
        let prefs = &browser.prefs;
        self.tabs.remove_all();
        let mut rows = HashMap::new();
        let mut order = Vec::new();
        for tab in &browser.space().tabs {
            let row = self.tab_row(
                tab.id,
                &tab.label(),
                tab.pinned,
                tab.loading,
                prefs,
                &mut rows,
            );
            self.tabs.append(&row);
            order.push(tab.id);
        }
        drop(browser);
        *self.rows.borrow_mut() = rows;
        *self.order.borrow_mut() = order;
        self.tabs.invalidate_headers();
        if let Some(tab) = self.selected_id() {
            self.select_row(tab);
        }
        self.refresh_spaces();
        self.refresh_window_title();
    }

    fn tab_row(
        self: &Rc<Self>,
        tab: TabId,
        label: &str,
        pinned: bool,
        loading: bool,
        prefs: &Prefs,
        rows: &mut HashMap<TabId, Row>,
    ) -> gtk::ListBoxRow {
        let spinner = gtk::Spinner::builder()
            .spinning(loading)
            .visible(loading)
            .build();
        let icon = gtk::Image::from_icon_name(if pinned {
            "view-pin-symbolic"
        } else {
            "web-browser-symbolic"
        });
        icon.set_visible(!loading);
        spinner
            .bind_property("visible", &icon, "visible")
            .invert_boolean()
            .sync_create()
            .build();
        let text = gtk::Label::builder()
            .label(label)
            .xalign(0.0)
            .hexpand(true)
            .ellipsize(gtk::pango::EllipsizeMode::End)
            .build();
        let close = gtk::Button::builder()
            .icon_name("window-close-symbolic")
            .tooltip_text(tr("common-close"))
            .action_name("win.tab-close")
            .action_target(&tab.to_variant())
            .valign(gtk::Align::Center)
            .build();
        close.add_css_class("flat");
        close.add_css_class("circular");
        let always = prefs.always_show_tab_close;
        close.set_opacity(if always { 1.0 } else { 0.0 });

        let content = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        content.append(&spinner);
        content.append(&icon);
        content.append(&text);
        if !pinned {
            content.append(&close);
        }
        let padding = if prefs.compact_sidebar { 0 } else { 3 };
        content.set_margin_top(padding);
        content.set_margin_bottom(padding);

        let row = gtk::ListBoxRow::builder()
            .child(&content)
            .tooltip_text(label)
            .build();

        if !always {
            let hover = gtk::EventControllerMotion::new();
            let shown = close.clone();
            hover.connect_enter(move |_, _, _| shown.set_opacity(1.0));
            let hidden = close.clone();
            hover.connect_leave(move |_| hidden.set_opacity(0.0));
            row.add_controller(hover);
        }

        // Middle click closes, as in every browser.
        let middle = gtk::GestureClick::builder().button(2).build();
        let weak = Rc::downgrade(self);
        middle.connect_released(move |_, _, _, _| {
            if let Some(ui) = weak.upgrade() {
                ui.close_with_undo(tab);
            }
        });
        row.add_controller(middle);

        // Right click: the tab's menu.
        let secondary = gtk::GestureClick::builder().button(3).build();
        let anchor = row.clone();
        secondary.connect_pressed(move |_, _, x, y| {
            let menu = gio::Menu::new();
            let item = |label: &str, action: &str| {
                let item = gio::MenuItem::new(Some(label), None);
                item.set_action_and_target_value(Some(action), Some(&tab.to_variant()));
                item
            };
            let top = gio::Menu::new();
            top.append_item(&item("Reload", "win.tab-reload"));
            top.append_item(&item("Duplicate", "win.tab-duplicate"));
            top.append_item(&item(if pinned { "Unpin" } else { "Pin" }, "win.tab-pin"));
            menu.append_section(None, &top);
            let bottom = gio::Menu::new();
            bottom.append_item(&item("Close Other Tabs", "win.tab-close-others"));
            bottom.append_item(&item(tr("common-close"), "win.tab-close"));
            menu.append_section(None, &bottom);
            let popover = gtk::PopoverMenu::from_model(Some(&menu));
            popover.set_parent(&anchor);
            popover.set_has_arrow(false);
            popover.set_pointing_to(Some(&gdk::Rectangle::new(x as i32, y as i32, 1, 1)));
            popover.connect_closed(|popover| {
                let popover = popover.clone();
                glib::idle_add_local_once(move || popover.unparent());
            });
            popover.popup();
        });
        row.add_controller(secondary);

        // Drag a row onto another to move the tab there.
        let drag = gtk::DragSource::new();
        drag.set_actions(gdk::DragAction::MOVE);
        drag.connect_prepare(move |_, _, _| Some(gdk::ContentProvider::for_value(&tab.to_value())));
        row.add_controller(drag);
        let drop = gtk::DropTarget::new(u64::static_type(), gdk::DragAction::MOVE);
        let weak = Rc::downgrade(self);
        let target = row.clone();
        drop.connect_drop(move |_, value, _, _| {
            let (Some(ui), Ok(moved)) = (weak.upgrade(), value.get::<u64>()) else {
                return false;
            };
            ui.dispatch(Command::Move {
                tab: moved,
                to: target.index().max(0) as usize,
            });
            true
        });
        row.add_controller(drop);

        rows.insert(
            tab,
            Row {
                label: text,
                spinner,
            },
        );
        row
    }

    fn select_row(&self, tab: TabId) {
        let index = self.order.borrow().iter().position(|id| *id == tab);
        match index.and_then(|index| self.tabs.row_at_index(index as i32)) {
            Some(row) => self.tabs.select_row(Some(&row)),
            None => self.tabs.unselect_all(),
        }
    }

    fn refresh_tab(&self, tab: TabId) {
        let browser = self.browser.borrow();
        let Some(t) = browser.tab(tab) else { return };
        if let Some(row) = self.rows.borrow().get(&tab) {
            row.label.set_label(&t.label());
            row.spinner.set_visible(t.loading);
            row.spinner.set_spinning(t.loading);
        }
        if browser.space().selected != Some(tab) {
            return;
        }
        let editing = self
            .address
            .state_flags()
            .contains(gtk::StateFlags::FOCUS_WITHIN)
            && !pages::is_internal(&t.url);
        if !editing && self.address.text() != t.address() {
            self.address.set_text(t.address());
        }
        let loading = t.loading;
        drop(browser);
        self.set_pulsing(loading);
        self.refresh_window_title();
        self.refresh_star();
    }

    fn set_pulsing(&self, on: bool) {
        if !on {
            self.pulsing.set(false);
            self.address.set_progress_fraction(0.0);
            return;
        }
        if self.pulsing.replace(true) {
            return;
        }
        // The entry pulses until the flag drops; the timer then ends itself.
        let entry = self.address.downgrade();
        let flag = Rc::downgrade(&self.pulsing);
        glib::timeout_add_local(std::time::Duration::from_millis(90), move || {
            match (entry.upgrade(), flag.upgrade()) {
                (Some(entry), Some(flag)) if flag.get() => {
                    entry.progress_pulse();
                    glib::ControlFlow::Continue
                },
                (Some(entry), _) => {
                    entry.set_progress_fraction(0.0);
                    glib::ControlFlow::Break
                },
                _ => glib::ControlFlow::Break,
            }
        });
    }

    fn refresh_window_title(&self) {
        let label = self.browser.borrow().selected().map(|tab| tab.label());
        let title = match label {
            Some(label) => format!("{label} — {}", heion_core::APP_NAME),
            None => heion_core::APP_NAME.to_owned(),
        };
        self.window.set_title(Some(&title));
    }

    fn refresh_star(&self) {
        let browser = self.browser.borrow();
        let tab = browser.selected();
        let starred = tab.is_some_and(|tab| browser.library.is_favourite(&tab.url));
        let internal = tab.is_none_or(|tab| pages::is_internal(&tab.url));
        self.star.set_icon_name(if starred {
            "starred-symbolic"
        } else {
            "non-starred-symbolic"
        });
        self.star.set_sensitive(!internal);
    }

    fn refresh_spaces(&self) {
        let browser = self.browser.borrow();
        let space = browser.space();
        let mut label = space.name.clone();
        if browser.prefs.show_tab_counts {
            label = format!("{label} · {}", space.tabs.len());
        }
        self.space_button.set_label(&label);

        let menu = gio::Menu::new();
        let list = gio::Menu::new();
        for (index, space) in browser.spaces.iter().enumerate() {
            let name = if browser.prefs.show_tab_counts {
                format!("{} ({})", space.name, space.tabs.len())
            } else {
                space.name.clone()
            };
            let item = gio::MenuItem::new(Some(&name), None);
            item.set_action_and_target_value(
                Some("win.switch-space"),
                Some(&(index as u32).to_variant()),
            );
            list.append_item(&item);
        }
        menu.append_section(None, &list);
        let manage = gio::Menu::new();
        manage.append(Some(tr("sidebar-tool-new-space")), Some("win.new-space"));
        manage.append(
            Some(&format!("{}…", tr("common-rename"))),
            Some("win.rename-space"),
        );
        if browser.spaces.len() > 1 {
            manage.append(Some(tr("common-remove")), Some("win.remove-space"));
        }
        menu.append_section(None, &manage);
        self.space_button.set_menu_model(Some(&menu));
    }

    fn refresh_favourites(&self) {
        while let Some(child) = self.favourites.first_child() {
            self.favourites.remove(&child);
        }
        let browser = self.browser.borrow();
        for favourite in &browser.library.favourites {
            let title = if favourite.title.trim().is_empty() {
                &favourite.url
            } else {
                &favourite.title
            };
            let initial: String = url::Url::parse(&favourite.url)
                .ok()
                .and_then(|u| {
                    u.host_str()
                        .map(|h| h.trim_start_matches("www.").to_owned())
                })
                .unwrap_or_else(|| title.clone())
                .chars()
                .find(|c| c.is_alphanumeric())
                .map(|c| c.to_uppercase().collect())
                .unwrap_or_else(|| "•".to_owned());
            let button = gtk::Button::builder()
                .label(initial)
                .tooltip_text(title)
                .action_name("win.open-favourite")
                .action_target(&favourite.url.to_variant())
                .build();
            button.add_css_class("pill");
            let forget = gtk::GestureClick::builder().button(3).build();
            let url = favourite.url.clone();
            let anchor = button.clone();
            forget.connect_pressed(move |_, _, x, y| {
                let menu = gio::Menu::new();
                let item = gio::MenuItem::new(Some(tr("common-remove")), None);
                item.set_action_and_target_value(
                    Some("win.remove-favourite"),
                    Some(&url.to_variant()),
                );
                menu.append_item(&item);
                let popover = gtk::PopoverMenu::from_model(Some(&menu));
                popover.set_parent(&anchor);
                popover.set_pointing_to(Some(&gdk::Rectangle::new(x as i32, y as i32, 1, 1)));
                popover.connect_closed(|popover| {
                    let popover = popover.clone();
                    glib::idle_add_local_once(move || popover.unparent());
                });
                popover.popup();
            });
            button.add_controller(forget);
            self.favourites.append(&button);
        }
        self.favourites
            .set_visible(!browser.library.favourites.is_empty());
    }

    fn refresh_chrome_prefs(&self) {
        let browser = self.browser.borrow();
        let prefs = &browser.prefs;
        self.forward.set_visible(prefs.show_forward_button);
        self.reload.set_visible(prefs.show_reload_button);
        self.split
            .set_max_sidebar_width(f64::from(prefs.sidebar_width.max(200.0)));
    }

    fn ask_space_name(self: &Rc<Self>, rename: Option<usize>) {
        let current = rename
            .and_then(|index| {
                self.browser
                    .borrow()
                    .spaces
                    .get(index)
                    .map(|s| s.name.clone())
            })
            .unwrap_or_default();
        let dialog = adw::AlertDialog::new(
            Some(if rename.is_some() {
                tr("common-rename")
            } else {
                tr("sidebar-tool-new-space")
            }),
            None,
        );
        let entry = gtk::Entry::builder()
            .text(&current)
            .activates_default(true)
            .build();
        dialog.set_extra_child(Some(&entry));
        dialog.add_response("cancel", tr("common-cancel"));
        dialog.add_response(
            "ok",
            if rename.is_some() {
                tr("common-rename")
            } else {
                tr("common-ok")
            },
        );
        dialog.set_response_appearance("ok", adw::ResponseAppearance::Suggested);
        dialog.set_default_response(Some("ok"));
        dialog.set_close_response("cancel");
        let weak = Rc::downgrade(self);
        dialog.connect_response(None, move |_, response| {
            let Some(ui) = weak.upgrade() else { return };
            if response != "ok" {
                return;
            }
            let name = entry.text().to_string();
            match rename {
                Some(index) => ui.dispatch(Command::RenameSpace { index, name }),
                None => ui.dispatch(Command::NewSpace { name: Some(name) }),
            }
        });
        dialog.present(Some(&self.window));
    }

    fn about(&self) {
        let about = adw::AboutDialog::builder()
            .application_name(heion_core::APP_NAME)
            .application_icon(ICON)
            .version(env!("CARGO_PKG_VERSION"))
            .developer_name("The Heion contributors")
            .license_type(gtk::License::Mpl20)
            .website("https://github.com/Goddv/Heion")
            .issue_url("https://github.com/Goddv/Heion/issues")
            .comments(format!(
                "A calm, workspace-oriented browser built on the Servo engine.\n\nServo {} · GTK {}.{} · libadwaita {}.{}",
                env!("HEION_SERVO_VERSION"),
                gtk::major_version(),
                gtk::minor_version(),
                adw::major_version(),
                adw::minor_version(),
            ))
            .build();
        about.add_credit_section(
            Some("Engine"),
            &[
                "Servo https://servo.org",
                "servo-gtk https://github.com/nacho/servo-gtk",
            ],
        );
        about.present(Some(&self.window));
    }

    pub(super) fn window(&self) -> &adw::ApplicationWindow {
        &self.window
    }
}

fn nav_button(icon: &str, tooltip: &str, action: &str) -> gtk::Button {
    gtk::Button::builder()
        .icon_name(icon)
        .tooltip_text(tooltip)
        .action_name(action)
        .build()
}

fn main_menu() -> gio::Menu {
    let menu = gio::Menu::new();
    let tabs = gio::Menu::new();
    tabs.append(Some(tr("common-new-tab-action")), Some("win.new-tab"));
    tabs.append(Some(tr("sidebar-tool-new-space")), Some("win.new-space"));
    tabs.append(
        Some(tr("sidebar-tool-reopen-closed-tab")),
        Some("win.reopen-tab"),
    );
    menu.append_section(None, &tabs);
    let zoom = gio::Menu::new();
    zoom.append(Some("Zoom In"), Some("win.zoom-in"));
    zoom.append(Some("Zoom Out"), Some("win.zoom-out"));
    zoom.append(Some("Actual Size"), Some("win.zoom-reset"));
    menu.append_section(None, &zoom);
    let tools = gio::Menu::new();
    tools.append(Some(tr("common-history")), Some("win.history"));
    tools.append(Some("Fullscreen"), Some("win.fullscreen"));
    menu.append_section(None, &tools);
    let app = gio::Menu::new();
    app.append(
        Some(&format!("{}…", tr("common-settings"))),
        Some("win.preferences"),
    );
    app.append(
        Some(&format!("{} {}", tr("common-about"), heion_core::APP_NAME)),
        Some("win.about"),
    );
    menu.append_section(None, &app);
    menu
}

/// Light, dark, or whatever the desktop is.
fn apply_style(prefs: &Prefs) {
    adw::StyleManager::default().set_color_scheme(match prefs.theme {
        ThemeMode::Auto => adw::ColorScheme::Default,
        ThemeMode::Light => adw::ColorScheme::ForceLight,
        ThemeMode::Dark => adw::ColorScheme::ForceDark,
    });
}
