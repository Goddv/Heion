//! Favourites and history, and the file they live in.
//!
//! Both are small enough to keep in memory and write out as one JSON file
//! beside the settings. History is capped rather than pruned by age: a cap is
//! predictable, and nobody wants to discover their history vanished because a
//! date arrived.

use std::collections::HashMap;
use std::sync::Arc;

use jiff::{Timestamp, ZonedDateTime, civil::Date, tz::TimeZone};
use serde::{Deserialize, Serialize};

/// How many visits to keep. Roughly a year of ordinary browsing.
const HISTORY_LIMIT: usize = 20_000;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Favourite {
    pub url: String,
    pub title: String,
}

/// One line on the new tab page's to-do card.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Task {
    pub text: String,
    pub done: bool,
}

/// A site the history has been seen enough of to rank. Built from the visit
/// log rather than stored, so it never disagrees with it.
#[derive(Clone, Debug)]
pub struct Site {
    pub host: String,
    /// The most recent URL on that host, which is what a click opens.
    pub url: String,
    pub title: String,
    pub visits: usize,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Visit {
    pub url: String,
    pub title: String,
    /// Unix seconds. Stored rather than a formatted string so the grouping can
    /// change without rewriting the file.
    pub at: i64,
}

impl Visit {
    pub fn local_time(&self) -> ZonedDateTime {
        local_time(self.at)
    }
}

pub fn local_time(seconds: i64) -> ZonedDateTime {
    time_in(seconds, TimeZone::system())
}

fn time_in(seconds: i64, zone: TimeZone) -> ZonedDateTime {
    Timestamp::new(seconds, 0)
        .unwrap_or(Timestamp::UNIX_EPOCH)
        .to_zoned_datetime(zone)
}

/// How far back a group of visits reaches.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Bucket {
    Today,
    Yesterday,
    ThisWeek,
    ThisMonth,
    Earlier,
}

impl Bucket {
    pub fn label(self) -> &'static str {
        match self {
            Bucket::Today => crate::l10n::text("history-today"),
            Bucket::Yesterday => crate::l10n::text("history-yesterday"),
            Bucket::ThisWeek => crate::l10n::text("history-this-week"),
            Bucket::ThisMonth => crate::l10n::text("history-this-month"),
            Bucket::Earlier => crate::l10n::text("history-older"),
        }
    }
}

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Library {
    pub favourites: Vec<Favourite>,
    pub history: Vec<Visit>,
    /// The new tab page's scratchpad.
    pub note: String,
    /// The new tab page's to-do card.
    pub tasks: Vec<Task>,
    /// Set when something changed and the file needs writing.
    #[serde(skip)]
    dirty: bool,
    /// Most-visited sites, worked out from the history and kept until the
    /// history moves. Twenty thousand visits is not much to walk, but walking
    /// them thirty times a second while the new tab page animates is.
    #[serde(skip)]
    ranked: Vec<Site>,
    /// Whether `ranked` reflects the history as it stands. Not `ranked
    /// .is_empty()`: a history of nothing but addresses with no host in them
    /// ranks to nothing, and that answer is worth keeping too.
    #[serde(skip)]
    ranked_built: bool,
    /// The last history search and its answer. The command bar asks on every
    /// frame it is open, and the answer only changes when the query or the
    /// history does.
    #[serde(skip)]
    searched: Option<(String, Vec<usize>)>,
    /// The last answer of `browse`, with its query, local day and time zone.
    /// The History page asks on every frame, and finding the local day of
    /// each visit is slow.
    #[serde(skip)]
    browsed: Option<(String, Date, TimeZone, Browsed)>,
}

/// Visits by how long ago they were, newest first, as indices into the
/// history. Cheap to clone.
pub type Browsed = Arc<[(Bucket, Vec<usize>)]>;

impl Library {
    pub fn load() -> Self {
        crate::store::load_or_default(path())
    }

    pub fn save(&mut self) {
        if !self.dirty {
            return;
        }
        // Cleared once the bytes are on disk, not before. Clearing first — which
        // is what this did — means a write that fails is never retried: every
        // visit and every favourite since the last good save is gone, and
        // nothing anywhere says so. The flag is the only record that there is
        // still something to write.
        if crate::store::save(path(), self) {
            self.dirty = false;
        }
    }

    pub fn needs_save(&self) -> bool {
        self.dirty
    }

