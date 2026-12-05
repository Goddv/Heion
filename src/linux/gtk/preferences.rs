//! Settings, as an `AdwPreferencesDialog`.
//!
//! Each row writes one field and sends the whole settings back through
//! `Command::SetPrefs`, which saves them and tells the window to redraw.
//! Nothing macOS-specific is here: no Liquid Glass, translucency, Sparkle or
//! Keychain. Light and dark follow GNOME unless chosen, and the accent is the
//! desktop's.

use std::rc::Rc;

use adw::prelude::*;
use gtk4 as gtk;
use libadwaita as adw;

use super::Ui;
use crate::l10n::text as tr;
use crate::linux::model::Command;
use crate::linux::prefs::{Layout, NewTabPage, Prefs, SearchEngine};
use crate::theme::ThemeMode;

pub(super) fn present(ui: &Rc<Ui>) {
    let dialog = adw::PreferencesDialog::new();
    dialog.set_search_enabled(true);
    dialog.add(&general(ui));
    dialog.add(&appearance(ui));
    dialog.add(&privacy(ui));
    dialog.present(Some(ui.window()));
}

/// Change one field and send the settings back.
fn edit(ui: &Rc<Ui>, change: impl FnOnce(&mut Prefs)) {
    let mut prefs = ui.browser.borrow().prefs.clone();
    change(&mut prefs);
    ui.dispatch(Command::SetPrefs {
        prefs: Box::new(prefs),
    });
}

fn prefs(ui: &Ui) -> Prefs {
    ui.browser.borrow().prefs.clone()
}

fn switch(
    ui: &Rc<Ui>,
    title: &str,
    subtitle: Option<&str>,
    on: bool,
    set: fn(&mut Prefs, bool),
) -> adw::SwitchRow {
    let row = adw::SwitchRow::builder().title(title).active(on).build();
    if let Some(subtitle) = subtitle {
        row.set_subtitle(subtitle);
    }
    let weak = Rc::downgrade(ui);
    row.connect_active_notify(move |row| {
        if let Some(ui) = weak.upgrade() {
            let on = row.is_active();
            edit(&ui, |prefs| set(prefs, on));
        }
    });
    row
}

fn combo(
    ui: &Rc<Ui>,
    title: &str,
    options: &[&str],
    selected: usize,
    set: impl Fn(&mut Prefs, usize) + 'static,
) -> adw::ComboRow {
    let row = adw::ComboRow::builder()
        .title(title)
        .model(&gtk::StringList::new(options))
        .selected(selected as u32)
        .build();
    let weak = Rc::downgrade(ui);
    row.connect_selected_notify(move |row| {
        if let Some(ui) = weak.upgrade() {
            let index = row.selected() as usize;
            edit(&ui, |prefs| set(prefs, index));
        }
    });
    row
}

