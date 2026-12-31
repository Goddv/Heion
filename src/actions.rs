//! Applying what the chrome asked for: `UiAction`s, Space and gesture changes, file pickers and bookmark import.

use super::*;

/// Internal navigation only reveals a destination. Query strings and fragments
/// never select a manager or trigger a setting.
fn internal_action(url: &Url, workspace: usize) -> UiAction {
    match url.host_str() {
        Some("tabs") => UiAction::OpenTabManager,
        Some("updates") => UiAction::OpenUpdates,
        Some("history") => UiAction::OpenHistory,
        Some("downloads") => UiAction::OpenDownloads,
        Some("newtab") => UiAction::NewTab { workspace },
        Some("settings") => ui::settings_address(url.path()),
        _ => UiAction::OpenSettings,
    }
}

impl RunningApp {
    /// Ask for a file; the answer comes back as [`WakerEvent::FilePicked`].
    pub(super) fn pick_file(&self, picked: Picked) {
        let proxy = self.animation_waker.0.clone();
        self.state.pick_file(move |path| {
            let _ = proxy.send_event(WakerEvent::FilePicked(picked, path));
        });
    }

    /// Ask where to save a new file; the answer comes back as
    /// [`WakerEvent::FilePicked`].
    pub(super) fn pick_save_path(&self, picked: Picked, name: &str) {
        let proxy = self.animation_waker.0.clone();
        self.state.pick_save_path(name, move |path| {
            let _ = proxy.send_event(WakerEvent::FilePicked(picked, path));
        });
    }

    /// Ask for a folder; the answer comes back as [`WakerEvent::FilePicked`].
    pub(super) fn pick_folder(&self, picked: Picked) {
        let proxy = self.animation_waker.0.clone();
        self.state.pick_folder(move |path| {
            let _ = proxy.send_event(WakerEvent::FilePicked(picked, path));
        });
    }

    pub(super) fn file_picked(&mut self, picked: Picked, path: std::path::PathBuf) {
        let state = &self.state;
        match picked {
            Picked::Wallpaper { replacing } => {
                if !self.wallpaper.busy {
                    self.wallpaper.load(
                        pictures::Input::File(path),
                        replacing,
                        self.animation_waker.0.clone(),
                    );
                }
            },
            Picked::Passwords => {
                let notice = match state.vault.borrow_mut().import(&path) {
                    Ok(count) => l10n::message("password-imported", [("count", count.into())]),
                    Err(why) => why,
                };
                state.browser.borrow_mut().password_notice = notice;
            },
            Picked::PasswordExport => {
                let outcome = state.vault.borrow().export(&path);
                state.browser.borrow_mut().password_notice = match outcome {
                    Ok(count) => l10n::message(
                        "password-exported",
                        [
                            ("count", count.into()),
                            ("path", path.display().to_string().into()),
                        ],
                    ),
                    Err(why) => why,
                };
            },
            Picked::Bookmarks => {
                let notice = import_bookmarks(state, &path);
                state.browser.borrow_mut().bookmark_notice = notice;
            },
            Picked::ProfilePhoto => {
                let Some(id) = self.photo_for.take() else {
                    return;
                };
                let result = std::fs::read(&path)
                    .map_err(|error| error.to_string())
                    .and_then(|bytes| profiles::set_photo(&id, &bytes));
                if let Err(error) = result {
                    log::warn!(
                        "could not use {} as a profile photo: {error}",
                        path.display()
                    );
                }
            },
            Picked::ExtensionFolder => {
                let result = state.extensions.borrow_mut().install(&path);
                state.browser.borrow_mut().extension_error = result.err();
                state.window.request_redraw();
            },
            Picked::DownloadsFolder => {
                downloads::set_folder(Some(path.clone()));
                self.settings.downloads_folder = Some(path);
                self.settings.save();
            },
        }
    }

    #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
    pub(super) fn start_widget_dictation(&mut self) {
        use widget_composer::Dictation;
        let composer = &mut self.widget_composer;
        if composer.tab.is_some() && !composer.busy() {
            composer.issue = None;
            if macos_sheet::start_widget_dictation(composer.ticket, self.animation_waker.0.clone())
            {
                composer.dictation = Some(Dictation::Starting);
            } else {
                composer.issue = Some("newtab-dictation-failed");
                composer.focus_prompt = true;
            }
        }
        self.state.window.request_redraw();
    }

    #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
    pub(super) fn close_widget_composer(&mut self) {
        if self.widget_composer.generation {
            macos_sheet::cancel_widget_generation();
        }
        if self.widget_composer.dictation.is_some() {
            macos_sheet::cancel_widget_dictation();
        }
        self.widget_composer.close();
    }