    // ── History

    /// Drop everything worked out from the history, now out of date.
    fn history_moved(&mut self) {
        self.ranked_built = false;
        self.searched = None;
        self.browsed = None;
    }

    /// Visits matching `query`, best first, one per address, as indices into
    /// `self.history` pointing at each address's latest visit.
    ///
    /// An address whose host is the query comes first, then one whose host
    /// starts with it, then one that merely contains it in its address or
    /// title. Within each, addresses visited often and lately come first:
    /// each visit counts for less the older it is, as in Firefox's frecency.
    /// Ages are measured from the newest visit rather than the clock, so the
    /// order holds still while the bar is open. The answer is kept until the
    /// query or the history changes.
    pub fn search(&mut self, query: &str, limit: usize) -> &[usize] {
        let needle = query.trim().to_lowercase();
        let fresh = self
            .searched
            .as_ref()
            .is_some_and(|(asked, _)| *asked == needle);
        if !fresh {
            let hits = if needle.is_empty() {
                Vec::new()
            } else {
                self.rank(&needle)
            };
            self.searched = Some((needle, hits));
        }
        let hits = &self.searched.as_ref().expect("just filled").1;
        &hits[..limit.min(hits.len())]
    }

    fn rank(&self, needle: &str) -> Vec<usize> {
        struct Hit {
            latest: usize,
            closeness: u8,
            score: u32,
        }
        let newest = self.history.last().map_or(0, |visit| visit.at);
        let mut by_url: HashMap<&str, Hit> = HashMap::new();
        for (index, visit) in self.history.iter().enumerate() {
            let closeness = match bare_host(&visit.url) {
                Some(host) if host.eq_ignore_ascii_case(needle) => 3,
                Some(host) if starts_with_folded(host, needle) => 2,
                _ if contains_folded(&visit.url, needle)
                    || contains_folded(&visit.title, needle) =>
                {
                    1
                },
                _ => continue,
            };
            let days = (newest - visit.at).max(0) / 86_400;
            let weight = match days {
                0..=4 => 100,
                5..=14 => 70,
                15..=31 => 50,
                32..=90 => 30,
                _ => 10,
            };
            let hit = by_url.entry(visit.url.as_str()).or_insert(Hit {
                latest: index,
                closeness,
                score: 0,
            });
            hit.latest = index;
            hit.closeness = hit.closeness.max(closeness);
            hit.score += weight;
        }
        let mut hits: Vec<Hit> = by_url.into_values().collect();
        hits.sort_by(|a, b| {
            b.closeness
                .cmp(&a.closeness)
                .then(b.score.cmp(&a.score))
                .then(b.latest.cmp(&a.latest))
        });
        hits.into_iter().map(|hit| hit.latest).collect()
    }

    /// Record a visit, unless it repeats the page already at the top. Servo
    /// reports the URL more than once for a single navigation, and a history
    /// listing full of consecutive duplicates is useless.
    pub fn record(&mut self, url: &str, title: &str, now: i64) {
        if url.is_empty() || crate::state::internal_rest(url).is_some() || url == "about:blank" {
            return;
        }
        if let Some(last) = self.history.last_mut()
            && last.url == url
        {
            // Titles arrive after the URL, so fill it in rather than duplicate.
            if !title.is_empty() && last.title != title {
                last.title = title.to_owned();
                self.dirty = true;
                self.history_moved();
            }
            return;
        }
        self.history.push(Visit {
            url: url.to_owned(),
            title: title.to_owned(),
            at: now,
        });
        if self.history.len() > HISTORY_LIMIT {
            let excess = self.history.len() - HISTORY_LIMIT;
            self.history.drain(..excess);
        }
        self.dirty = true;
        self.history_moved();
    }

    /// Titles can arrive well after navigating, including from background
    /// tabs. They must neither count as visits nor undo a history deletion.
    pub fn update_title(&mut self, url: &str, title: &str) {
        if let Some(visit) = self.history.iter_mut().rev().find(|visit| visit.url == url)
            && !title.is_empty()
            && visit.title != title
        {
            visit.title = title.to_owned();
            self.dirty = true;
            self.history_moved();
        }
    }

    pub fn forget(&mut self, index: usize) {
        if index < self.history.len() {
            self.history.remove(index);
            self.dirty = true;
            self.history_moved();
        }
    }

