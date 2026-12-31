//! Profile-local snapshots of explicitly imported extensions.
//! Keep the validated source files so opening a profile never follows a path
//! from an extension and changing the original folder cannot expand a grant.

pub(crate) mod action;
pub(crate) mod content;
mod css;
mod i18n;
mod manifest;
mod package;
pub(crate) mod runtime;
mod scope;
pub(crate) mod stores;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use url::Url;

use self::manifest::{Content, Rule};
use self::scope::{Pattern, regular, web};

const MAX_INSTALLED: usize = 16;
type Files = BTreeMap<String, String>;

#[derive(Serialize, Deserialize)]
struct Snapshot<T> {
    id: u64,
    enabled: bool,
    #[serde(default)]
    pinned: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    listing: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    storage_key: Option<u64>,
    files: T,
}

#[derive(Debug)]
pub(crate) struct Entry {
    pub id: u64,
    pub listing: Option<String>,
    pub name: String,
    pub version: String,
    pub manifest_version: u8,
    pub enabled: bool,
    pub pinned: bool,
    pub action: Option<action::Action>,
    program: package::Program,
    tabs: bool,
    active_tab: bool,
    invoke: bool,
    catalog: serde_json::Value,
    pub host: Option<runtime::Host>,
    // Installation identity is independent of the reusable UI id.
    storage_key: Option<u64>,
    pub hosts: Vec<String>,
    pub styles: usize,
    pub rules: usize,
    /// The files are the only persisted input. Compile and validate on every load.
    files: Files,
    content: Vec<Content>,
    grants: Vec<Pattern>,
    network: Vec<Rule>,
}

impl Entry {
    pub fn scripted(&self) -> bool {
        self.has_worker() || self.interactive() || self.has_content()
    }
    pub fn has_content(&self) -> bool {
        self.content.iter().any(|group| !group.js.is_empty())
    }
    pub fn has_worker(&self) -> bool {
        !self.program.background.is_empty()
    }
    pub fn interactive(&self) -> bool {
        self.program.document.is_some()
    }

    pub fn capabilities(&self) -> impl Iterator<Item = &'static str> {
        [
            (self.scripted(), "extensions-javascript"),
            (self.has_worker(), "extensions-background"),
            (self.has_content(), "extensions-content"),
            (self.tabs, "extensions-tabs"),
            (self.invoke, "extensions-invoke"),
            (self.active_tab && !self.tabs, "extensions-active-tab"),
            (self.interactive(), "extensions-interactive"),
            (self.program.storage, "extensions-storage"),
            (self.program.alarms, "extensions-alarms"),
        ]
        .into_iter()
        .filter_map(|(show, key)| show.then_some(key))
    }

    fn storage_path(&self, path: Option<&Path>) -> Option<PathBuf> {
        let key = self.storage_key?;
        Some(path?.with_file_name(format!("extension-{key:016x}.json")))
    }

    fn start(&mut self, path: Option<&Path>) {
        if self.enabled && self.scripted() {
            if let Some(path) = self.storage_path(path) {
                self.host = Some(runtime::Host::start(self, path));
            } else {
                // Older profiles never authorised executable extensions.
                self.enabled = false;
            }
        }
    }
}

#[derive(Default)]
pub(crate) struct Extensions {
    path: Option<PathBuf>,
    entries: Vec<Entry>,
    pages: content::Pages,
}

impl Extensions {
    pub fn load() -> Self {
        Self::from_path(crate::settings::data_dir().map(|dir| dir.join("extensions.json")))
    }

    pub(crate) fn from_path(path: Option<PathBuf>) -> Self {
        let saved: Vec<Snapshot<Files>> = crate::store::load_or_default(path.clone());
        let mut entries = Vec::new();
        for snapshot in saved.into_iter().take(MAX_INSTALLED) {
            let Snapshot {
                id,
                enabled,
                pinned,
                storage_key,
                files,
                listing,
            } = snapshot;
            if id == 0 || entries.iter().any(|entry: &Entry| entry.id == id) {
                continue;
            }
            match manifest::read(id, enabled, |name| {
                files
                    .get(name)
                    .cloned()
                    .ok_or_else(|| format!("Missing {name}"))
            }) {
                Ok(mut entry) => {
                    entry.pinned = pinned;
                    entry.listing = listing.and_then(|link| stores::canonical(&link).ok());
                    entry.storage_key = storage_key;
                    if storage_key.is_some() && entries.iter().any(|e| e.storage_key == storage_key)
                    {
                        continue;
                    }
                    entry.start(path.as_deref());
                    entries.push(entry);
                },
                Err(error) => log::warn!("Skipped invalid extension {id}: {error}"),
            }
        }
        Self {
            path,
            entries,
            pages: Default::default(),
        }
    }

    pub fn all(&self) -> &[Entry] {
        &self.entries
    }

