//! Browser-side lifetime of extension documents. Page JavaScript and guest
//! JavaScript never share a global. Servo runs two fixed bridge functions,
//! each scoped to a committed pipeline and the URL checked at dispatch.
mod bridge;
mod invoke;

use super::{
    Entry, Extensions,
    runtime::{Event, Page},
    scope::regular,
};
use crate::app::AppState;
use serde_json::json;
use servo::{LoadStatus, PipelineId, WebView, WebViewId};
use std::collections::{BTreeMap, HashMap};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::rc::Rc;
use std::time::{Duration, Instant};
use url::Url;

const POLL: Duration = Duration::from_millis(800);

#[derive(Default)]
pub(super) struct Pages {
    next: u64,
    documents: BTreeMap<u64, Binding>,
    loads: HashMap<WebViewId, Load>,
}

struct Load {
    revision: u64,
    pending: bool,
    complete: bool,
}

struct Binding {
    installation: u64,
    view: WebViewId,
    pipeline: PipelineId,
    top: Url,
    url: Url,
    frame: u64,
    tab: u64,
    early: bool,
    targets: Vec<bridge::Target>,
    fingerprint: Option<u64>,
    last_read: Option<Instant>,
    attempts: u8,
    reading: bool,
    invoked: bool,
    actions: Vec<u64>,
}

fn scripts(entry: &Entry, url: &Url, frame: u64, early: bool) -> Vec<String> {
    if !regular(url) {
        return Vec::new();
    }
    entry
        .content
        .iter()
        .filter(|g| g.early == early && (frame == 0 || g.frames) && g.matches(url))
        .flat_map(|g| g.js.iter().cloned())
        .collect()
}

fn committed(state: &AppState, id: WebViewId, top: &Url) -> Option<(WebView, u64)> {
    let view = state.webview_by_id(id)?;
    if state.webview_is_private(&view) || view.url().as_ref() != Some(top) || !regular(top) {
        return None;
    }
    let tab = state.browser.borrow().tab_for_webview(&view)?.id.get();
    Some((view, tab))
}

impl Extensions {
    pub(crate) fn page_load(&mut self, view: &WebView, status: LoadStatus) {
        if !self
            .entries
            .iter()
            .any(|e| e.host.is_some() && e.has_content())
        {
            return;
        }
        let id = view.id();
        if matches!(status, LoadStatus::Started | LoadStatus::Stopped) {
            self.pages.loads.remove(&id);
            self.pages.documents.retain(|&doc, binding| {
                if binding.view != id {
                    return true;
                }
                if let Some(host) = self
                    .entries
                    .iter()
                    .find(|e| e.storage_key == Some(binding.installation))
                    .and_then(|e| e.host.as_ref())
                {
                    binding.settle(host, None);
                    host.send(Event::Forget(doc));
                }
                false
            });
        } else {
            self.pages.next += 1;
            self.pages.loads.insert(
                id,
                Load {
                    revision: self.pages.next,
                    pending: true,
                    complete: status == LoadStatus::Complete,
                },
            );
        }
    }

    pub(crate) fn navigating(&mut self, view: &WebView, tab: Option<u64>) {
        if let Some(tab) = tab {
            for entry in &self.entries {
                if let Some(host) = &entry.host
                    && entry.active_tab
                {
                    host.revoke(tab);
                }
            }
        }
        self.page_load(view, LoadStatus::Started);
    }
}

fn tabs(state: &AppState, entries: &[Entry]) {
    if !entries
        .iter()
        .any(|e| e.host.is_some() && (e.tabs || e.active_tab))
    {
        return;
    }
    let all_tabs = entries
        .iter()
        .any(|entry| entry.host.is_some() && entry.tabs);
    let browser = state.browser.borrow();
    let mut snapshot = Vec::new();
    let mut active = None;
    let mut bytes = 0;
    for tab in browser
        .workspaces
        .iter()
        .filter(|w| !w.private)
        .flat_map(|w| &w.tabs)
    {
        let selected = browser.active_tab == Some(tab.id);
        // activeTab alone needs just the selected tab. Avoid querying every
        // background WebView and serialising its title and URL on each redraw.
        if !selected && (!all_tabs || snapshot.len() >= 512 || bytes >= 192 * 1024) {
            continue;
        }
        let Some(url) = tab.webview.as_ref().and_then(WebView::url).filter(regular) else {
            continue;
        };
        let row = json!({"id":tab.id.get(),"url":url.as_str(),"title":tab.title.chars().take(512).collect::<String>(),
            "windowId":1,"index":snapshot.len(),"active":selected,"highlighted":selected,"incognito":false,
            "pinned":tab.pinned,"audible":tab.audible,"mutedInfo":{"muted":tab.sound.muted},
            "status":if tab.loading{"loading"}else{"complete"}});
        if !all_tabs {
            active = Some(row);
            break;
        }
        if selected {
            active = Some(row.clone());
        }
        bytes += url.as_str().len() + tab.title.len().min(2048) + 256;
        if bytes < 192 * 1024 && snapshot.len() < 512 || selected {
            snapshot.push(row);
        }
    }
    for entry in entries {
        if let Some(host) = &entry.host {
            if entry.tabs {
                host.sync_tabs(
                    snapshot.clone(),
                    if entry.active_tab {
                        active.clone()
                    } else {
                        None
                    },
                );
            } else if entry.active_tab {
                host.sync_tabs(Vec::new(), active.clone());
            }
        }
    }
}