    pub(super) fn apply_action(&mut self, action: UiAction) {
        let state = self.state.clone();
        // What is about to replace the page, and which way it is going. A
        // crossing is asked for once, here, rather than at the eight places
        // that can start one — and every one of them either loads something in
        // this tab or shows a different tab, which are the same thing from the
        // page's point of view.
        //
        // Gated on the navigation actually happening, not on the action's
        // name. Clicking the tab you are already on pushes `SelectTab`, the
        // back gesture pushes `Back` whether or not there is anything behind
        // you, and `Open*` on the page already open is a no-op — and a page
        // that slides out to reveal itself says "you went somewhere" when
        // nothing happened.
        let going = match &action {
            UiAction::Back | UiAction::Forward => {
                let forward = matches!(action, UiAction::Forward);
                state
                    .active_webview()
                    .is_some_and(|webview| {
                        if forward {
                            webview.can_go_forward()
                        } else {
                            webview.can_go_back()
                        }
                    })
                    .then_some(if forward {
                        transition::Way::On
                    } else {
                        transition::Way::Back
                    })
            },
            UiAction::SelectTab(id) => {
                let browser = state.browser.borrow();
                // Moving between the panes of a split goes nowhere.
                let beside = browser
                    .split_beside()
                    .is_some_and(|(other, _)| other == *id);
                (browser.active_tab != Some(*id) && !beside).then_some(transition::Way::On)
            },
            UiAction::OpenSettings
            | UiAction::OpenSettingsSection(_)
            | UiAction::OpenSetting(_)
            | UiAction::OpenHistory
            | UiAction::OpenDownloads
            | UiAction::OpenUpdates
            | UiAction::OpenTabManager => {
                let kind = state.browser.borrow().active_tab().map(|tab| tab.kind);
                let already = match action {
                    UiAction::OpenSettings
                    | UiAction::OpenSettingsSection(_)
                    | UiAction::OpenSetting(_) => Some(TabKind::Settings),
                    UiAction::OpenHistory => Some(TabKind::History),
                    UiAction::OpenDownloads => Some(TabKind::Downloads),
                    UiAction::OpenTabManager => Some(TabKind::Tabs),
                    _ => Some(TabKind::Updates),
                };
                (kind != already).then_some(transition::Way::On)
            },
            UiAction::OpenTrouble(trouble, _) => {
                let kind = state.browser.borrow().active_tab().map(|tab| tab.kind);
                (kind != Some(TabKind::Trouble(*trouble))).then_some(transition::Way::On)
            },
            UiAction::Navigate(_) | UiAction::OpenAddress(_) | UiAction::NewTab { .. } => {
                Some(transition::Way::On)
            },
            _ => None,
        };
        if let Some(way) = going {
            self.want_crossing(way);
        }
        match action {
            // A new tab is the new tab page first, with the address bar
            // growing out of the address field over it to type into. Typing
            // takes the page where it was asked to go; Escape leaves the new
            // tab page in front.
            UiAction::OpenCommand(ui::CommandMode::NewTab)
                if self.settings.new_tab_page == NewTabPage::HeionPage
                    && self.settings.seen_setup
                    && state.controls.borrow().is_empty() =>
            {
                self.want_crossing(transition::Way::On);
                let tab_id = {
                    let mut browser = state.browser.borrow_mut();
                    let workspace = browser.active_workspace;
                    browser.add_heion_page(workspace)
                };
                state.activate_tab(tab_id);
                let ctx = &self.egui_glow.egui_ctx;
                egui::Popup::close_all(ctx);
                let origin = ui::address_pill_rect(ctx).unwrap_or_else(|| {
                    let screen = ctx.content_rect();
                    egui::Rect::from_center_size(
                        egui::pos2(screen.center().x, screen.top() + 40.0),
                        egui::vec2(240.0, 36.0),
                    )
                });
                state.browser.borrow_mut().command_bar = Some(ui::CommandBar::from_new_tab(origin));
                state.window.request_redraw();
            },
            UiAction::OpenCommand(_) | UiAction::OpenCommandFrom(_) => {
                if self.settings.seen_setup && state.controls.borrow().is_empty() {
                    let mut browser = state.browser.borrow_mut();
                    egui::Popup::close_all(&self.egui_glow.egui_ctx);
                    let bar = match action {
                        UiAction::OpenCommand(mode) => {
                            ui::CommandBar::new(mode, browser.address_bar())
                        },
                        UiAction::OpenCommandFrom(rect) => ui::CommandBar::from_new_tab(rect),
                        _ => unreachable!(),
                    };
                    browser.command_bar = Some(bar);
                    state.window.request_redraw();
                }
            },
            UiAction::OpenAddress(address) => {
                if let Ok(url) = Url::parse(&address) {
                    if crate::state::is_internal_scheme(url.scheme()) {
                        self.apply_action(UiAction::Navigate(address));
                    } else {
                        let mut browser = state.browser.borrow_mut();
                        let workspace = browser.active_workspace;
                        let tab = browser.add_tab(workspace, address);
                        drop(browser);
                        state.open_tab(tab, url);
                    }
                }
            },
            UiAction::Navigate(address) => {
                let Ok(url) = Url::parse(&address) else {
                    return;
                };
                // A link of a scheme a site handles, typed or pasted, opens
                // on that site, as a link in a page does.
                let url = state
                    .protocol_handlers
                    .borrow()
                    .destination(&url)
                    .unwrap_or(url);
                if crate::state::is_internal_scheme(url.scheme()) {
                    let page = url.as_str();
                    let action = if let Some(trouble) = crate::trouble::Trouble::from_url(page) {
                        UiAction::OpenTrouble(trouble, page.to_owned())
                    } else {
                        internal_action(&url, state.browser.borrow().active_workspace)
                    };
                    self.apply_action(action);
                    return;
                }
                // No URL heuristic needed any more: the engine offers us any
                // response it cannot render, with the real Content-Disposition
                // filename, via notify_unsupported_response.
                // Navigating from the settings tab opens a new web tab; the
                // heion://newtab page navigates in place (open_tab converts it
                // to a web tab below).
                let active_is_settings = state
                    .browser
                    .borrow()
                    .active_tab()
                    .is_some_and(|tab| tab.kind == TabKind::Settings);
                if active_is_settings {
                    let workspace = state.browser.borrow().active_workspace;
                    let tab_id = state.browser.borrow_mut().add_tab(workspace, url.as_str());
                    state.open_tab(tab_id, url);
                    return;
                }
                // The tab's own webview, even under a page saying its last
                // load failed, so trying again keeps the tab's history.
                if let Some(webview) = state.active_tab_webview() {
                    webview.load(url);
                    return;
                }
                let active_tab = state.browser.borrow().active_tab;
                if let Some(tab_id) = active_tab {
                    state.open_tab(tab_id, url);
                }
            },
            UiAction::Back | UiAction::Forward => {
                let forward = matches!(action, UiAction::Forward);
                if let Some(webview) = state.active_tab_webview() {
                    if forward && webview.can_go_forward() {
                        webview.go_forward(1);
                    } else if !forward && webview.can_go_back() {
                        webview.go_back(1);
                    }
                } else {
                    let mut browser = state.browser.borrow_mut();
                    if let Some(id) = browser.active_tab
                        && let Some(tab) = browser.tab_mut(id)
                    {
                        tab.edit_settings_navigation(|nav| nav.travel(forward));
                        state.window.request_redraw();
                    }
                }
            },
            UiAction::StopLoading => state.stop_loading(),
            UiAction::Reload => {
                if let Some(webview) = state.active_tab_webview() {
                    webview.reload();
                    state.window.request_redraw();
                    return;
                }
                if state
                    .browser
                    .borrow()
                    .active_tab()
                    .is_some_and(|tab| tab.kind == TabKind::NewTab)
                {
                    self.photo_refresh.request();
                    state.window.request_redraw();
                    return;
                }
                // A trouble page has no webview to reload — it *is* what
                // happened instead of one. Reloading it means trying the site
                // again, which is the whole point of the page, so the address
                // it is carrying is where reload goes.
                let again = {
                    let browser = state.browser.borrow();
                    browser
                        .active_tab()
                        .filter(|tab| matches!(tab.kind, TabKind::Trouble(_)))
                        .and_then(|tab| crate::trouble::retry_target(&tab.url))
                };
                if let Some(url) = again {
                    self.apply_action(UiAction::Navigate(url));
                }
            },
            UiAction::SelectTab(tab_id) => {
                let webview_missing_url = {
                    let browser = state.browser.borrow();
                    browser
                        .tab(tab_id)
                        .filter(|tab| tab.kind == TabKind::Web && tab.webview.is_none())
                        .map(|tab| tab.url.clone())
                };
                match webview_missing_url {
                    Some(url) => {
                        let url = ui::normalize_url(&url, self.settings.search_engine);
                        if let Ok(url) = Url::parse(&url) {
                            state.open_tab(tab_id, url);
                        }
                    },
                    None => state.activate_tab(tab_id),
                }
            },
            UiAction::NewTab { workspace } => match self.settings.new_tab_page {
                NewTabPage::HeionPage => {
                    let tab_id = state.browser.borrow_mut().add_heion_page(workspace);
                    state.activate_tab(tab_id);
                },
                NewTabPage::Homepage => {
                    let page = self.settings.homepage.clone();
                    let tab_id = state.browser.borrow_mut().add_tab(workspace, page.as_str());
                    if let Ok(url) = Url::parse(&page) {
                        state.open_tab(tab_id, url);
                    }
                },
            },
            UiAction::ToggleSidebar => {
                self.settings.layout = self.settings.layout.toggled();
                self.settings.save();
                state.window.request_redraw();
            },
            UiAction::SavePassword => {
                let (site, username, password) = {
                    let browser = state.browser.borrow();
                    browser.password_draft.clone()
                };
                let outcome = state.vault.borrow_mut().set(&site, &username, &password);
                let mut browser = state.browser.borrow_mut();
                browser.password_notice = match outcome {
                    Ok(()) => {
                        browser.password_draft = Default::default();
                        l10n::message("password-saved", [("site", site.into())])
                    },
                    Err(why) => why,
                };
                state.window.request_redraw();
            },
            UiAction::RemovePassword(site, username) => {
                state.vault.borrow_mut().remove(&site, &username);
                state.window.request_redraw();
            },
            UiAction::SetSiteIdentity(site, identity) => {
                let preference = {
                    let mut compat = state.site_compat.borrow_mut();
                    compat.set(&site, identity);
                    compat.preference()
                };
                state.servo.set_preference(
                    "user_agent_site_overrides",
                    servo::PrefValue::Str(preference),
                );
                if let Some(webview) = state.active_tab_webview() {
                    webview.reload();
                }
                state.window.request_redraw();
            },
            UiAction::ReportBrokenSite => {
                let report = state.browser.borrow().active_tab().and_then(|tab| {
                    let identity = crate::site_compat::site_of(&tab.url)
                        .and_then(|site| state.site_compat.borrow().identity(&site));
                    crate::site_compat::report_url(
                        &tab.url,
                        identity,
                        self.settings.user_agent_compat,
                    )
                });
                if let Some(url) = report.and_then(|report| Url::parse(&report).ok()) {
                    state.open_new_tab(url);
                }
            },
            UiAction::ForgetProtocolHandler(scheme, template) => {
                state
                    .protocol_handlers
                    .borrow_mut()
                    .forget(&scheme, &template);
                state.window.request_redraw();
            },
            UiAction::SetBlockingEnabled(enabled) => {
                state.blocking.borrow_mut().set_enabled(enabled);
                state.window.request_redraw();
            },
            UiAction::SetBlockingException { host, excepted } => {
                state.blocking.borrow_mut().set_excepted(&host, excepted);
                state.window.request_redraw();
            },
            UiAction::ResetBlockingExceptions => {
                state.blocking.borrow_mut().reset_exceptions();
                state.window.request_redraw();
            },
            UiAction::InstallStoreExtension(link) => {
                let mut browser = state.browser.borrow_mut();
                if browser.workspaces[browser.active_workspace].private {
                    return;
                }
                if let Err(error) = state.extensions.borrow().check_capacity() {
                    browser.extension_error = Some(error);
                    state.window.request_redraw();
                } else if !browser.extension_installing {
                    let proxy = self.animation_waker.0.clone();
                    let started = std::thread::Builder::new()
                        .name("Extension download".into())
                        .spawn(move || {
                            let result = extensions::stores::download(&link).map(Box::new);
                            let _ = proxy.send_event(WakerEvent::ExtensionFetched(result));
                        });
                    browser.extension_installing = started.is_ok();
                    browser.extension_error = started.err().map(|error| error.to_string());
                    state.window.request_redraw();
                }
            },
            UiAction::ChooseExtensionFolder => self.pick_folder(Picked::ExtensionFolder),
            UiAction::SetExtensionEnabled { id, enabled } => {
                let result = state.extensions.borrow_mut().set_enabled(id, enabled);
                state.browser.borrow_mut().extension_error = result.err();
                state.window.request_redraw();
            },
            UiAction::SetExtensionPinned { id, pinned } => {
                let result = state.extensions.borrow_mut().set_pinned(id, pinned);
                state.browser.borrow_mut().extension_error = result.err();
                state.window.request_redraw();
            },
            UiAction::RemoveExtension(id) => {
                let result = state.extensions.borrow_mut().remove(id);
                state.browser.borrow_mut().extension_error = result.err();
                state.window.request_redraw();
            },
            UiAction::ForgetPermission(origin, kind) => {
                state.site_permissions.borrow_mut().forget(&origin, kind);
                state.window.request_redraw();
            },
            UiAction::SetPermission(origin, kind, decision) => {
                state
                    .site_permissions
                    .borrow_mut()
                    .remember(&origin, kind, decision);
                state.window.request_redraw();
            },
            // Every password in plaintext: written only where the user
            // chooses, through the system's save dialog, which asks before
            // replacing anything.
            UiAction::ExportPasswords => {
                self.pick_save_path(Picked::PasswordExport, "heion-passwords.json");
            },
            UiAction::Backdrop(change) => {
                use pictures::Change;
                use settings::NewTabBackground;
                match change {
                    Change::Replace(id) => {
                        if !self.wallpaper.busy {
                            self.pick_file(Picked::Wallpaper {
                                replacing: Some(id),
                            });
                        }
                    },
                    Change::Show(_) | Change::Edit(_) => {
                        self.settings.new_tab_background = NewTabBackground::CustomImage;
                        self.settings.save();
                    },
                    _ => {},
                }
                let ctx = &self.egui_glow.egui_ctx;
                self.wallpaper.apply(change, ctx, &self.animation_waker.0);
                // The one behind new tabs may have been the one deleted.
                if self.settings.new_tab_background == NewTabBackground::CustomImage
                    && self.wallpaper.shown().is_none()
                {
                    self.settings.new_tab_background =
                        settings::Settings::default().new_tab_background;
                    self.settings.save();
                }
                state.window.request_redraw();
            },
            UiAction::ImportWallpaper => {
                if !self.wallpaper.busy {
                    self.pick_file(Picked::Wallpaper { replacing: None });
                }
            },
            #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
            UiAction::GenerateWallpaper => {
                if !self.wallpaper.busy {
                    self.wallpaper.error = None;
                    self.wallpaper.busy =
                        macos_sheet::open_wallpaper(&state.window, self.animation_waker.0.clone());
                    if !self.wallpaper.busy {
                        self.wallpaper.error = Some(pictures::Error::Unavailable);
                    }
                }
                state.window.request_redraw();
            },
            #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
            UiAction::OpenWidgetComposer { speak } => {
                self.widget_composer.tab = state.browser.borrow().active_tab().map(|tab| tab.id);
                self.widget_composer.focus_prompt = !speak;
                if speak {
                    self.start_widget_dictation();
                }
                state.window.request_redraw();
            },
            #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
            UiAction::StartWidgetDictation => self.start_widget_dictation(),
            #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
            UiAction::StopWidgetDictation => {
                use widget_composer::Dictation;
                if self.widget_composer.dictation == Some(Dictation::Starting) {
                    macos_sheet::cancel_widget_dictation();
                    self.widget_composer.dictation = None;
                    self.widget_composer.ticket = self.widget_composer.ticket.wrapping_add(1);
                    self.widget_composer.focus_prompt = true;
                } else if self.widget_composer.dictation == Some(Dictation::Listening) {
                    self.widget_composer.dictation = Some(Dictation::Finishing);
                    macos_sheet::stop_widget_dictation();
                }
                state.window.request_redraw();
            },
            #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
            UiAction::GenerateWidget => {
                let composer = &mut self.widget_composer;
                if !composer.busy() {
                    composer.preview = None;
                    composer.issue = None;
                    composer.generation = macos_sheet::generate_widget(
                        composer.prompt.trim(),
                        composer.ticket,
                        self.animation_waker.0.clone(),
                    );
                    if !composer.generation {
                        composer.issue = Some("newtab-widget-generation-failed");
                    }
                }
                state.window.request_redraw();
            },
            #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
            UiAction::SaveCustomWidget => {
                if let Some(preview) = self.widget_composer.preview.as_ref() {
                    if let Some(id) = newtab_custom::insert(&mut self.settings, preview) {
                        self.settings.new_tab_show_widgets = true;
                        self.settings.save();
                        self.close_widget_composer();
                        newtab::reveal_created(&self.egui_glow.egui_ctx, id);
                    } else {
                        self.widget_composer.issue = Some("newtab-widget-creation-failed");
                    }
                }
                state.window.request_redraw();
            },
            #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
            UiAction::CloseWidgetComposer => {
                self.close_widget_composer();
                state.window.request_redraw();
            },
            UiAction::ImportPasswords => self.pick_file(Picked::Passwords),
            UiAction::ImportBookmarks => self.pick_file(Picked::Bookmarks),
            UiAction::ChooseDownloadsFolder => self.pick_folder(Picked::DownloadsFolder),
            UiAction::ChooseProfilePhoto(id) => {
                self.photo_for = Some(id);
                self.pick_file(Picked::ProfilePhoto);
            },
            UiAction::GenerateProfilePhoto(id) => {
                #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
                {
                    self.photo_for = Some(id);
                    macos_sheet::open_profile_photo(&state.window, self.animation_waker.0.clone());
                }
                #[cfg(not(all(target_os = "macos", target_arch = "aarch64")))]
                let _ = id;
            },
            UiAction::ResetDownloadsFolder => {
                self.settings.downloads_folder = None;
                downloads::set_folder(None);
                self.settings.save();
            },
            UiAction::ExportBookmarks => {
                let path =
                    downloads::unique_path(&downloads::downloads_dir(), "heion-bookmarks.html");
                let file = {
                    let browser = state.browser.borrow();
                    let library = state.library.borrow();
                    let root =
                        bookmarks::collect(&browser, &library, l10n::text("common-favourites"));
                    (bookmarks::count(&root), bookmarks::render(&root))
                };
                state.browser.borrow_mut().bookmark_notice = match std::fs::write(&path, file.1) {
                    Ok(()) => l10n::message(
                        "bookmarks-exported",
                        [
                            ("count", file.0.into()),
                            ("path", path.display().to_string().into()),
                        ],
                    ),
                    Err(error) => l10n::message(
                        "bookmarks-export-failed",
                        [
                            ("path", path.display().to_string().into()),
                            ("error", error.to_string().into()),
                        ],
                    ),
                };
                state.window.request_redraw();
            },
            UiAction::OpenHistory => {
                let tab_id = state.browser.borrow_mut().find_or_create_history_tab();
                state.activate_tab(tab_id);
            },
            UiAction::OpenTrouble(trouble, url) => {
                let tab_id = state
                    .browser
                    .borrow_mut()
                    .find_or_create_trouble_tab(trouble, url);
                state.activate_tab(tab_id);
            },
            UiAction::ToggleFavourite => {
                let (url, title) = state
                    .browser
                    .borrow()
                    .active_tab()
                    .map(|tab| (tab.url.clone(), tab.title.clone()))
                    .unwrap_or_default();
                if !url.is_empty() {
                    state.library.borrow_mut().toggle_favourite(&url, &title);
                }
                state.window.request_redraw();
            },
            UiAction::RenameFavourite(url, title) => {
                state.library.borrow_mut().rename_favourite(&url, &title);
                state.browser.borrow_mut().favourite_edit = None;
                state.window.request_redraw();
            },
            UiAction::RemoveFavourite(url) => {
                state.library.borrow_mut().remove_favourite(&url);
                state.window.request_redraw();
            },
            UiAction::ForgetVisit(index) => {
                state.library.borrow_mut().forget(index);
                state.window.request_redraw();
            },
            UiAction::ClearBrowsingData(selection) => {
                selection.clear(state.servo.site_data_manager());
                // Which sites' certificates were looked at is a record of
                // where you went, too.
                site_security::forget_all();
                let mut browser = state.browser.borrow_mut();
                browser.browsing_data_cleared = true;
                browser.site_data = None;
                state.window.request_redraw();
            },
            UiAction::LoadSiteData => {
                let sites = browsing_data::sites(state.servo.site_data_manager());
                state.browser.borrow_mut().site_data = Some(sites);
                state.window.request_redraw();
            },
            UiAction::ClearSite(name) => {
                let manager = state.servo.site_data_manager();
                browsing_data::clear_site(manager, &name);
                state.site_zoom.borrow_mut().forget(&name);
                site_security::forget_all();
                state.browser.borrow_mut().site_data = Some(browsing_data::sites(manager));
                state.window.request_redraw();
            },
            UiAction::ClearHistory => {
                site_security::forget_all();
                let mut library = state.library.borrow_mut();
                library.clear_history();
                library.save();
                self.saved_favicons.clear();
                state.site_zoom.borrow_mut().forget_all();
                state.window.request_redraw();
            },
            UiAction::OpenDownloads => {
                let tab_id = state.browser.borrow_mut().find_or_create_downloads_tab();
                state.activate_tab(tab_id);
            },
            UiAction::OpenUpdates => {
                let tab_id = state.browser.borrow_mut().find_or_create_updates_tab();
                state.activate_tab(tab_id);
            },
            UiAction::OpenTabManager => {
                let tab_id = state.browser.borrow_mut().find_or_create_tab_manager();
                state.activate_tab(tab_id);
            },
            UiAction::SuspendTab(tab_id) => {
                state.suspend_tabs(&[tab_id]);
            },
            UiAction::SuspendIdleTabs => {
                let idle = state.browser.borrow().suspendable_tabs();
                state.suspend_tabs(&idle);
            },
            UiAction::WakeTab(tab_id) => {
                let (front, url) = {
                    let browser = state.browser.borrow();
                    (
                        browser.active_tab,
                        browser
                            .tab(tab_id)
                            .filter(|tab| tab.is_asleep())
                            .map(|tab| tab.url.clone()),
                    )
                };
                if let Some(url) = url {
                    let url = ui::normalize_url(&url, self.settings.search_engine);
                    if let Ok(url) = Url::parse(&url) {
                        state.open_tab(tab_id, url);
                        // Loaded behind the page that asked for it.
                        if let Some(front) = front.filter(|front| *front != tab_id) {
                            state.activate_tab(front);
                        }
                    }
                }
            },
            UiAction::CloseDuplicateTabs => {
                let duplicates = state.browser.borrow().duplicate_tabs();
                for tab_id in duplicates {
                    self.favicons.remove(&tab_id);
                    state.close_tab(tab_id);
                }
            },
            UiAction::SendTabToSpace { tab, workspace } => {
                let mut browser = state.browser.borrow_mut();
                if browser.active_tab != Some(tab) {
                    let end = browser
                        .workspaces
                        .get(workspace)
                        .map_or(0, |space| space.tabs.len());
                    browser.move_tab(tab, workspace, end, None);
                }
                drop(browser);
                state.window.request_redraw();
            },
            UiAction::CheckForUpdates =>
            {
                #[cfg(any(target_os = "macos", target_os = "linux", target_os = "windows"))]
                if let Some(updater) = &self.updater {
                    updater.check();
                }
            },
            UiAction::ConfigureUpdates(preference) => {
                #[cfg(any(target_os = "macos", target_os = "linux", target_os = "windows"))]
                if let Some(updater) = &self.updater {
                    updater.configure(preference);
                    if matches!(preference, updates::Preference::RemindTomorrow) {
                        state.toasts.borrow_mut().clear_update();
                    }
                }
                #[cfg(not(any(target_os = "macos", target_os = "linux", target_os = "windows")))]
                let _ = preference;
            },
            UiAction::InstallUpdate =>
            {
                #[cfg(any(target_os = "linux", target_os = "windows"))]
                if let Some(updater) = &self.updater {
                    updater.install_now();
                }
            },
            UiAction::RestartToUpdate => {
                #[cfg(any(target_os = "linux", target_os = "windows"))]
                if let Some((target, arguments)) = self
                    .updater
                    .as_ref()
                    .and_then(updates::Updater::relaunch_target)
                {
                    reset::relaunch_with(&target, &arguments);
                    state.quit_requested.set(true);
                    state.window.request_redraw();
                }
            },
            UiAction::CancelDownload(id) => {
                self.downloads.cancel(id);
                state.window.request_redraw();
            },
            UiAction::RemoveDownload(id) => {
                self.downloads.remove(id);
                state.window.request_redraw();
            },
            UiAction::RevealDownload(id) => {
                if let Some(item) = self
                    .downloads
                    .list(state.active_space_is_private())
                    .items
                    .iter()
                    .find(|item| item.id == id)
                {
                    downloads::reveal(&item.path);
                }
            },
            UiAction::OpenDownload(id) => {
                if let Some(item) = self
                    .downloads
                    .list(state.active_space_is_private())
                    .items
                    .iter()
                    .find(|item| item.id == id)
                {
                    downloads::open_file(&item.path);
                }
            },
            UiAction::ResetLayout => {
                let settings = &mut self.settings;
                settings.reset_sidebar_sections();
                settings.sidebar_width = ui::SIDEBAR_DEFAULT_WIDTH;
                settings.save();
                // egui remembers the panel's width itself, and would otherwise
                // keep the old one until the next launch.
                ui::reset_sidebar_width(&self.egui_glow.egui_ctx);
                state.window.request_redraw();
            },
            UiAction::RestartDownload(id) => {
                #[cfg(not(feature = "engine-downloads"))]
                let _ = id;
                #[cfg(feature = "engine-downloads")]
                if let Some(item) = self
                    .downloads
                    .list(state.active_space_is_private())
                    .items
                    .iter()
                    .find(|item| item.id == id)
                    && item.can_retry
                    && item.state != downloads::DownloadState::Running
                    && let Ok(url) = Url::parse(&item.url)
                {
                    let request = servo::UrlRequest::new(url).download(item.filename.clone());
                    let source = state
                        .browser
                        .borrow()
                        .workspaces
                        .iter()
                        .flat_map(|workspace| &workspace.tabs)
                        .filter_map(|tab| tab.webview.as_ref())
                        .find(|view| Some(view.id()) == item.source)
                        .cloned();
                    if let Some(view) = source {
                        view.load_request(request);
                    } else {
                        let tab_id = {
                            let mut browser = state.browser.borrow_mut();
                            let workspace = browser.active_workspace;
                            browser.add_tab(workspace, item.url.as_str())
                        };
                        state.open_tab_request(tab_id, request);
                    }
                    state.window.request_redraw();
                }
            },
            UiAction::ClearDownloads => {
                self.downloads
                    .clear_finished(state.active_space_is_private());
                state.window.request_redraw();
            },
            UiAction::CustomizeChrome => {
                self.apply_action(UiAction::OpenSetting("layout-customize"));
            },
            #[cfg(target_os = "macos")]
            UiAction::OpenSystemAppearance => vibrancy::open_appearance_settings(),
            UiAction::OpenSettings
            | UiAction::OpenSettingsSection(_)
            | UiAction::OpenSetting(_) => {
                let target = match action {
                    UiAction::OpenSetting(key) => {
                        ui::setting_destination(key).map(|section| (section, Some(key)))
                    },
                    UiAction::OpenSettingsSection(section) => Some((section, None)),
                    _ => None,
                };
                let tab_id = {
                    let mut browser = state.browser.borrow_mut();
                    let id = browser.find_or_create_settings_tab();
                    if let Some((section, key)) = target
                        && let Some(tab) = browser.tab_mut(id)
                    {
                        tab.edit_settings_navigation(|nav| nav.open(section, key));
                    }
                    id
                };
                state.activate_tab(tab_id);
                state.window.request_redraw();
            },
            UiAction::DismissNotification(id) => {
                state.toasts.borrow_mut().dismiss(id);
                state.window.request_redraw();
            },
            UiAction::ShowNotifiedTab(tab) => state.show_notified_tab(tab),
            UiAction::ToggleNotifications => {
                state.toasts.borrow_mut().toggle();
                state.window.request_redraw();
            },
            UiAction::ClearNotifications => {
                state.toasts.borrow_mut().clear();
                state.window.request_redraw();
            },
            UiAction::FillSavedLogin => state.fill_saved_login(),
            UiAction::FindInPage => {
                self.open_find();
                state.window.request_redraw();
            },
            UiAction::OpenDownloadsFolder => {
                // On a thread of its own: `open` is waited for, so its
                // failure can be reported.
                let folder = crate::downloads::downloads_dir();
                std::thread::spawn(move || crate::downloads::open_folder(&folder));
            },
            UiAction::Zoom(step) => {
                if let Some(webview) = state.active_webview() {
                    state.zoom_page(&webview, step);
                    state.window.request_redraw();
                }
            },
            UiAction::SetZoom(level) => {
                if let Some(webview) = state.active_webview() {
                    state.set_zoom(&webview, level);
                    state.window.request_redraw();
                }
            },
            UiAction::DragDownloadOut(id) => {
                #[cfg(target_os = "macos")]
                if let Some(item) = self
                    .downloads
                    .list(state.active_space_is_private())
                    .items
                    .iter()
                    .find(|item| item.id == id && item.state == downloads::DownloadState::Complete)
                    && crate::macos_drag::drag_file(&state.window, &item.path)
                {
                    // AppKit keeps the mouse for the rest of the drag, so egui
                    // never hears the button come up. Tell it, or it would
                    // think the row is still being dragged.
                    let at = self
                        .egui_glow
                        .egui_ctx
                        .input(|input| input.pointer.latest_pos())
                        .unwrap_or_default();
                    let events = &mut self.egui_glow.egui_winit.egui_input_mut().events;
                    events.push(egui::Event::PointerButton {
                        pos: at,
                        button: egui::PointerButton::Primary,
                        pressed: false,
                        modifiers: egui::Modifiers::NONE,
                    });
                    events.push(egui::Event::PointerGone);
                }
                #[cfg(not(target_os = "macos"))]
                let _ = id;
            },
            UiAction::LookUpCertificate { host, port } => {
                let ctx = self.egui_glow.egui_ctx.clone();
                crate::site_security::look_up(host, port, move || ctx.request_repaint());
            },
            UiAction::CloseTab(tab_id) => {
                self.favicons.remove(&tab_id);
                state.close_tab(tab_id);
            },
            UiAction::ReopenClosedTab => {
                let reopened = state.browser.borrow_mut().reopen_closed_tab();
                if let Some((tab_id, url)) = reopened {
                    match Url::parse(&url) {
                        Ok(url) => state.open_tab(tab_id, url),
                        Err(_) => state.activate_tab(tab_id),
                    }
                }
            },
            UiAction::StopCapture(tab_id) => {
                // Release the browser borrow before Servo reports the change.
                #[cfg(servo_capture)]
                {
                    let view = state
                        .browser
                        .borrow()
                        .tab(tab_id)
                        .and_then(|tab| tab.webview.clone());
                    if let Some(view) = view {
                        view.stop_capture();
                    }
                }
                #[cfg(not(servo_capture))]
                let _ = tab_id;
            },
            UiAction::SetTabSound(tab_id, sound) => {
                let live = state.browser.borrow_mut().set_tab_sound(tab_id, sound);
                #[cfg(servo_tab_volume)]
                if let Some(webview) = live {
                    webview.set_volume(sound.gain());
                }
                #[cfg(not(servo_tab_volume))]
                let _ = live;
                state.window.request_redraw();
            },
            UiAction::TogglePin(tab_id) => {
                let mut browser = state.browser.borrow_mut();
                if let Some(tab) = browser
                    .tab_mut(tab_id)
                    .filter(|tab| tab.kind == TabKind::Web)
                {
                    tab.pinned = !tab.pinned;
                    tab.pin_anchor = tab.pinned.then(|| library::Favourite {
                        url: tab.url.clone(),
                        title: tab.title.clone(),
                    });
                    browser.mark_session_dirty();
                }
                state.window.request_redraw();
            },
            UiAction::MoveTab {
                tab,
                workspace,
                index,
                folder,
            } => {
                let moved = state
                    .browser
                    .borrow_mut()
                    .move_tab(tab, workspace, index, folder);
                if moved {
                    self.apply_action(UiAction::SelectTab(tab));
                }
            },
            UiAction::GroupTabs { onto, dragged } => {
                let grouped = {
                    let mut browser = state.browser.borrow_mut();
                    let grouped = browser.group_tabs(onto, dragged);
                    if let Some((folder, true)) = grouped {
                        ui::animate_folder_creation(&self.egui_glow.egui_ctx, folder);
                        browser.workspace_edit = None;
                        browser.folder_edit =
                            Some((folder, l10n::text("sidebar-new-folder").to_owned()));
                    }
                    grouped.is_some()
                };
                if grouped {
                    self.apply_action(UiAction::SelectTab(dragged));
                    state.window.request_redraw();
                }
            },
            UiAction::NewFolder(tab) => {
                let mut browser = state.browser.borrow_mut();
                let workspace = browser.active_workspace;
                let tabs = &browser.workspaces[workspace].tabs;
                if tab.is_some_and(|id| tabs.iter().all(|tab| tab.id != id)) {
                    return;
                }
                let index = tabs.len();
                let name = l10n::text("sidebar-new-folder").to_owned();
                let folder = browser.add_folder(workspace, name.clone());
                ui::animate_folder_creation(&self.egui_glow.egui_ctx, folder);
                if let Some(tab) = tab {
                    browser.move_tab(tab, workspace, index, Some(folder));
                }
                browser.workspace_edit = None;
                browser.folder_edit = Some((folder, name));
                state.window.request_redraw();
            },
            UiAction::RenameFolder(id, name) => {
                let mut browser = state.browser.borrow_mut();
                let name = name.trim();
                if !name.is_empty()
                    && let Some(folder) = browser.folder_mut(id)
                {
                    folder.name = name.to_owned();
                    browser.mark_session_dirty();
                    state.window.request_redraw();
                }
            },
            UiAction::ToggleFolder(id) => {
                let mut browser = state.browser.borrow_mut();
                if let Some(folder) = browser.folder_mut(id) {
                    folder.collapsed = !folder.collapsed;
                    browser.mark_session_dirty();
                    state.window.request_redraw();
                }
            },
            UiAction::RemoveFolder(id) => {
                let mut browser = state.browser.borrow_mut();
                if browser.remove_folder(id) {
                    browser.mark_session_dirty();
                    state.window.request_redraw();
                }
            },
            UiAction::RenameWorkspace(index, name) => {
                let mut browser = state.browser.borrow_mut();
                if let Some(workspace) = browser.workspaces.get_mut(index) {
                    let name = name.trim();
                    if !name.is_empty() {
                        workspace.name = name.to_owned();
                    }
                }
                browser.mark_session_dirty();
                state.window.request_redraw();
            },
            UiAction::RestoreDefaultSettings => {
                let language = self.settings.language.clone();
                self.settings = settings::defaults();
                self.apply_action(UiAction::ResetLayout);
                self.apply_action(UiAction::SettingsChanged);
                if self.settings.language != language {
                    self.apply_action(UiAction::ChangeLanguage);
                }
            },
            UiAction::EraseEverything => {
                if reset::schedule() {
                    reset::relaunch();
                    state.quit_requested.set(true);
                    state.window.request_redraw();
                }
            },
            UiAction::SwitchProfile(id) => {
                let mut registry = profiles::load();
                if id != profiles::active() && registry.get(&id).is_some() {
                    registry.active = id;
                    if profiles::save(&registry) {
                        reset::relaunch();
                        state.quit_requested.set(true);
                        state.window.request_redraw();
                    }
                }
            },
            UiAction::ToggleQuiet => self.toggle_quiet(),
            UiAction::ToggleSplit => {
                if state.browser.borrow().split_beside().is_some() {
                    state.end_split();
                } else {
                    let candidate = state.browser.borrow().split_candidate();
                    if !candidate.is_some_and(|other| state.start_split(other)) {
                        state.toasts.borrow_mut().raise(
                            crate::l10n::text("split-needs-two-pages").to_owned(),
                            String::new(),
                            "heion-split".to_owned(),
                            false,
                            std::time::Instant::now(),
                        );
                        state.window.request_redraw();
                    }
                }
            },
            UiAction::SplitWith(other) => {
                state.start_split(other);
            },
            UiAction::EndSplit => state.end_split(),
            UiAction::Share(tab, anchor) => {
                let url = {
                    let browser = state.browser.borrow();
                    tab.or(browser.active_tab)
                        .and_then(|tab| browser.tab(tab))
                        .and_then(|tab| Url::parse(&tab.url).ok())
                        .filter(|url| matches!(url.scheme(), "http" | "https" | "file"))
                };
                let Some(url) = url else {
                    return;
                };
                #[cfg(target_os = "macos")]
                {
                    let zoom = f64::from(self.egui_glow.egui_ctx.zoom_factor());
                    let anchor = [
                        f64::from(anchor.min.x) * zoom,
                        f64::from(anchor.min.y) * zoom,
                        f64::from(anchor.width()) * zoom,
                        f64::from(anchor.height()) * zoom,
                    ];
                    if crate::macos_share::share(&state.window, &url, anchor) {
                        return;
                    }
                }
                let _ = anchor;
                self.egui_glow.egui_ctx.copy_text(url.to_string());
                state.toasts.borrow_mut().raise(
                    crate::l10n::text("share-link-copied").to_owned(),
                    String::new(),
                    "heion-share".to_owned(),
                    false,
                    std::time::Instant::now(),
                );
                state.window.request_redraw();
            },
            UiAction::SwapSplit => {
                state.browser.borrow_mut().swap_split();
                state.window.request_redraw();
            },
            UiAction::StackSplit(stacked) => {
                state.browser.borrow_mut().split_layout.stacked = stacked;
                state.window.request_redraw();
            },
            UiAction::AnswerDevtools(allow) => state.devtools.answer(allow),
            UiAction::Relaunch => {
                reset::relaunch();
                state.quit_requested.set(true);
                state.window.request_redraw();
            },
            UiAction::SaveProfiles(registry) => {
                state.profiles.borrow_mut().replace(registry);
            },
            UiAction::EraseProfile(id) => profiles::erase(&id),
            UiAction::RemoveProfilePhoto(id) => {
                profiles::remove_photo(&id);
                state.profiles.borrow_mut().refresh();
            },
            UiAction::SetSpaceColour(index, colour) => {
                if state.browser.borrow_mut().set_space_colour(index, colour) {
                    state.window.request_redraw();
                }
            },
            UiAction::NewWorkspace => {
                let index = {
                    let mut browser = state.browser.borrow_mut();
                    let name = l10n::message(
                        "sidebar-new-space-name",
                        [("number", (browser.workspaces.len() + 1).into())],
                    );
                    let index = browser.add_workspace(&name);
                    browser.workspace_edit = Some((index, name));
                    browser.workspace_is_new = true;
                    index
                };
                self.apply_action(UiAction::SelectWorkspace(index));
            },
            UiAction::NewPrivateWorkspace => {
                let index = state
                    .browser
                    .borrow_mut()
                    .add_private_workspace(l10n::text("space-private-name"));
                self.apply_action(UiAction::SelectWorkspace(index));
            },
            UiAction::ClosePrivateSpace(index) => {
                state.close_private_space(index);
                if !state.browser.borrow().has_private_space() {
                    self.downloads.forget_private();
                }
            },
            UiAction::RemoveWorkspace(index) => {
                let selection = {
                    let mut browser = state.browser.borrow_mut();
                    browser
                        .remove_workspace(index)
                        .then_some(browser.active_workspace)
                };
                if let Some(index) = selection {
                    self.apply_action(UiAction::SelectWorkspace(index));
                }
            },
            UiAction::SelectWorkspace(index) => self.select_workspace(index, None),
            UiAction::CycleWorkspace { forward } => {
                let target = state.browser.borrow().adjacent_workspace(forward);
                if let Some(target) = target {
                    self.select_workspace(target, Some(forward));
                }
            },
            UiAction::DragWindow => {
                #[cfg(target_os = "windows")]
                window_drag::move_window(&state.window, (0, 0));
                #[cfg(not(target_os = "windows"))]
                let _ = state.window.drag_window();
            },
            #[cfg(not(target_os = "macos"))]
            UiAction::ToggleMaximize => {
                state.window.set_maximized(!state.window.is_maximized());
            },
            #[cfg(not(target_os = "macos"))]
            UiAction::WindowMenu(point) => {
                let scale = self.egui_glow.egui_ctx.pixels_per_point();
                state.window.show_window_menu(PhysicalPosition::new(
                    f64::from(point.x * scale),
                    f64::from(point.y * scale),
                ));
            },
            UiAction::PersistSettings => {
                self.settings.save();
            },
            UiAction::ChangeLanguage => {
                l10n::select(&self.settings.language);
                state.browser.borrow_mut().refresh_internal_titles();
                self.settings.save();
                self.state.window.request_redraw();
            },
            UiAction::SettingsChanged => {
                self.settings.save();
                // Only redo the parts whose input actually changed — see the
                // note on `applied_theme`.
                let window_theme_changed = self.settings.theme != self.applied_theme.0;
                if window_theme_changed {
                    sync_window_theme(&state.window, self.settings.theme);
                    if self.settings.theme == theme::ThemeMode::Auto {
                        self.system_dark = system_is_dark(&state.window);
                    }
                }
                let look = (
                    self.settings.theme,
                    self.accent(),
                    self.system_dark,
                    self.settings.appearance.translucency,
                );
                if look != self.applied_theme {
                    self.applied_theme = look;
                    self.start_theme_fade();
                }
                // Everything else about the arrangement: egui's own widgets
                // take their metrics and their animation time from the
                // material, so they have to be restyled when it moves. No
                // crossfade and no platform call — this runs on every frame of
                // a slider drag, which is exactly what makes the specimen
                // follow the handle.
                if self.settings.appearance != self.applied_appearance {
                    self.applied_appearance = self.settings.appearance;
                    let palette = self.palette();
                    theme::apply(&self.egui_glow.egui_ctx, &palette);
                    self.state.window.request_redraw();
                }
                state.window.request_redraw();
            },
        }
    }