    pub fn clear_history(&mut self) {
        self.history.clear();
        self.dirty = true;
        self.history_moved();
    }

    /// The sites visited most, newest URL each, best first.
    ///
    /// Grouped by host: twenty visits to twenty pages of one site is one site
    /// worth a tile, not twenty. Recomputed only when the history has moved.
    pub fn top_sites(&mut self, limit: usize) -> &[Site] {
        if !self.ranked_built {
            self.ranked_built = true;
            let mut order: Vec<String> = Vec::new();
            let mut by_host: HashMap<String, Site> = HashMap::new();
            for visit in &self.history {
                let Some(host) = host_of(&visit.url) else {
                    continue;
                };
                match by_host.get_mut(&host) {
                    Some(site) => {
                        site.visits += 1;
                        // Later visits win: the newest URL is the live one, and
                        // the title arrives after the URL does.
                        site.url = visit.url.clone();
                        if !visit.title.is_empty() {
                            site.title = visit.title.clone();
                        }
                    },
                    None => {
                        order.push(host.clone());
                        by_host.insert(
                            host.clone(),
                            Site {
                                host,
                                url: visit.url.clone(),
                                title: visit.title.clone(),
                                visits: 1,
                            },
                        );
                    },
                }
            }
            let mut ranked: Vec<Site> = order
                .into_iter()
                .filter_map(|host| by_host.remove(&host))
                .collect();
            // A stable sort, so a tie keeps the order the history put them in:
            // the site seen more recently comes first.
            ranked.sort_by_key(|site| std::cmp::Reverse(site.visits));
            self.ranked = ranked;
        }
        &self.ranked[..limit.min(self.ranked.len())]
    }

    /// History newest first, filtered by `query`, grouped into buckets in the
    /// order they should be shown. Indices are into `self.history`, so a row
    /// can be removed without a second lookup. The answer is kept until the
    /// query, the history, the day or the time zone changes.
    pub fn browse(&mut self, query: &str, now: i64) -> Browsed {
        self.browse_in(query, now, TimeZone::system())
    }

    fn browse_in(&mut self, query: &str, now: i64, zone: TimeZone) -> Browsed {
        let needle = query.trim().to_lowercase();
        let today = time_in(now, zone.clone()).date();
        if let Some((asked, day, previous_zone, groups)) = &self.browsed
            && *asked == needle
            && *day == today
            && *previous_zone == zone
        {
            return groups.clone();
        }
        let groups = self.group_by_age(&needle, today, &zone);
        self.browsed = Some((needle, today, zone, groups.clone()));
        groups
    }

    fn group_by_age(&self, needle: &str, today: Date, zone: &TimeZone) -> Browsed {
        let mut grouped: HashMap<Bucket, Vec<usize>> = HashMap::new();
        for (index, visit) in self.history.iter().enumerate().rev() {
            if !needle.is_empty()
                && !contains_folded(&visit.url, needle)
                && !contains_folded(&visit.title, needle)
            {
                continue;
            }
            let when = time_in(visit.at, zone.clone()).date();
            let days = today.duration_since(when).as_secs() / 86_400;
            let bucket = if days <= 0 {
                Bucket::Today
            } else if days == 1 {
                Bucket::Yesterday
            } else if days < 7 {
                Bucket::ThisWeek
            } else if when.year() == today.year() && when.month() == today.month() {
                Bucket::ThisMonth
            } else {
                Bucket::Earlier
            };
            grouped.entry(bucket).or_default().push(index);
        }

        [
            Bucket::Today,
            Bucket::Yesterday,
            Bucket::ThisWeek,
            Bucket::ThisMonth,
            Bucket::Earlier,
        ]
        .into_iter()
        .filter_map(|bucket| grouped.remove(&bucket).map(|rows| (bucket, rows)))
        .collect()
    }

    /// How many pages were visited today and on the `days` before it.
    pub fn visits_within(&self, days: i64, now: i64) -> usize {
        let start = local_time(now)
            .date()
            .checked_sub(jiff::Span::new().days(days))
            .and_then(|date| date.to_zoned_datetime(TimeZone::system()))
            .map_or(i64::MIN, |start| start.timestamp().as_second());
        // Newest last, so this only walks the visits it counts.
        self.history
            .iter()
            .rev()
            .take_while(|visit| visit.at >= start)
            .count()
    }

    // ── Favourites

