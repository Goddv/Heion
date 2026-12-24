//! The zoom each site was left at, kept in the profile.
//!
//! Servo zooms a web view, not a site: on its own, a tab takes its zoom along
//! to the next site, and a new tab starts again at actual size. Heion keeps
//! the level under the site's name and sets it whenever a page's address
//! changes, so a site looks the same in every tab and on every visit.
//!
//! A private Space starts from the kept levels. What it changes is held in
//! memory only, and goes with the last private Space.

use std::collections::{BTreeMap, HashMap};

use serde::{Deserialize, Serialize};

use crate::site_compat::site_of;

/// Two levels closer than this are the same one. Steps of a tenth do not add
/// up exactly, and each new level lays the page out again.
const SAME: f32 = 0.005;

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
pub struct SiteZoom {
    /// Only sites away from actual size.
    sites: BTreeMap<String, f32>,
    /// What private Spaces chose, actual size included, since a site may be
    /// kept at another level.
    #[serde(skip)]
    private: HashMap<String, f32>,
}

fn path() -> Option<std::path::PathBuf> {
    Some(crate::settings::data_dir()?.join("site-zoom.json"))
}

pub fn same(a: f32, b: f32) -> bool {
    (a - b).abs() < SAME
}

impl SiteZoom {
    pub fn load() -> Self {
        let mut loaded: Self = crate::store::load_or_default(path());
        loaded
            .sites
            .retain(|_, level| level.is_finite() && *level > 0.0);
        loaded
    }

    /// Levels change only when someone zooms, so each is written at once.
    fn save(&self) {
        if !crate::store::save(path(), self) {
            log::warn!("could not save site zoom");
        }
    }

    /// The level for the page at `url`, or `None` where there is no site to
    /// keep one for, such as a local file.
    pub fn level(&self, url: &str, private: bool) -> Option<f32> {
        let site = site_of(url)?;
        let own = private.then(|| self.private.get(&site)).flatten();
        Some(
            own.or_else(|| self.sites.get(&site))
                .copied()
                .unwrap_or(1.0),
        )
    }

    /// Keep `level` for the site at `url`. Returns whether the file on disk
    /// has to change.
    fn set(&mut self, url: &str, level: f32, private: bool) -> bool {
        let Some(site) = site_of(url) else {
            return false;
        };
        let level = (level * 100.0).round() / 100.0;
        if private {
            self.private.insert(site, level);
            return false;
        }
        if same(level, 1.0) {
            self.sites.remove(&site).is_some()
        } else {
            self.sites.insert(site, level) != Some(level)
        }
    }

    pub fn keep(&mut self, url: &str, level: f32, private: bool) {
        if self.set(url, level, private) {
            self.save();
        }
    }

    /// Forget one site, as Privacy settings name it.
    pub fn forget(&mut self, site: &str) {
        let site = site.strip_prefix("www.").unwrap_or(site);
        if self.sites.remove(site).is_some() {
            self.save();
        }
    }

    /// Forget every site: the list says where someone has been.
    pub fn forget_all(&mut self) {
        if !self.sites.is_empty() {
            self.sites.clear();
            self.save();
        }
    }

    pub fn forget_private(&mut self) {
        self.private.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_site_keeps_its_zoom_on_every_page_and_others_stay_at_actual_size() {
        let mut zoom = SiteZoom::default();
        assert!(zoom.set("https://www.example.com/a", 1.0 + 0.1 + 0.1, false));
        assert_eq!(zoom.level("https://example.com/b?c#d", false), Some(1.2));
        assert_eq!(zoom.level("https://other.example/", false), Some(1.0));
        // The same level again is nothing to write.
        assert!(!zoom.set("https://example.com/", 1.2, false));
        assert!(zoom.set("https://example.com/", 1.0, false));
        assert!(zoom.sites.is_empty());
    }

    #[test]
    fn a_page_without_a_site_is_left_alone() {
        let mut zoom = SiteZoom::default();
        for url in ["file:///tmp/a.html", "about:blank", "heion://newtab", ""] {
            assert!(!zoom.set(url, 2.0, false));
            assert_eq!(zoom.level(url, false), None);
        }
    }

    #[test]
    fn a_private_space_reads_the_kept_levels_and_never_adds_to_them() {
        let mut zoom = SiteZoom::default();
        zoom.set("https://example.com/", 1.5, false);
        assert_eq!(zoom.level("https://example.com/", true), Some(1.5));
        assert!(!zoom.set("https://example.com/", 1.0, true));
        assert!(!zoom.set("https://secret.example/", 1.3, true));
        assert_eq!(zoom.level("https://example.com/", true), Some(1.0));
        assert_eq!(zoom.level("https://example.com/", false), Some(1.5));
        assert_eq!(zoom.level("https://secret.example/", false), Some(1.0));
        assert!(!serde_json::to_string(&zoom).unwrap().contains("secret"));
        zoom.forget_private();
        assert_eq!(zoom.level("https://secret.example/", true), Some(1.0));
        assert_eq!(zoom.level("https://example.com/", true), Some(1.5));
    }
}