fn discover(state: &Rc<AppState>, view: WebView, revision: u64, complete: bool) {
    let weak = Rc::downgrade(state);
    let id = view.id();
    view.frames(move |frames| {
        let Some(state) = weak.upgrade() else { return };
        let Some(top) = frames.first().map(|f| f.url.clone()) else {
            return;
        };
        let Some((_, tab)) = committed(&state, id, &top) else {
            return;
        };
        let mut ext = state.extensions.borrow_mut();
        let Extensions { pages, entries, .. } = &mut *ext;
        if pages
            .loads
            .get(&id)
            .is_none_or(|load| load.revision != revision)
        {
            return;
        }
        for entry in entries
            .iter()
            .filter(|e| e.host.is_some() && e.has_content())
        {
            let Some(installation) = entry.storage_key else {
                continue;
            };
            for (index, frame) in frames.iter().enumerate().take(128) {
                let frame_id = index as u64;
                for early in [true, false] {
                    if (!early && !complete)
                        || scripts(entry, &frame.url, frame_id, early).is_empty()
                    {
                        continue;
                    }
                    if pages.documents.values().any(|b| {
                        b.installation == installation
                            && b.view == id
                            && b.pipeline == frame.id
                            && b.early == early
                    }) || pages
                        .documents
                        .values()
                        .filter(|b| b.installation == installation)
                        .count()
                        >= 16
                    {
                        continue;
                    }
                    pages.next += 1;
                    pages.documents.insert(
                        pages.next,
                        Binding {
                            installation,
                            view: id,
                            pipeline: frame.id,
                            top: top.clone(),
                            url: frame.url.clone(),
                            tab,
                            frame: frame_id,
                            early,
                            targets: Vec::new(),
                            fingerprint: None,
                            last_read: None,
                            attempts: 0,
                            reading: false,
                            invoked: false,
                            actions: Vec::new(),
                        },
                    );
                }
            }
        }
        state.window.request_redraw();
    });
}

fn read(state: &Rc<AppState>, doc: u64, b: &mut Binding, view: WebView) {
    b.reading = true;
    b.last_read = Some(Instant::now());
    b.attempts = b.attempts.saturating_add(1);
    let weak = Rc::downgrade(state);
    let script = format!(
        "{}({})",
        include_str!("content/capture.js"),
        json!(b.url.as_str())
    );
    view.evaluate_javascript_in_frame(b.pipeline, script, move |result| {
        let Some(state) = weak.upgrade() else { return };
        let mut ext = state.extensions.borrow_mut();
        let Extensions { pages, entries, .. } = &mut *ext;
        let Some(b) = pages.documents.get_mut(&doc) else {
            return;
        };
        b.reading = false;
        let Some(entry) = entries
            .iter()
            .find(|e| e.storage_key == Some(b.installation) && e.enabled)
        else {
            return;
        };
        let Some(host) = &entry.host else { return };
        let Ok(servo::JSValue::String(raw)) = result else {
            return;
        };
        if raw.is_empty() || raw.len() > 384 * 1024 || committed(&state, b.view, &b.top).is_none() {
            return;
        }
        let mut hash = DefaultHasher::new();
        raw.hash(&mut hash);
        let fingerprint = hash.finish();
        if b.invoked && !host.allows(b.tab, &b.top) {
            b.settle(host, None);
            return;
        }
        if b.fingerprint == Some(fingerprint) {
            b.attempts = 0;
            b.settle(host, Some(doc));
            return;
        }
        let Some((targets, nodes)) = bridge::capture(&raw) else {
            return;
        };
        b.attempts = 0;
        b.targets = targets;
        if b.fingerprint.replace(fingerprint).is_none() {
            let scripts = scripts(entry, &b.url, b.frame, b.early);
            if scripts.is_empty() && !b.invoked {
                return;
            }
            host.send(Event::Page(Page {
                doc,
                tab: b.tab,
                frame: b.frame,
                url: b.url.to_string(),
                scripts,
                nodes,
            }));
        } else {
            host.send(Event::Refresh(doc, nodes));
        }
        b.settle(host, Some(doc));
    });
}