    pub fn is_favourite(&self, url: &str) -> bool {
        self.favourites.iter().any(|entry| entry.url == url)
    }

    /// Returns true if the page is a favourite afterwards.
    pub fn toggle_favourite(&mut self, url: &str, title: &str) -> bool {
        self.dirty = true;
        if let Some(at) = self.favourites.iter().position(|entry| entry.url == url) {
            self.favourites.remove(at);
            return false;
        }
        self.favourites.push(Favourite {
            url: url.to_owned(),
            title: if title.is_empty() {
                url.to_owned()
            } else {
                title.to_owned()
            },
        });
        true
    }

    pub fn rename_favourite(&mut self, url: &str, title: &str) {
        if let Some(entry) = self.favourites.iter_mut().find(|entry| entry.url == url) {
            entry.title = title.to_owned();
            self.dirty = true;
        }
    }

    pub fn add_task(&mut self, text: &str) -> bool {
        let text = text.trim();
        if text.is_empty() {
            return false;
        }
        self.tasks.push(Task {
            text: text.to_owned(),
            done: false,
        });
        self.dirty = true;
        true
    }

    pub fn edit_task(&mut self, index: usize, remove: bool) {
        if let Some(task) = self.tasks.get_mut(index) {
            if remove {
                self.tasks.remove(index);
            } else {
                task.done = !task.done;
            }
            self.dirty = true;
        }
    }

    pub fn remove_favourite(&mut self, url: &str) {
        self.favourites.retain(|entry| entry.url != url);
        self.dirty = true;
    }
}

/// The host part of a URL, lowercased and without a leading `www.` — what
/// makes two addresses read as the same site.
/// The host of an address, without `www.`, found by slicing rather than
/// parsing: the search runs over every visit on each keystroke.
fn bare_host(url: &str) -> Option<&str> {
    let rest = &url[url.find("://")? + 3..];
    let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let authority = &rest[..end];
    let host = authority
        .rsplit_once('@')
        .map_or(authority, |(_, host)| host);
    let host = match host.rfind(':') {
        Some(colon) if !host.ends_with(']') => &host[..colon],
        _ => host,
    };
    let host = if host.len() > 4
        && host
            .get(..4)
            .is_some_and(|start| start.eq_ignore_ascii_case("www."))
    {
        &host[4..]
    } else {
        host
    };
    (!host.is_empty()).then_some(host)
}

/// Whether `haystack` contains `needle`, which is already lowercase, without
/// allocating when the haystack is ASCII.
pub fn contains_folded(haystack: &str, needle: &str) -> bool {
    if needle.is_empty() {
        return true;
    }
    if !haystack.is_ascii() || !needle.is_ascii() {
        return haystack.to_lowercase().contains(needle);
    }
    haystack
        .as_bytes()
        .windows(needle.len())
        .any(|window| window.eq_ignore_ascii_case(needle.as_bytes()))
}

fn starts_with_folded(haystack: &str, needle: &str) -> bool {
    haystack
        .get(..needle.len())
        .is_some_and(|start| start.eq_ignore_ascii_case(needle))
        || (!haystack.is_ascii() && haystack.to_lowercase().starts_with(needle))
}

fn host_of(url: &str) -> Option<String> {
    let host = url::Url::parse(url).ok()?.host_str()?.to_lowercase();
    Some(host.strip_prefix("www.").unwrap_or(&host).to_owned())
}

