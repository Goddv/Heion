//! Routes bounded messages within one installation. Sender identity is
//! derived from the calling realm. A closed document cannot receive a reply.
use super::{Bundle, Changes, Event, Report, State, realm::Realm};
use serde_json::{Value, json};
use std::collections::{BTreeMap, VecDeque};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Target {
    Worker,
    Popup,
    Page(u64),
}
use Target::{Page, Popup, Worker};

struct Document {
    tab: u64,
    frame: u64,
    url: String,
    realm: Realm,
}
type Queue = VecDeque<(Target, Option<Value>)>;

pub(super) struct Engine {
    bundle: Bundle,
    state: State,
    background: Option<Realm>,
    popup: Option<Realm>,
    pages: BTreeMap<u64, Document>,
    routes: BTreeMap<u64, (Target, Target, bool)>,
    pending: BTreeMap<u64, (Target, Value)>,
    requested: Vec<(u64, u64)>,
    changes: Vec<Changes>,
    tabs: Vec<Value>,
    controls: Option<Vec<Value>>,
    close: bool,
}

impl Engine {
    pub fn new(bundle: Bundle, state: State) -> Result<Self, String> {
        let background = if bundle.program.background.is_empty() {
            None
        } else {
            Some(Realm::new(&bundle, &state, true, 0, None, &[])?)
        };
        let mut engine = Self {
            bundle,
            state,
            background,
            popup: None,
            pages: BTreeMap::new(),
            routes: BTreeMap::new(),
            pending: BTreeMap::new(),
            requested: Vec::new(),
            changes: Vec::new(),
            tabs: Vec::new(),
            controls: None,
            close: false,
        };
        engine.deliver(Worker, None)?;
        Ok(engine)
    }

    fn realm(&mut self, to: Target) -> Option<&mut Realm> {
        match to {
            Worker => self.background.as_mut(),
            Popup => self.popup.as_mut(),
            Page(doc) => self.pages.get_mut(&doc).map(|p| &mut p.realm),
        }
    }

    fn detach(&mut self, target: Target) -> Result<(), String> {
        match target {
            Popup => {
                self.popup = None;
                self.controls = None;
                self.close = false;
            },
            Page(id) => {
                self.pages.remove(&id);
            },
            Worker => return Ok(()),
        }
        self.pending.retain(|_, (owner, _)| *owner != target);
        let mut notify = Vec::new();
        self.routes.retain(|seq, &mut (src, dst, port)| {
            if src != target && dst != target {
                return true;
            }
            if port {
                notify.push((
                    if src == target { dst } else { src },
                    json!({"kind":"disconnect","seq":seq}),
                ));
            } else if dst == target {
                notify.push((
                    src,
                    json!({"kind":"reply","seq":seq,"error":"Receiver closed"}),
                ));
            }
            false
        });
        for (to, event) in notify {
            self.deliver(to, Some(event))?;
        }
        Ok(())
    }

