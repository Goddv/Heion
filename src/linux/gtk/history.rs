//! History, as a dialog with a search field: grouped by day the way the egui
//! chrome's history page is, newest first. Activating a row opens it in the
//! selected tab; the button beside it forgets that visit.

use std::rc::Rc;

use adw::prelude::*;
use gtk4 as gtk;
use libadwaita as adw;

use super::Ui;
use crate::l10n::text as tr;
use crate::linux::model::Command;

/// Rows drawn at most, so a year of history opens instantly.
const LIMIT: usize = 500;

pub(super) fn present(ui: &Rc<Ui>) {
    let search = gtk::SearchEntry::builder()
        .placeholder_text(tr("common-search-hint"))
        .hexpand(true)
        .build();
    let list = gtk::Box::new(gtk::Orientation::Vertical, 18);
    list.set_margin_start(12);
    list.set_margin_end(12);
    list.set_margin_top(12);
    list.set_margin_bottom(12);
    let scroll = gtk::ScrolledWindow::builder()
        .hscrollbar_policy(gtk::PolicyType::Never)
        .vexpand(true)
        .child(&adw::Clamp::builder().maximum_size(640).child(&list).build())
        .build();
    let header = adw::HeaderBar::builder()
        .title_widget(&adw::WindowTitle::new(tr("common-history"), ""))
        .build();
    let toolbar = adw::ToolbarView::new();
    toolbar.add_top_bar(&header);
    let search_bar = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    search_bar.set_margin_start(12);
    search_bar.set_margin_end(12);
    search_bar.set_margin_bottom(6);
    search_bar.append(&search);
    toolbar.add_top_bar(&search_bar);
    toolbar.set_content(Some(&scroll));

    let dialog = adw::Dialog::builder()
        .title(tr("common-history"))
        .content_width(560)
        .content_height(640)
        .child(&toolbar)
        .build();

    let fill = {
        let weak = Rc::downgrade(ui);
        let list = list.clone();
        let dialog = dialog.clone();
        Rc::new(move |query: &str| {
            let Some(ui) = weak.upgrade() else { return };
            while let Some(child) = list.first_child() {
                list.remove(&child);
            }
            let now = jiff::Timestamp::now().as_second();
            let browser = ui.browser.borrow();
            let groups = browser.library.browse(query, now);
            if groups.is_empty() {
                let empty = adw::StatusPage::builder()
                    .icon_name("document-open-recent-symbolic")
                    .title(if query.is_empty() {
                        "No history yet"
                    } else {
                        "Nothing found"
                    })
                    .build();
                list.append(&empty);
                return;
            }
            let mut drawn = 0;
            for (bucket, visits) in groups {
                if drawn >= LIMIT {
                    break;
                }
                let group = adw::PreferencesGroup::builder()
                    .title(bucket.label())
                    .build();
                for (_, visit) in visits {
                    if drawn >= LIMIT {
                        break;
                    }
                    drawn += 1;
                    let title = if visit.title.trim().is_empty() {
                        &visit.url
                    } else {
                        &visit.title
                    };
                    let time = visit.local_time();
                    let row = adw::ActionRow::builder()
                        .title(glib_escape(title))
                        .subtitle(glib_escape(&format!(
                            "{:02}:{:02} · {}",
                            time.hour(),
                            time.minute(),
                            visit.url
                        )))
                        .activatable(true)
                        .build();
                    let url = visit.url.clone();
                    let weak = Rc::downgrade(&ui);
                    let dialog = dialog.clone();
                    row.connect_activated(move |_| {
                        if let Some(ui) = weak.upgrade() {
                            ui.dispatch(Command::Navigate {
                                tab: None,
                                input: url.clone(),
                            });
                            dialog.close();
                        }
                    });
                    let forget = gtk::Button::builder()
                        .icon_name("user-trash-symbolic")
                        .tooltip_text(tr("common-remove"))
                        .valign(gtk::Align::Center)
                        .build();
                    forget.add_css_class("flat");
                    let weak = Rc::downgrade(&ui);
                    let gone = row.clone();
                    let (url, at) = (visit.url.clone(), visit.at);
                    forget.connect_clicked(move |_| {
                        if let Some(ui) = weak.upgrade() {
                            ui.dispatch(Command::ForgetVisit {
                                url: url.clone(),
                                at,
                            });
                            // Hidden rather than redrawn, so the list does
                            // not jump under the pointer.
                            gone.set_visible(false);
                        }
                    });
                    row.add_suffix(&forget);
                    group.add(&row);
                }
                list.append(&group);
            }
        })
    };
    fill("");
    let refill = fill.clone();
    search.connect_search_changed(move |entry| refill(entry.text().as_str()));
    dialog.present(Some(ui.window()));
    search.grab_focus();
}

/// Rows render their title as Pango markup.
fn glib_escape(text: &str) -> String {
    gtk4::glib::markup_escape_text(text).to_string()
}
