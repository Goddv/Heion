//! An extension may ask for access after a toolbar gesture. Only the native
//! side knows which tab is foreground and which URL received that grant.
use super::{AppState, Binding, Entry, Event, Extensions, Pages, Rc, committed, regular};
use crate::extensions::runtime::Host;

impl Pages {
    pub(in crate::extensions) fn uninstall(&mut self, installation: Option<u64>) {
        self.documents
            .retain(|_, b| Some(b.installation) != installation);
    }
}

impl Binding {
    pub(super) fn settle(&mut self, host: &Host, doc: Option<u64>) {
        let allowed = doc.filter(|_| host.allows(self.tab, &self.top));
        for request in self.actions.drain(..) {
            host.send(Event::Authorize(request, allowed));
        }
    }
}

pub(super) fn request(state: &Rc<AppState>, entry: &Entry, host: &Host, seq: u64, tab: u64) {
    let Some(installation) = entry.storage_key.filter(|_| entry.invoke) else {
        host.send(Event::Authorize(seq, None));
        return;
    };
    let Some(view) = state
        .active_webview()
        .filter(|v| !state.webview_is_private(v))
    else {
        host.send(Event::Authorize(seq, None));
        return;
    };
    let Some(url) = view.url().filter(|u| regular(u) && host.allows(tab, u)) else {
        host.send(Event::Authorize(seq, None));
        return;
    };
    let id = view.id();
    let weak = Rc::downgrade(state);
    view.frames(move |frames| {
        let Some(state) = weak.upgrade() else { return };
        let mut ext = state.extensions.borrow_mut();
        let Extensions { pages, entries, .. } = &mut *ext;
        let Some(host) = entries
            .iter()
            .find(|e| e.storage_key == Some(installation) && e.enabled && e.invoke)
            .and_then(|e| e.host.as_ref())
        else {
            return;
        };
        let Some(frame) = frames.first().filter(|f| {
            f.url == url
                && host.allows(tab, &url)
                && committed(&state, id, &url).is_some_and(|(_, actual)| actual == tab)
        }) else {
            host.send(Event::Authorize(seq, None));
            return;
        };
        if let Some((&doc, b)) = pages.documents.iter_mut().find(|(_, b)| {
            b.installation == installation
                && b.view == id
                && b.pipeline == frame.id
                && b.top == url
                && b.frame == 0
        }) {
            if b.fingerprint.is_some() && !b.reading {
                host.send(Event::Authorize(seq, Some(doc)));
            } else {
                b.actions.push(seq);
            }
            return;
        }
        if pages
            .documents
            .values()
            .filter(|b| b.installation == installation)
            .count()
            >= 16
        {
            host.send(Event::Authorize(seq, None));
            return;
        }
        pages.next += 1;
        pages.documents.insert(
            pages.next,
            Binding {
                installation,
                view: id,
                pipeline: frame.id,
                top: url.clone(),
                url,
                frame: 0,
                tab,
                early: false,
                targets: Vec::new(),
                fingerprint: None,
                last_read: None,
                attempts: 0,
                reading: false,
                invoked: true,
                actions: vec![seq],
            },
        );
        state.window.request_redraw();
    });
}