    fn route(&mut self, source: Target, mut msg: Value, queue: &mut Queue) -> Result<(), String> {
        let kind = msg["kind"].as_str().unwrap_or_default();
        if kind == "changes" {
            for to in [Worker, Popup]
                .into_iter()
                .chain(self.pages.keys().copied().map(Page))
            {
                if to != source && !(matches!(to, Page(_)) && msg["name"] == "session") {
                    queue.push_back((to, Some(msg.clone())));
                }
            }
            return Ok(());
        }
        let seq = msg["seq"].as_u64().ok_or("Missing message sequence")?;
        let target = match kind {
            "inject" if !matches!(source, Page(_)) => {
                // Code and arguments stay inside the sandbox. The only thing
                // the browser receives is a request number and a tab ID.
                let tab = msg["tab"].as_u64().ok_or("Missing tab ID")?;
                if self.pending.len() >= 32 || self.pending.contains_key(&seq) {
                    return Err("Too many active actions".into());
                }
                self.pending.insert(seq, (source, msg));
                self.requested.push((seq, tab));
                return Ok(());
            },
            "message" | "connect" => {
                let port = kind == "connect";
                let dst = if let Some(tab) = msg["tab"].as_u64() {
                    if matches!(source, Page(_)) {
                        return Err("Invalid tab sender".into());
                    }
                    let frame = msg["frame"].as_u64().unwrap_or(0);
                    self.pages
                        .iter()
                        .find(|(_, d)| d.tab == tab && d.frame == frame)
                        .map(|(&id, _)| Page(id))
                } else if source == Worker {
                    Some(Popup)
                } else {
                    Some(Worker)
                };
                let Some(to) = dst.filter(|&t| self.realm(t).is_some()) else {
                    let error = if port {
                        json!({"kind":"disconnect","seq":seq})
                    } else {
                        json!({"kind":"reply","seq":seq,"error":"No receiver"})
                    };
                    queue.push_back((source, Some(error)));
                    return Ok(());
                };
                if self.routes.len() >= 256 || self.routes.contains_key(&seq) {
                    return Err("Message route limit".into());
                }
                self.routes.insert(seq, (source, to, port));
                if let Page(id) = source {
                    let d = &self.pages[&id];
                    let mut tab = json!({"id":d.tab});
                    if d.frame == 0 {
                        tab["url"] = json!(d.url);
                    }
                    msg["sender"] = json!({"tab":tab,"frameId":d.frame,"url":d.url,"documentId":id.to_string()});
                }
                to
            },
            "reply" | "disconnect" | "port" => {
                let Some(&(src, dst, port)) = self.routes.get(&seq) else {
                    return Ok(());
                };
                if port != (kind != "reply") || (source != dst && !(port && source == src)) {
                    return Ok(());
                }
                if kind != "port" {
                    self.routes.remove(&seq);
                }
                if source == src { dst } else { src }
            },
            _ => return Err("Unexpected extension message".into()),
        };
        queue.push_back((target, Some(msg)));
        Ok(())
    }

    fn deliver(&mut self, target: Target, event: Option<Value>) -> Result<(), String> {
        let mut queue = VecDeque::from([(target, event)]);
        for _ in 0..64 {
            let Some((to, event)) = queue.pop_front() else {
                return Ok(());
            };
            let realm = match to {
                Worker => self.background.as_mut(),
                Popup => self.popup.as_mut(),
                Page(doc) => self.pages.get_mut(&doc).map(|p| &mut p.realm),
            };
            let Some(realm) = realm else { continue };
            let effects = match realm.run(event.as_ref().map(|e| (&self.state, e))) {
                Ok(v) => v,
                Err(_) if matches!(to, Page(_)) => {
                    self.detach(to)?;
                    continue;
                },
                Err(e) => return Err(e),
            };
            if to == Popup {
                self.controls = effects.controls;
                self.close = effects.close;
            }
            if let Page(doc) = to
                && !effects.edits.is_empty()
            {
                self.changes.push(Changes {
                    doc,
                    edits: effects.edits,
                });
            }
            if let Some(next) = effects.state {
                next.validate()?;
                self.state = next;
            }
            for msg in effects.outgoing {
                self.route(to, msg, &mut queue)?;
                if queue.len() > 64 {
                    return Err("Extension queue limit reached".into());
                }
            }
        }
        Err("Extension message limit reached".into())
    }

    fn tick(&mut self) -> Result<(), String> {
        let now = super::now_ms();
        let due = |at: u64| at <= now;
        let mut fired = Vec::new();
        self.state.saved.alarms.retain_mut(|alarm| {
            if !alarm["scheduledTime"].as_u64().is_some_and(due) {
                return true;
            }
            fired.push(alarm.clone());
            let Some(period) = alarm["periodInMinutes"].as_f64() else {
                return false;
            };
            let interval = (period.max(0.5) * 60_000.).ceil() as u64;
            alarm["scheduledTime"] = json!(now.saturating_add(interval));
            true
        });
        for alarm in fired {
            let event = json!({"kind":"alarm","alarm":alarm});
            self.deliver(Worker, Some(event.clone()))?;
            self.deliver(Popup, Some(event))?;
        }
        let targets: Vec<_> = [Worker, Popup]
            .into_iter()
            .chain(self.pages.keys().copied().map(Page))
            .collect();
        for target in targets {
            if self.realm(target).and_then(|r| r.wake).is_some_and(due) {
                self.deliver(target, Some(json!({"kind":"tick"})))?;
            }
        }
        Ok(())
    }