    fn save(&self) -> Result<(), String> {
        let snapshots: Vec<_> = self
            .entries
            .iter()
            .map(|entry| Snapshot {
                id: entry.id,
                enabled: entry.enabled,
                pinned: entry.pinned,
                storage_key: entry.storage_key,
                listing: entry.listing.clone(),
                files: &entry.files,
            })
            .collect();
        if crate::store::save(self.path.clone(), &snapshots) {
            Ok(())
        } else {
            Err("Could not save extensions in this profile.".into())
        }
    }

    pub fn check_capacity(&self) -> Result<(), String> {
        if self.entries.len() >= MAX_INSTALLED {
            return Err("This profile already has 16 extensions. Remove one first.".into());
        }
        Ok(())
    }

    /// Called only from the user's directory picker. Show the requested sites
    /// before the separate, explicit Enable action.
    pub fn install(&mut self, directory: &Path) -> Result<(), String> {
        self.check_capacity()?;
        let entry = manifest::read(0, false, |name| manifest::local_file(directory, name))?;
        self.add(entry)
    }

    /// Assign an ID on the UI thread after import. A folder may have been
    /// added or removed while the store request was running.
    pub fn add(&mut self, mut entry: Entry) -> Result<(), String> {
        self.check_capacity()?;
        entry.id = self
            .entries
            .iter()
            .map(|entry| entry.id)
            .max()
            .unwrap_or(0)
            .checked_add(1)
            .ok_or("Could not assign an extension ID.")?;
        if self.entries.iter().any(|old| {
            old.name == entry.name || (entry.listing.is_some() && old.listing == entry.listing)
        }) {
            return Err("This extension or one with the same name is already installed. Remove it before importing a new copy.".into());
        }
        entry.enabled = false;
        if entry.scripted() {
            let mut key = [0; 8];
            aws_lc_rs::rand::fill(&mut key).map_err(|_| "Cannot create extension storage")?;
            entry.storage_key = Some(u64::from_le_bytes(key));
        }
        self.entries.push(entry);
        self.save().inspect_err(|_| {
            self.entries.pop();
        })
    }

    fn index(&self, id: u64) -> Result<usize, String> {
        self.entries
            .iter()
            .position(|entry| entry.id == id)
            .ok_or_else(|| "This extension is no longer installed.".into())
    }

    pub fn set_enabled(&mut self, id: u64, enabled: bool) -> Result<(), String> {
        let index = self.index(id)?;
        if self.entries[index].enabled == enabled {
            return Ok(());
        }
        let old = std::mem::replace(&mut self.entries[index].enabled, enabled);
        self.save()
            .inspect_err(|_| self.entries[index].enabled = old)?;
        let entry = &mut self.entries[index];
        if enabled {
            entry.start(self.path.as_deref());
        } else {
            entry.host = None;
            self.pages.uninstall(entry.storage_key);
        }
        Ok(())
    }

    pub fn set_pinned(&mut self, id: u64, pinned: bool) -> Result<(), String> {
        let index = self.index(id)?;
        let old = std::mem::replace(&mut self.entries[index].pinned, pinned);
        self.save()
            .inspect_err(|_| self.entries[index].pinned = old)
    }

    pub fn remove(&mut self, id: u64) -> Result<(), String> {
        let index = self.index(id)?;
        let entry = self.entries.remove(index);
        if let Err(error) = self.save() {
            self.entries.insert(index, entry);
            return Err(error);
        }
        self.pages.uninstall(entry.storage_key);
        let data = entry.storage_path(self.path.as_deref());
        drop(entry);
        if let Some(path) = data
            && let Err(error) = std::fs::remove_file(path)
            && error.kind() != std::io::ErrorKind::NotFound
        {
            return Err(format!(
                "Extension removed but its data could not be deleted: {error}"
            ));
        }
        Ok(())
    }

    pub fn end_frame(&self) {
        for entry in &self.entries {
            if let Some(host) = &entry.host {
                host.end_frame();
            }
        }
    }

    pub fn css_for(&self, page: &Url, private: bool) -> String {
        let mut css = String::new();
        if private || !regular(page) {
            return css;
        }
        for entry in self.entries.iter().filter(|entry| entry.enabled) {
            for group in &entry.content {
                if group.matches(page) {
                    for file in &group.css {
                        css.push_str(&entry.files[file]);
                        css.push('\n');
                    }
                }
            }
        }
        css
    }

    /// The embedder supplies only subresource requests with a known top page.
    pub fn blocks(&self, page: &Url, request: &Url, private: bool) -> bool {
        !private
            && regular(page)
            && web(request)
            && page != request
            && self.entries.iter().any(|entry| {
                entry.enabled
                    && !entry.network.is_empty()
                    && entry.grants.iter().any(|grant| grant.matches(request))
                    && entry.network.iter().any(|rule| rule.matches(page, request))
            })
    }
}

#[cfg(test)]
mod tests;
