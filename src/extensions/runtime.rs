//! Per-installation extension host. Only this side knows the profile path.
//! The child accepts a snapshot once and sends back data and native controls.
//! No extension-supplied strings become paths, script sources in a tab or URLs.
mod engine;
mod process;
mod realm;

use std::cell::Cell;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::{Entry, Files, package::Program};
use crate::ui::extension_popup::controls::Control;
pub(crate) use process::child;

const MAX_RESPONSE: usize = 512 * 1024;
const MAX_INPUT: usize = 3 << 20;
const IDLE: Duration = Duration::from_secs(30);

#[derive(Serialize, Deserialize)]
struct Bundle {
    id: String,
    files: Files,
    program: Program,
}

#[derive(Default, Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
struct Stored {
    local: serde_json::Map<String, Value>,
    sync: serde_json::Map<String, Value>,
    web: serde_json::Map<String, Value>,
    alarms: Vec<Value>,
}

#[derive(Default, Debug, Clone, Serialize, Deserialize)]
struct State {
    #[serde(flatten)]
    saved: Stored,
    session: serde_json::Map<String, Value>,
    badge: String,
    color: Value,
    title: String,
}

impl State {
    fn validate(&self) -> Result<(), String> {
        if self.badge.len() > 64
            || self.title.len() > 512
            || self.saved.alarms.len() > 32
            || self
                .saved
                .alarms
                .iter()
                .any(|a| a["scheduledTime"].as_u64().is_none())
            || serde_json::to_vec(self).map_or(true, |v| v.len() > 256 * 1024)
        {
            return Err("Invalid or oversized extension state".into());
        }
        Ok(())
    }

    fn next_alarm(&self) -> Option<u64> {
        self.saved
            .alarms
            .iter()
            .filter_map(|a| a["scheduledTime"].as_u64())
            .min()
    }
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

#[derive(Serialize, Deserialize, Debug)]
enum Event {
    Installed,
    Startup,
    Open(u64),
    Close,
    Input(usize, String, String),
    Click,
    Tick,
    Suspend,
}

#[derive(Serialize, Deserialize)]
struct Report {
    state: State,
    controls: Option<Vec<Value>>,
    close: bool,
    wake: Option<u64>,
}

#[derive(Default, Debug)]
pub(crate) struct View {
    pub session: u64,
    pub controls: Option<Arc<Vec<Control>>>,
    pub failed: bool,
    pub close: bool,
    pub badge: String,
    pub title: String,
    pub color: Option<egui::Color32>,
    repaint: Option<egui::Context>,
}

#[derive(Debug)]
pub(crate) struct Host {
    events: Option<mpsc::SyncSender<Event>>,
    task: Option<std::thread::JoinHandle<()>>,
    view: Arc<Mutex<View>>,
    visible: Cell<bool>,
    drawn: Cell<bool>,
    session: Cell<u64>,
    cancelled: Arc<AtomicBool>,
}

impl Host {
    pub(super) fn start(entry: &Entry, path: PathBuf) -> Self {
        let bundle = Bundle {
            id: entry
                .listing
                .as_deref()
                .and_then(|url| url.strip_prefix("https://chromewebstore.google.com/detail/"))
                .map_or_else(|| format!("heion-{}", entry.id), str::to_owned),
            files: entry.files.clone(),
            program: entry.program.clone(),
        };
        let (send, recv) = mpsc::sync_channel(64);
        let view = Arc::new(Mutex::new(View::default()));
        let target = view.clone();
        let cancelled = Arc::new(AtomicBool::new(false));
        let stop = cancelled.clone();
        let task = std::thread::Builder::new()
            .name("Extension supervisor".into())
            .spawn(move || {
                if let Err(error) = process::supervise(bundle, path, recv, &target, &stop) {
                    log::warn!("Extension stopped: {error}");
                    update(&target, |view| {
                        view.controls = None;
                        view.failed = true;
                    });
                }
            })
            .ok();
        if task.is_none() {
            view.lock().unwrap().failed = true;
        }
        Self {
            events: Some(send),
            task,
            view,
            cancelled,
            visible: Cell::default(),
            drawn: Cell::default(),
            session: Cell::default(),
        }
    }

    fn send(&self, event: Event) {
        if let Some(tx) = &self.events
            && tx.try_send(event).is_err()
        {
            self.cancelled.store(true, Ordering::Relaxed);
            update(&self.view, |view| view.failed = true);
        }
    }

    pub fn click(&self) {
        self.send(Event::Click);
    }

    pub fn input(&self, index: usize, kind: &str, value: &str) {
        if self.visible.get() && value.len() <= 16 * 1024 {
            self.send(Event::Input(index, kind.to_owned(), value.to_owned()));
        }
    }

    pub fn open(&self) -> u64 {
        self.drawn.set(true);
        if !self.visible.replace(true) {
            static NEXT: AtomicU64 = AtomicU64::new(1);
            self.session.set(NEXT.fetch_add(1, Ordering::Relaxed));
            self.send(Event::Open(self.session.get()));
        }
        self.session.get()
    }

    pub fn view(&self, ctx: &egui::Context) -> std::sync::MutexGuard<'_, View> {
        let mut view = self.view.lock().unwrap();
        view.repaint.get_or_insert_with(|| ctx.clone());
        view
    }

    pub(super) fn end_frame(&self) {
        if !self.drawn.replace(false) && self.visible.replace(false) {
            self.send(Event::Close);
        }
    }
}

fn update(view: &Mutex<View>, f: impl FnOnce(&mut View)) {
    let repaint = {
        let mut guard = view.lock().unwrap();
        f(&mut guard);
        guard.repaint.clone()
    };
    if let Some(ctx) = repaint {
        ctx.request_repaint();
    }
}

impl Drop for Host {
    fn drop(&mut self) {
        self.cancelled.store(true, Ordering::Relaxed);
        self.events.take();
        // Wait for an in-progress atomic write, never for a backlog of input.
        if let Some(task) = self.task.take() {
            let _ = task.join();
        }
    }
}

#[cfg(test)]
mod tests;
