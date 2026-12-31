//! Private, length-bounded JSON pipe to a fresh copy of the executable.
//! A stalled guest, including an endless chain of microtasks, is terminated
//! by the supervisor independently of QuickJS's bytecode interrupt handler.
use serde::{Serialize, de::DeserializeOwned};
use std::io::{BufRead, BufReader, Read, Write};
use std::path::PathBuf;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, SyncSender};
use std::time::{Duration, Instant};

use super::{
    Bundle, Event, IDLE, MAX_INPUT, MAX_RESPONSE, Report, State, Stored, View, engine::Engine,
    now_ms, update,
};

fn encode(value: &impl Serialize, limit: usize) -> Result<Vec<u8>, String> {
    let mut bytes = serde_json::to_vec(value).map_err(|e| e.to_string())?;
    if bytes.len() > limit {
        return Err("Extension payload too large".into());
    }
    bytes.push(b'\n');
    Ok(bytes)
}

fn send(out: &mut impl Write, bytes: &[u8]) -> Result<(), String> {
    out.write_all(bytes)
        .and_then(|_| out.flush())
        .map_err(|e| e.to_string())
}

fn read<T: DeserializeOwned>(input: &mut impl BufRead, limit: usize) -> Result<T, String> {
    let mut bytes = Vec::new();
    input
        .take(limit as u64 + 1)
        .read_until(b'\n', &mut bytes)
        .map_err(|e| e.to_string())?;
    if bytes.last() != Some(&b'\n') {
        return Err("Extension process closed or exceeded quota".into());
    }
    serde_json::from_slice(&bytes).map_err(|e| e.to_string())
}

pub(crate) fn child() -> Result<(), String> {
    super::sandbox::enter()?;
    let mut input = std::io::stdin().lock();
    let mut output = std::io::stdout().lock();
    // A cold OS launch can take longer than a script event. No extension
    // bytes reach the process until the supervisor receives this handshake.
    send(&mut output, b"true\n")?;
    let (bundle, state) = read(&mut input, MAX_INPUT)?;
    let mut engine = Engine::new(bundle, state)?;
    while let Ok(event) = read(&mut input, MAX_INPUT) {
        let reply = engine.step(event)?;
        send(&mut output, &encode(&reply, MAX_RESPONSE)?)?;
    }
    Ok(())
}

pub(super) struct Guest {
    _child: super::sandbox::Child,
    requests: SyncSender<Vec<u8>>,
    replies: Receiver<Report>,
}

impl Guest {
    pub(super) fn start(bundle: &Bundle, state: &State, stop: &AtomicBool) -> Result<Self, String> {
        #[cfg(not(test))]
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        #[cfg(test)]
        let exe = std::env::var_os("HEION_EXTENSION_TEST_BINARY")
            .ok_or("Pass a freshly built HEION_EXTENSION_TEST_BINARY")?;
        let (child, mut input, output) = super::sandbox::spawn(exe.as_ref())?;
        let mut output = BufReader::new(output);
        let (requests, rx) = mpsc::sync_channel::<Vec<u8>>(2);
        let (tx, replies) = mpsc::sync_channel(1);
        let (ready, handshake) = mpsc::sync_channel(1);
        let guest = Self {
            _child: child,
            requests,
            replies,
        };
        // Keep both blocking pipe operations off the watchdog thread. Even
        // a child that never reads its next input can be killed promptly.
        std::thread::Builder::new()
            .name("Extension I/O".into())
            .spawn(move || {
                if !matches!(read::<bool>(&mut output, 16), Ok(true)) || ready.send(()).is_err() {
                    return;
                }
                let Ok(init) = rx.recv() else { return };
                if send(&mut input, &init).is_err() {
                    return;
                }
                for bytes in rx {
                    if send(&mut input, &bytes).is_err() {
                        return;
                    }
                    let Ok(report) = read(&mut output, MAX_RESPONSE) else {
                        return;
                    };
                    if tx.send(report).is_err() {
                        return;
                    }
                }
            })
            .map_err(|e| e.to_string())?;
        wait_for(&handshake, stop, Duration::from_secs(10))?;
        guest.request(&(bundle, state))?;
        Ok(guest)
    }

    fn request(&self, value: &impl Serialize) -> Result<(), String> {
        self.requests
            .try_send(encode(value, MAX_INPUT)?)
            .map_err(|_| "Extension process unavailable".into())
    }

    pub(super) fn step(&self, event: &Event, stop: &AtomicBool) -> Result<Report, String> {
        self.request(event)?;
        wait_for(&self.replies, stop, Duration::from_secs(2))
    }
}

fn wait_for<T>(channel: &Receiver<T>, stop: &AtomicBool, timeout: Duration) -> Result<T, String> {
    let started = Instant::now();
    loop {
        match channel.recv_timeout(Duration::from_millis(25)) {
            Ok(value) => return Ok(value),
            Err(RecvTimeoutError::Timeout)
                if started.elapsed() < timeout && !stop.load(Ordering::Relaxed) => {},
            Err(RecvTimeoutError::Disconnected) => return Err("Extension process closed".into()),
            Err(_) => return Err("Extension stopped or timed out".into()),
        }
    }
}