/// Called before drawing the toolbar, outside any tab or extension UI borrow.
pub(crate) fn sync(state: &Rc<AppState>, ctx: &egui::Context) {
    let mut ext = state.extensions.borrow_mut();
    let Extensions { pages, entries, .. } = &mut *ext;
    if entries.is_empty() {
        return;
    }
    tabs(state, entries);

    pages.loads.retain(|&id, load| {
        let Some(view) = state.webview_by_id(id) else {
            return false;
        };
        if load.pending {
            load.pending = false;
            if !state.webview_is_private(&view) && view.url().as_ref().is_some_and(regular) {
                discover(state, view, load.revision, load.complete);
            }
        }
        true
    });
    let mut observing = Vec::new();
    for entry in entries.iter().filter(|e| e.has_content() || e.invoke) {
        let Some(host) = &entry.host else { continue };
        let (changes, requests) = {
            let mut view = host.view(ctx);
            observing.extend_from_slice(&view.observing);
            (
                std::mem::take(&mut view.changes),
                std::mem::take(&mut view.requests),
            )
        };
        for (seq, tab) in requests {
            invoke::request(state, entry, host, seq, tab);
        }
        for batch in changes {
            let Some(b) = pages.documents.get(&batch.doc) else {
                continue;
            };
            if Some(b.installation) != entry.storage_key || b.invoked && !host.allows(b.tab, &b.top)
            {
                continue;
            }
            if let Some((view, _)) = committed(state, b.view, &b.top)
                && let Some(source) = bridge::script(&b.url, &b.targets, batch.edits)
            {
                view.evaluate_javascript_in_frame(b.pipeline, source, |_| {});
            }
        }
    }
    pages.documents.retain(|&doc, b| {
        let Some(host) = entries
            .iter()
            .find(|e| e.storage_key == Some(b.installation))
            .and_then(|e| e.host.as_ref())
        else {
            return false;
        };
        let Some((view, _)) =
            committed(state, b.view, &b.top).filter(|_| !b.invoked || host.allows(b.tab, &b.top))
        else {
            b.settle(host, None);
            host.send(Event::Forget(doc));
            return false;
        };
        if b.attempts >= 4 && !b.reading {
            b.settle(host, None);
            host.send(Event::Forget(doc));
            return false;
        }
        if b.fingerprint.is_none() || observing.contains(&doc) {
            let wait = if b.fingerprint.is_none() {
                Duration::from_millis(150)
            } else {
                POLL
            };
            if !b.reading && b.last_read.is_none_or(|t| t.elapsed() >= wait) {
                read(state, doc, b, view);
            }
            ctx.request_repaint_after(wait);
        }
        true
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::extensions::manifest;
    #[test]
    fn scripts_respect_frames_exclusions_stages_and_protected_urls() {
        let mut m = json!({"name":"__MSG_name__","default_locale":"en","version":"1","manifest_version":3,
            "content_scripts":[{"matches":["*://*.example.org/*"],"exclude_matches":["https://example.org/account*"],"js":["normal.js"],"world":"ISOLATED"},
            {"matches":["https://example.org/*"],"js":["early.js"],"run_at":"document_start","all_frames":true}]});
        let read = |data: &serde_json::Value| {
            manifest::read(1, false, |file| {
                Ok(match file {
                    "manifest.json" => data.to_string(),
                    "_locales/en/messages.json" => {
                        json!({"Name":{"message":"Translated"}}).to_string()
                    },
                    "early.js" | "normal.js" => String::new(),
                    _ => panic!("Unexpected path"),
                })
            })
        };
        let e = read(&m).unwrap();
        assert_eq!(e.name, "Translated");
        let u = Url::parse("https://example.org/").unwrap();
        assert_eq!(scripts(&e, &u, 0, false), ["normal.js"]);
        assert!(scripts(&e, &u, 1, false).is_empty());
        assert_eq!(scripts(&e, &u, 1, true), ["early.js"]);
        assert!(scripts(&e, &u.join("account/edit").unwrap(), 0, false).is_empty());
        for url in [
            "file:///etc/hosts",
            "heion://settings",
            "https://chromewebstore.google.com/detail/a",
            "https://addons.mozilla.org/",
            "https://addons.mozilla.org./",
            "https://user@example.org/",
        ] {
            assert!(!regular(&Url::parse(url).unwrap()));
        }
        m["content_scripts"][0]["world"] = json!("MAIN");
        assert!(read(&m).is_err());
    }
}