    pub(super) fn select_workspace(&mut self, index: usize, forward: Option<bool>) {
        let state = self.state.clone();
        let (tab, previous) = {
            let mut browser = state.browser.borrow_mut();
            if index >= browser.workspaces.len() {
                return;
            }
            let previous = browser.active_workspace;
            let tab = browser
                .tab_for_workspace(index)
                .unwrap_or_else(|| browser.add_heion_page(index));
            (tab, previous)
        };
        if index != previous {
            ui::animate_workspace_switch(
                &self.egui_glow.egui_ctx,
                forward.unwrap_or(index > previous),
            );
        }
        self.apply_action(UiAction::SelectTab(tab));
    }

    /// Run a bound swipe. Dispatched from the event handler rather than from a
    /// frame, so unlike every other caller of these actions it has to ask for
    /// the repaint itself.
    pub(super) fn apply_gesture(&mut self, action: gestures::GestureAction) {
        use gestures::GestureAction as Action;
        let state = self.state.clone();
        match action {
            Action::None => return,
            Action::Back => self.apply_action(ui::UiAction::Back),
            Action::Forward => self.apply_action(ui::UiAction::Forward),
            Action::ToggleSidebar => self.apply_action(ui::UiAction::ToggleSidebar),
            Action::NewTab => {
                let workspace = state.browser.borrow().active_workspace;
                self.apply_action(ui::UiAction::NewTab { workspace });
            },
            Action::NextWorkspace | Action::PreviousWorkspace => {
                self.apply_action(UiAction::CycleWorkspace {
                    forward: matches!(action, Action::NextWorkspace),
                });
            },
            Action::Reload => self.apply_action(UiAction::Reload),
        }
        state.window.request_redraw();
    }
}

