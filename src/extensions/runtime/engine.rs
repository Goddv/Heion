//! Runs on the child side only. A message reaches the other realm of the
//! same installation. There is deliberately no tab or cross-extension route.
use super::{Bundle, Event, Report, State, realm::Realm};
use serde_json::{Value, json};
use std::collections::VecDeque;

pub(super) struct Engine {
    bundle: Bundle,
    state: State,
    background: Option<Realm>,
    popup: Option<Realm>,
    controls: Option<Vec<Value>>,
    close: bool,
}

impl Engine {
    pub fn new(bundle: Bundle, state: State) -> Result<Self, String> {
        let background = if bundle.program.background.is_empty() {
            None
        } else {
            Some(Realm::new(&bundle, &state, true, 0)?)
        };
        let mut engine = Self {
            bundle,
            state,
            background,
            popup: None,
            controls: None,
            close: false,
        };
        if engine.background.is_some() {
            engine.deliver(true, None)?;
        }
        Ok(engine)
    }

    fn deliver(&mut self, worker: bool, event: Option<Value>) -> Result<(), String> {
        let mut queue = VecDeque::from([(worker, event)]);
        for _ in 0..64 {
            let Some((worker, event)) = queue.pop_front() else {
                return Ok(());
            };
            let receiver = if worker {
                &mut self.background
            } else {
                &mut self.popup
            };
            let Some(realm) = receiver else {
                if let Some(evt) = event {
                    if evt["kind"] == "connect" {
                        queue.push_back((
                            !worker,
                            Some(json!({"kind":"disconnect","seq":evt["seq"]})),
                        ));
                    } else if evt["kind"] == "message" {
                        queue.push_back((
                            !worker,
                            Some(json!({"kind":"reply","seq":evt["seq"],"error":"No receiver"})),
                        ));
                    }
                }
                continue;
            };
            let effects = realm.run(event.as_ref().map(|e| (&self.state, e)))?;
            if !worker {
                self.controls = effects.controls;
                self.close = effects.close;
            }
            if let Some(next) = effects.state {
                next.validate()?;
                self.state = next;
            }
            if effects.outgoing.len() + queue.len() > 64 {
                break;
            }
            for msg in effects.outgoing {
                if !matches!(
                    msg["kind"].as_str(),
                    Some("reply" | "changes" | "message" | "connect" | "disconnect" | "port")
                ) {
                    return Err("Unexpected extension message".into());
                }
                queue.push_back((!worker, Some(msg)));
            }
        }
        Err("Extension message limit reached".into())
    }

    pub fn step(&mut self, event: Event) -> Result<Report, String> {
        match event {
            Event::Installed => self.deliver(true, Some(json!({"kind":"install"})))?,
            Event::Startup => self.deliver(true, Some(json!({"kind":"startup"})))?,
            Event::Suspend => self.deliver(true, Some(json!({"kind":"suspend"})))?,
            Event::Click => self.deliver(true, Some(json!({"kind":"click"})))?,
            Event::Open(id) => {
                self.popup = Some(Realm::new(&self.bundle, &self.state, false, id)?);
                self.deliver(false, None)?;
            },
            Event::Close => {
                self.popup = None;
                self.controls = None;
                self.close = false;
                self.deliver(true, Some(json!({"kind":"unload"})))?;
            },
            Event::Input(index, kind, value) => self.deliver(
                false,
                Some(json!({"kind":"input","index":index,"type":kind,"value":value})),
            )?,
            Event::Tick => {
                let now = super::now_ms();
                let due = |at: u64| at <= now;
                // Reschedule once, then notify both active listeners.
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
                    self.deliver(true, Some(event.clone()))?;
                    self.deliver(false, Some(event))?;
                }
                if self
                    .background
                    .as_ref()
                    .and_then(|r| r.wake)
                    .is_some_and(due)
                {
                    self.deliver(true, Some(json!({"kind":"tick"})))?;
                }
                if self.popup.as_ref().and_then(|r| r.wake).is_some_and(due) {
                    self.deliver(false, Some(json!({"kind":"tick"})))?;
                }
            },
        }
        let wake = [&self.popup, &self.background]
            .into_iter()
            .flatten()
            .filter_map(|r| r.wake)
            .min();
        Ok(Report {
            state: self.state.clone(),
            controls: self.controls.clone(),
            close: self.close,
            wake,
        })
    }
}