    pub fn step(&mut self, event: Event) -> Result<Report, String> {
        match event {
            Event::Authorize(seq, doc) => {
                if let Some((source, mut request)) = self.pending.remove(&seq) {
                    if let Some(id) = doc.filter(|id| {
                        self.pages
                            .get(id)
                            .is_some_and(|page| page.frame == 0 && request["tab"] == page.tab)
                    }) {
                        self.routes.insert(seq, (source, Page(id), false));
                        if let Some(files) = request["files"].as_array() {
                            let code = files
                                .iter()
                                .map(|name| {
                                    let name = name
                                        .as_str()?
                                        .trim_start_matches('/')
                                        .trim_start_matches("./");
                                    (name.ends_with(".js") || name.ends_with(".mjs"))
                                        .then(|| self.bundle.files.get(name))
                                        .flatten()
                                })
                                .collect::<Option<Vec<_>>>();
                            request["sources"] = json!(code);
                        }
                        self.deliver(Page(id), Some(request))?;
                    } else {
                        self.deliver(source,Some(json!({"kind":"reply","seq":seq,"error":"This action needs access to the current web tab."})))?;
                    }
                }
            },
            Event::Page(page) => {
                let id = page.doc;
                if self.pages.len() < 16
                    && !self.pages.contains_key(&id)
                    && let Ok(realm) =
                        Realm::new(&self.bundle, &self.state, false, id, Some(&page), &[])
                {
                    self.pages.insert(
                        id,
                        Document {
                            tab: page.tab,
                            frame: page.frame,
                            url: page.url,
                            realm,
                        },
                    );
                    self.deliver(Page(id), None)?;
                }
            },
            Event::Refresh(doc, nodes) => {
                self.deliver(Page(doc), Some(json!({"kind":"refresh","nodes":nodes})))?;
            },
            Event::Forget(doc) => self.detach(Page(doc))?,
            Event::Tabs(tabs) => {
                self.tabs = tabs;
                let event = json!({"kind":"tabs","tabs":self.tabs});
                self.deliver(Worker, Some(event.clone()))?;
                self.deliver(Popup, Some(event))?;
            },
            Event::Installed => self.deliver(Worker, Some(json!({"kind":"install"})))?,
            Event::Startup => self.deliver(Worker, Some(json!({"kind":"startup"})))?,
            Event::Suspend => self.deliver(Worker, Some(json!({"kind":"suspend"})))?,
            Event::Click => self.deliver(Worker, Some(json!({"kind":"click"})))?,
            Event::Open(id) => {
                self.popup = Some(Realm::new(
                    &self.bundle,
                    &self.state,
                    false,
                    id,
                    None,
                    &self.tabs,
                )?);
                self.deliver(Popup, None)?;
            },
            Event::Close => self.detach(Popup)?,
            Event::Input(index, kind, value) => self.deliver(
                Popup,
                Some(json!({"kind":"input","index":index,"type":kind,"value":value})),
            )?,
            Event::Tick => self.tick()?,
        }
        let wake = [&self.popup, &self.background]
            .into_iter()
            .flatten()
            .chain(self.pages.values().map(|p| &p.realm))
            .filter_map(|r| r.wake)
            .min();
        Ok(Report {
            state: self.state.clone(),
            controls: self.controls.clone(),
            close: self.close,
            wake,
            changes: std::mem::take(&mut self.changes),
            live: !self.pages.is_empty() || !self.pending.is_empty(),
            requests: std::mem::take(&mut self.requested),
            observing: self
                .pages
                .iter()
                .filter(|(_, p)| p.realm.observing)
                .map(|(&id, _)| id)
                .collect(),
        })
    }
}
