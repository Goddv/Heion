//! Profile-independent extension runtime shared by the platform launchers.
//! This crate deliberately has no browser UI, Servo or media dependencies.
mod engine;
pub mod package;
pub mod pipe;
mod realm;

pub use engine::Engine;
use package::Program;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::time::{SystemTime, UNIX_EPOCH};

pub type Files = std::collections::BTreeMap<String, String>;

pub const MAX_RESPONSE: usize = 512 * 1024;
pub const MAX_INPUT: usize = 3 << 20;

#[derive(Serialize, Deserialize)]
pub struct Bundle {
    pub id: String,
    pub files: Files,
    pub program: Program,
    pub catalog: Value,
    pub language: String,
}

#[derive(Default, Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Stored {
    pub local: serde_json::Map<String, Value>,
    pub sync: serde_json::Map<String, Value>,
    pub web: serde_json::Map<String, Value>,
    pub alarms: Vec<Value>,
}

#[derive(Default, Debug, Clone, Serialize, Deserialize)]
pub struct State {
    #[serde(flatten)]
    pub saved: Stored,
    pub session: serde_json::Map<String, Value>,
    pub badge: String,
    pub color: Value,
    pub title: String,
    pub icon: String,
}

impl State {
    pub fn validate(&self) -> Result<(), String> {
        if self.badge.len() > 64
            || self.icon.len() > 240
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

    pub fn next_alarm(&self) -> Option<u64> {
        self.saved
            .alarms
            .iter()
            .filter_map(|a| a["scheduledTime"].as_u64())
            .min()
    }
}

pub fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

/// Only the browser constructs an invocation, from a validated manifest
/// and the frame that Servo actually committed.
#[derive(Serialize, Deserialize, Debug)]
pub struct Page {
    pub doc: u64,
    pub tab: u64,
    pub frame: u64,
    pub url: String,
    pub scripts: Vec<String>,
    pub nodes: Value,
}

#[derive(Serialize, Deserialize, Debug)]
pub struct Changes {
    pub doc: u64,
    pub edits: Vec<Value>,
}

#[derive(Serialize, Deserialize, Debug)]
pub enum Event {
    Page(Page),
    Authorize(u64, Option<u64>),
    Refresh(u64, Value),
    Forget(u64),
    Tabs(Vec<Value>),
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
pub struct Report {
    pub requests: Vec<(u64, u64)>,
    pub changes: Vec<Changes>,
    pub observing: Vec<u64>,
    pub live: bool,
    pub state: State,
    pub controls: Option<Vec<Value>>,
    pub close: bool,
    pub wake: Option<u64>,
}