/// Pin the bookmarks in the file at `path`, and say what happened.
pub(super) fn import_bookmarks(state: &app::AppState, path: &std::path::Path) -> String {
    use std::io::Read;

    /// Far past any real bookmarks file; a larger one is something else.
    const LIMIT: u64 = 64 * 1024 * 1024;
    let described = path.display().to_string();
    let mut bytes = Vec::new();
    if let Err(error) =
        std::fs::File::open(path).and_then(|file| file.take(LIMIT + 1).read_to_end(&mut bytes))
    {
        return l10n::message(
            "bookmarks-import-failed",
            [
                ("path", described.into()),
                ("error", error.to_string().into()),
            ],
        );
    }
    let root = bookmarks::parse(&String::from_utf8_lossy(&bytes));
    if bytes.len() as u64 > LIMIT || bookmarks::count(&root) == 0 {
        return l10n::text("bookmarks-import-empty").to_owned();
    }
    let outcome = bookmarks::import(
        &mut state.browser.borrow_mut(),
        &mut state.library.borrow_mut(),
        &root,
        &bookmarks::Names {
            untitled: l10n::text("bookmarks-untitled-folder"),
            loose: l10n::text("bookmarks-loose-folder"),
        },
    );
    let mut notice = l10n::message("bookmarks-imported", [("count", outcome.added.into())]);
    if outcome.skipped > 0 {
        notice.push(' ');
        notice.push_str(&l10n::message(
            "bookmarks-skipped",
            [("count", outcome.skipped.into())],
        ));
    }
    notice
}