fn path() -> Option<std::path::PathBuf> {
    Some(crate::settings::data_dir()?.join("library.json"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn library(visits: &[(&str, &str, i64)]) -> Library {
        let mut library = Library::default();
        for (url, title, at) in visits {
            library.record(url, title, *at);
        }
        library
    }

    fn urls(library: &mut Library, query: &str) -> Vec<String> {
        let hits = library.search(query, 10).to_vec();
        hits.into_iter()
            .map(|index| library.history[index].url.clone())
            .collect()
    }

    const DAY: i64 = 86_400;

    #[test]
    fn search_ranks_the_host_named_above_a_mention() {
        let mut library = library(&[
            ("https://github.com/", "GitHub", 0),
            ("https://blog.example/git", "Git tips", DAY),
            ("https://www.git.com/", "Git", 2 * DAY),
            ("https://example.org/", "Nothing", 3 * DAY),
        ]);
        assert_eq!(
            urls(&mut library, "git.com"),
            ["https://www.git.com/"],
            "www. is not part of the host for matching"
        );
        assert_eq!(
            urls(&mut library, "Git"),
            [
                "https://www.git.com/",
                "https://github.com/",
                "https://blog.example/git"
            ],
        );
    }

    #[test]
    fn search_prefers_addresses_visited_often_and_lately() {
        let mut library = library(&[
            ("https://a.example/old", "Old", 0),
            ("https://a.example/often", "Often", 100 * DAY),
            ("https://a.example/x", "", 100 * DAY + 1),
            ("https://a.example/often", "Often", 101 * DAY),
            ("https://a.example/recent", "Recent", 102 * DAY),
        ]);
        let order = urls(&mut library, "a.exam");
        assert_eq!(order[0], "https://a.example/often");
        assert_eq!(order.last().unwrap(), "https://a.example/old");
        assert_eq!(order.len(), 4, "one row per address");
    }

    #[test]
    fn background_titles_never_reorder_or_resurrect_history() {
        let mut library = Library::default();
        let first = "https://first.example/";
        library.record(first, "", 1);
        library.record("https://second.example/", "Two", 2);
        assert!(library.search("One", 5).is_empty());
        library.update_title(first, "One");
        assert_eq!(library.search("One", 5), &[0]);
        assert_eq!(library.history.len(), 2);
        assert_eq!(library.history[0].at, 1);
        library.clear_history();
        library.update_title(first, "Unread");
        assert!(library.history.is_empty());
    }

    #[test]
    fn search_is_kept_until_the_history_moves() {
        let mut library = library(&[("https://one.example/", "One", 0)]);
        assert_eq!(urls(&mut library, "example").len(), 1);
        library.record("https://two.example/", "Two", DAY);
        assert_eq!(urls(&mut library, "example").len(), 2);
        library.clear_history();
        assert!(urls(&mut library, "example").is_empty());
        assert!(library.search("  ", 10).is_empty());
    }

    #[test]
    fn browsing_is_answered_again_after_a_change() {
        let now = 1_700_000_000;
        let mut library = library(&[
            ("https://a.example/", "Alpha", now - 40 * 86_400),
            ("https://b.example/", "Beta", now - 60),
        ]);
        let groups = library.browse("", now);
        assert_eq!(groups[0], (Bucket::Today, vec![1]));
        assert_eq!(groups[1], (Bucket::Earlier, vec![0]));
        assert_eq!(
            library.browse("ALPHA", now)[..],
            [(Bucket::Earlier, vec![0])]
        );
        assert_eq!(library.visits_within(0, now), 1);
        assert_eq!(library.visits_within(60, now), 2);
        library.forget(0);
        assert!(library.browse("alpha", now).is_empty());
        // The same visit is yesterday's once the day has passed.
        assert_eq!(library.browse("", now + 86_400)[0].0, Bucket::Yesterday);
    }

    #[test]
    fn changing_zones_can_move_a_visit_to_yesterday_on_the_same_day() {
        let now = DAY + 12 * 3600;
        let mut library = library(&[("https://a.example/", "Alpha", DAY + 3600)]);
        assert_eq!(
            library.browse_in("", now, TimeZone::UTC)[0].0,
            Bucket::Today
        );
        let west = TimeZone::fixed(jiff::tz::offset(-7));
        assert_eq!(library.browse_in("", now, west)[0].0, Bucket::Yesterday);
    }

    #[test]
    fn bare_host_slices_the_authority() {
        assert_eq!(bare_host("https://www.Example.com/a"), Some("Example.com"));
        assert_eq!(bare_host("http://user:pw@host:8080/?q"), Some("host"));
        assert_eq!(bare_host("http://[::1]:8080/"), Some("[::1]"));
        assert_eq!(bare_host("https://日本.jp"), Some("日本.jp"));
        assert_eq!(bare_host("about:blank"), None);
        assert_eq!(bare_host("file:///tmp/x"), None);
    }

    #[test]
    fn folded_matching_ignores_case_without_allocating_for_ascii() {
        assert!(contains_folded("Hello World", "o w"));
        assert!(!contains_folded("Hello", "help"));
        assert!(contains_folded("ÉCOLE Été", "été"));
        assert!(starts_with_folded("GitHub.com", "git"));
        assert!(!starts_with_folded("gi", "git"));
    }
}