fn general(ui: &Rc<Ui>) -> adw::PreferencesPage {
    let current = prefs(ui);
    let page = adw::PreferencesPage::builder()
        .title(tr("common-general"))
        .icon_name("preferences-system-symbolic")
        .build();

    let startup = adw::PreferencesGroup::builder()
        .title(tr("settings-startup"))
        .build();
    let homepage = adw::EntryRow::builder()
        .title(tr("settings-homepage"))
        .text(&current.homepage)
        .show_apply_button(true)
        .input_purpose(gtk::InputPurpose::Url)
        .build();
    let weak = Rc::downgrade(ui);
    homepage.connect_apply(move |row| {
        if let Some(ui) = weak.upgrade() {
            let text = row.text().trim().to_owned();
            edit(&ui, |prefs| prefs.homepage = text);
        }
    });
    startup.add(&homepage);
    startup.add(&switch(
        ui,
        "Reopen tabs from last time",
        None,
        current.restore_session,
        |prefs, on| prefs.restore_session = on,
    ));
    page.add(&startup);

    let new_tabs = adw::PreferencesGroup::builder()
        .title(tr("settings-new-tabs"))
        .build();
    new_tabs.add(&combo(
        ui,
        tr("settings-open-with"),
        &[tr("settings-heion-page"), tr("settings-homepage")],
        usize::from(current.new_tab_page == NewTabPage::Homepage),
        |prefs, index| {
            prefs.new_tab_page = if index == 1 {
                NewTabPage::Homepage
            } else {
                NewTabPage::HeionPage
            };
        },
    ));
    page.add(&new_tabs);

    let search = adw::PreferencesGroup::builder()
        .title(tr("common-search"))
        .build();
    let engines: Vec<&str> = SearchEngine::ALL
        .iter()
        .map(|engine| engine.label())
        .collect();
    search.add(&combo(
        ui,
        tr("settings-search-engine"),
        &engines,
        SearchEngine::ALL
            .iter()
            .position(|e| *e == current.search_engine)
            .unwrap_or(0),
        |prefs, index| {
            prefs.search_engine = SearchEngine::ALL[index.min(SearchEngine::ALL.len() - 1)]
        },
    ));
    page.add(&search);

    let pages = adw::PreferencesGroup::builder().title("Pages").build();
    let zoom = adw::SpinRow::with_range(30.0, 300.0, 10.0);
    zoom.set_title("Default zoom");
    zoom.set_subtitle("Percent, for tabs opened from now on");
    zoom.set_value((current.default_zoom * 100.0).round());
    let weak = Rc::downgrade(ui);
    zoom.connect_value_notify(move |row| {
        if let Some(ui) = weak.upgrade() {
            let factor = row.value() / 100.0;
            edit(&ui, |prefs| prefs.default_zoom = factor);
        }
    });
    pages.add(&zoom);
    page.add(&pages);

    let language = adw::PreferencesGroup::builder()
        .title("Language")
        .description("Takes effect the next time Heion opens.")
        .build();
    let languages = crate::l10n::languages();
    let mut labels: Vec<&str> = vec!["System"];
    labels.extend(languages.iter().map(|(_, name)| *name));
    let selected = languages
        .iter()
        .position(|(code, _)| *code == current.language)
        .map_or(0, |index| index + 1);
    let codes: Vec<String> = languages
        .iter()
        .map(|(code, _)| (*code).to_owned())
        .collect();
    language.add(&combo(
        ui,
        "Language",
        &labels,
        selected,
        move |prefs, index| {
            prefs.language = index
                .checked_sub(1)
                .and_then(|i| codes.get(i))
                .cloned()
                .unwrap_or_default();
        },
    ));
    page.add(&language);
    page
}