/// What a file is being chosen for.
#[derive(Clone, Copy, Debug)]
pub(super) enum Picked {
    Wallpaper {
        /// The picture it takes the place of.
        replacing: Option<u64>,
    },
    ProfilePhoto,
    Passwords,
    PasswordExport,
    Bookmarks,
    DownloadsFolder,
    ExtensionFolder,
}

#[cfg(test)]
mod settings_routing {
    use super::*;
    #[test]
    fn settings_routes_never_open_managers_or_execute_a_change() {
        let open = |path| internal_action(&Url::parse(&format!("heion://{path}")).unwrap(), 2);
        assert!(matches!(
            open("settings/history"),
            UiAction::OpenSetting("chrome-clear-all-history")
        ));
        assert!(matches!(
            open("settings/downloads"),
            UiAction::OpenSetting("settings-saving-files")
        ));
        assert!(matches!(
            open("settings/newtab"),
            UiAction::OpenSettingsSection(crate::state::SettingsSection::NewTab)
        ));
        assert!(matches!(
            open("settings/unknown?downloads#history"),
            UiAction::OpenSettings
        ));
        assert!(matches!(
            open("settings/privacy?history"),
            UiAction::OpenSettingsSection(crate::state::SettingsSection::Privacy)
        ));
        assert!(matches!(open("history"), UiAction::OpenHistory));
        assert!(matches!(open("downloads"), UiAction::OpenDownloads));
        assert!(matches!(open("newtab"), UiAction::NewTab { workspace: 2 }));
    }
}