fn badge_color(value: &serde_json::Value) -> Option<egui::Color32> {
    if let Some(hex) = value.as_str() {
        return egui::Color32::from_hex(hex).ok();
    }
    let byte = |i: usize| u8::try_from(value[i].as_u64()?).ok();
    Some(egui::Color32::from_rgb(byte(0)?, byte(1)?, byte(2)?))
}

pub(super) fn supervise(
    bundle: Bundle,
    path: PathBuf,
    events: Receiver<Event>,
    view: &Mutex<View>,
    stop: &AtomicBool,
) -> Result<(), String> {
    let first = !path.exists();
    let saved: Stored = if first {
        Stored::default()
    } else {
        let bytes = std::fs::read(&path).map_err(|e| e.to_string())?;
        serde_json::from_slice(&bytes).map_err(|e| e.to_string())?
    };
    let mut state = State {
        saved,
        ..Default::default()
    };
    state.validate()?;
    let mut guest = None;
    let mut live = false;
    let mut tabs = Vec::new();
    let mut session = 0;
    let mut wake = None;
    let mut last_activity = Instant::now();
    let mut boot = (!bundle.program.background.is_empty()).then_some(if first {
        Event::Installed
    } else {
        Event::Startup
    });
    loop {
        let can_sleep = !live && guest.is_some() && session == 0 && !bundle.program.persistent;
        let idle = can_sleep.then(|| IDLE.saturating_sub(last_activity.elapsed()));
        let due = wake
            .into_iter()
            .chain(state.next_alarm())
            .min()
            .map(|ms| Duration::from_millis(ms.saturating_sub(now_ms()).clamp(16, 86_400_000)));
        let event = if let Some(event) = boot.take() {
            event
        } else if let Some(wait) = idle.into_iter().chain(due).min() {
            match events.recv_timeout(wait) {
                Ok(event) => event,
                Err(RecvTimeoutError::Disconnected) => break,
                Err(RecvTimeoutError::Timeout) if idle == Some(wait) => Event::Suspend,
                Err(RecvTimeoutError::Timeout) => Event::Tick,
            }
        } else if let Ok(event) = events.recv() {
            event
        } else {
            break;
        };
        if stop.load(Ordering::Relaxed) {
            break;
        }
        match event {
            Event::Open(id) => session = id,
            Event::Close => session = 0,
            _ => {},
        }
        if !matches!(event, Event::Tick) || state.next_alarm().is_some_and(|ms| ms <= now_ms()) {
            last_activity = Instant::now();
        }
        if let Event::Tabs(snapshot) = &event {
            tabs.clone_from(snapshot);
            if guest.is_none() && bundle.program.background.is_empty() {
                continue;
            }
        }
        if guest.is_none() {
            let client = Guest::start(&bundle, &state, stop)?;
            if !tabs.is_empty() && !matches!(event, Event::Tabs(_)) {
                client.step(&Event::Tabs(tabs.clone()), stop)?;
            }
            guest = Some(client);
        }
        let report = guest.as_ref().unwrap().step(&event, stop)?;
        live = report.live;
        if report.changes.len() > 64
            || report.observing.len() > 16
            || serde_json::to_vec(&report.changes).map_or(true, |v| v.len() > 128 * 1024)
        {
            return Err("Page modifications exceeded their quota".into());
        }
        report.state.validate()?;
        if (state.saved != report.state.saved || matches!(event, Event::Installed))
            && !crate::store::save(Some(path.clone()), &report.state.saved)
        {
            return Err("Cannot save extension data".into());
        }
        state = report.state;
        let controls = if let Some(rows) = report.controls {
            if rows.len() > 128 || serde_json::to_vec(&rows).map_or(true, |v| v.len() > 64 * 1024) {
                return Err("Popup too large".into());
            }
            Some(std::sync::Arc::new(
                rows.into_iter()
                    .map(serde_json::from_value)
                    .collect::<Result<Vec<_>, _>>()
                    .map_err(|e| e.to_string())?,
            ))
        } else {
            None
        };
        let badge: String = state
            .badge
            .chars()
            .filter(char::is_ascii_graphic)
            .take(4)
            .collect();
        let color = badge_color(&state.color);
        let title: String = state
            .title
            .chars()
            .filter(|c| !c.is_control())
            .take(100)
            .collect();
        let changed = {
            let current = view.lock().unwrap();
            !report.requests.is_empty()
                || !report.changes.is_empty()
                || current.observing != report.observing
                || current.session != session
                || current.icon != state.icon
                || current.title != title
                || current.badge != badge
                || current.controls != controls
                || current.color != color
                || current.close != report.close
        };
        if changed {
            update(view, |view| {
                if view.requests.len() + report.requests.len() <= 64 {
                    view.requests.extend(report.requests);
                }
                view.observing = report.observing;
                if view.changes.len() + report.changes.len() <= 128 {
                    view.changes.extend(report.changes);
                }
                view.controls = controls;
                view.close = report.close;
                view.session = session;
                view.badge = badge;
                view.color = color;
                view.title = title;
                view.icon.clone_from(&state.icon);
            });
        }
        if matches!(event, Event::Suspend)
            || (!live && session == 0 && bundle.program.background.is_empty())
        {
            guest = None;
            wake = None;
        } else {
            wake = report.wake;
        }
    }
    Ok(())
}