fn appearance(ui: &Rc<Ui>) -> adw::PreferencesPage {
    let current = prefs(ui);
    let page = adw::PreferencesPage::builder()
        .title(tr("common-appearance"))
        .icon_name("applications-graphics-symbolic")
        .build();

    let style = adw::PreferencesGroup::builder()
        .title(tr("common-theme"))
        .description(
            "Heion follows the system style and accent colour unless you choose otherwise.",
        )
        .build();
    let modes = [ThemeMode::Auto, ThemeMode::Light, ThemeMode::Dark];
    style.add(&combo(
        ui,
        "Style",
        &["Follow System", "Light", "Dark"],
        modes.iter().position(|m| *m == current.theme).unwrap_or(0),
        move |prefs, index| prefs.theme = modes[index.min(2)],
    ));
    page.add(&style);

    let sidebar = adw::PreferencesGroup::builder()
        .title(tr("common-sidebar"))
        .build();
    sidebar.add(&switch(
        ui,
        "Show the sidebar at launch",
        Some("Off opens on the page alone, as Full Page. Ctrl+S shows it."),
        current.layout == Layout::Sidebar,
        |prefs, on| {
            prefs.layout = if on {
                Layout::Sidebar
            } else {
                Layout::FullPage
            }
        },
    ));
    sidebar.add(&switch(
        ui,
        tr("settings-compact-rows"),
        None,
        current.compact_sidebar,
        |p, on| p.compact_sidebar = on,
    ));
    sidebar.add(&switch(
        ui,
        tr("settings-always-show-tab-close-buttons"),
        None,
        current.always_show_tab_close,
        |p, on| p.always_show_tab_close = on,
    ));
    sidebar.add(&switch(
        ui,
        tr("settings-show-workspace-tab-counts"),
        None,
        current.show_tab_counts,
        |p, on| p.show_tab_counts = on,
    ));
    let width = adw::SpinRow::with_range(200.0, 480.0, 10.0);
    width.set_title("Sidebar width");
    width.set_value(f64::from(current.sidebar_width));
    let weak = Rc::downgrade(ui);
    width.connect_value_notify(move |row| {
        if let Some(ui) = weak.upgrade() {
            let value = row.value() as f32;
            edit(&ui, |prefs| prefs.sidebar_width = value);
        }
    });
    sidebar.add(&width);
    page.add(&sidebar);

    let toolbar = adw::PreferencesGroup::builder()
        .title(tr("settings-toolbar"))
        .build();
    toolbar.add(&switch(
        ui,
        tr("settings-show-forward-button"),
        None,
        current.show_forward_button,
        |p, on| p.show_forward_button = on,
    ));
    toolbar.add(&switch(
        ui,
        tr("settings-show-reload-button"),
        None,
        current.show_reload_button,
        |p, on| p.show_reload_button = on,
    ));
    page.add(&toolbar);
    page
}

fn privacy(ui: &Rc<Ui>) -> adw::PreferencesPage {
    let page = adw::PreferencesPage::builder()
        .title("Privacy")
        .icon_name("security-medium-symbolic")
        .build();
    let history = adw::PreferencesGroup::builder()
        .title(tr("common-history"))
        .description("History and favourites are kept in this profile only, on this computer.")
        .build();
    let clear = gtk::Button::builder()
        .label("Clear History…")
        .valign(gtk::Align::Center)
        .build();
    clear.add_css_class("destructive-action");
    let weak = Rc::downgrade(ui);
    clear.connect_clicked(move |button| {
        let Some(ui) = weak.upgrade() else { return };
        let alert = adw::AlertDialog::new(
            Some("Clear all history?"),
            Some("Every visited page is forgotten. Tabs, favourites and Spaces are kept."),
        );
        alert.add_response("cancel", tr("common-cancel"));
        alert.add_response("clear", "Clear History");
        alert.set_response_appearance("clear", adw::ResponseAppearance::Destructive);
        alert.set_close_response("cancel");
        let weak = Rc::downgrade(&ui);
        alert.connect_response(Some("clear"), move |_, _| {
            if let Some(ui) = weak.upgrade() {
                ui.dispatch(Command::ClearHistory);
            }
        });
        alert.present(Some(button));
    });
    let row = adw::ActionRow::builder()
        .title("Browsing history")
        .subtitle(format!(
            "{} visits",
            ui.browser.borrow().library.history.len()
        ))
        .build();
    row.add_suffix(&clear);
    history.add(&row);
    page.add(&history);

    let profile = adw::PreferencesGroup::builder()
        .title("Profile")
        .description("Each profile keeps its own Spaces, history, settings, cookies and site data.")
        .build();
    let registry = crate::profiles::load();
    let active = crate::profiles::active();
    let name = registry
        .get(active)
        .map(|p| p.label())
        .unwrap_or_else(|| active.to_owned());
    let folder = crate::profiles::active_data_dir()
        .map(|d| d.display().to_string())
        .unwrap_or_default();
    profile.add(
        &adw::ActionRow::builder()
            .title(name)
            .subtitle(folder)
            .subtitle_selectable(true)
            .build(),
    );
    page.add(&profile);
    page
}
