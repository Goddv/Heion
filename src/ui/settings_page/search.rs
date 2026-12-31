//! Search only the labels and translations available on this system.
//! Never index a profile's history, logins or other personal data.
use super::{NativeGlass, SettingsSection, UiAction, tr};
use SettingsSection::*;

#[derive(Clone, Copy)]
pub(super) struct Task {
    pub section: SettingsSection,
    pub key: &'static str,
    path: &'static str,
    keywords: Option<&'static str>,
    related: &'static [&'static str],
}

macro_rules! task {
    (@alias) => { None };
    (@alias $name:literal) => { Some(concat!("settings-keywords-", $name)) };
    ($section:ident, $path:literal, $key:literal $(, $aliases:literal)? $(; $($extra:literal),+)? ) => {
        Task { section: $section, path: $path, key: $key,
            keywords: task!(@alias $($aliases)?),
            related: &[$($($extra),+)?] }
    };
}

const TASKS: &[Task] = &[
    task!(Profiles, "profiles/manage", "profiles-title", "profiles"; "profiles-rename","profiles-remove"),
    task!(Profiles, "profiles/add", "profiles-new-name"; "profiles-add"),
    task!(Profiles, "bookmarks", "settings-bookmarks", "bookmarks"),
    task!(Profiles, "reset", "settings-reset-heion", "reset"; "settings-restore-defaults","settings-erase-everything"),
    task!(General, "search", "settings-search-engine", "engine"),
    task!(General, "language", "ui-language"),
    task!(General, "trackpad", "settings-trackpad", "gestures"; "settings-pull-to-refresh"),
    task!(General, "downloads", "settings-saving-files", "downloads"; "settings-save-files-without-asking-where"),
    task!(General, "downloads/folder", "settings-download-folder", "downloads"; "settings-download-folder-change"),
    task!(General, "quiet-mode", "settings-quiet-summary"; "settings-quiet-mode"),
    task!(NewTab, "newtab/open", "settings-new-tabs"; "settings-open-with","settings-heion-page"),
    task!(NewTab, "homepage", "settings-homepage", "home"),
    task!(NewTab, "widgets", "newtab-customize-widgets"),
    task!(NewTab, "backdrop", "newtab-backdrop", "wallpaper"; "newtab-match-window","newtab-wallpaper-horizon"),
    task!(
        NewTab,
        "backdrop/animation",
        "newtab-wallpaper-animate",
        "animate"
    ),
    task!(Appearance, "theme", "common-theme"; "theme-light","theme-dark"),
    task!(Appearance, "base", "settings-base"; "settings-base-note","base-basic","base-neutral"),
    task!(Appearance, "accent", "settings-accent-colour", "accent"; "theme-system-accent"),
    task!(Appearance, "spaces", "settings-spaces", "space"; "settings-take-the-accent-from-the-active-workspace"),
    task!(Appearance, "motion", "settings-motion", "motion"; "settings-animation-speed"),
    task!(Appearance, "frame", "settings-page-frame", "frame"; "settings-outline-around-content","settings-shadow-around-content","settings-gap-around-the-content"),
    task!(Sidebar, "layout", "layout-customize", "layout"; "settings-show-forward-button","settings-show-reload-button"),
    task!(Sidebar, "sidebar/sections", "layout-sidebar-sections"; "common-favourites","sidebar-pinned-tabs","layout-sidebar-tools"),
    task!(Sidebar, "sidebar/display", "common-sidebar", "sidebar"; "layout-show-site-icons","settings-compact-rows","settings-tab-previews","settings-always-show-tab-close-buttons","settings-show-workspace-tab-counts"),
    task!(Sidebar, "tabs/sleep", "tabs-sleep-title", "sleep"; "tabs-title"),
    task!(Privacy, "data", "browsing-data-title", "data"; "browsing-data-clear"),
    task!(Privacy, "storage", "site-data-title", "storage"),
    task!(Privacy, "history", "chrome-clear-all-history", "history"; "history-clear-button"),
    task!(Passwords, "passwords/logins", "settings-saved-logins", "passwords"; "settings-add-a-login","settings-password"),
    task!(Websites, "blocking", "blocking-title", "blocking"; "blocking-enabled","blocking-exceptions"),
    task!(
        Websites,
        "permissions",
        "site-permissions-title",
        "permissions"
    ),
    task!(Websites, "extensions", "extensions-title", "extensions"; "extensions-load", "extensions-chrome", "extensions-firefox", "extensions-store-url", "extensions-install"),
    task!(
        Websites,
        "protocols",
        "protocol-handlers-title",
        "protocols"
    ),
    task!(Websites, "compatibility", "settings-compatibility", "compatibility"; "settings-present-as-plain-firefox"),
    task!(Websites, "developer", "settings-developer-tools", "developer"; "settings-developer-tools-allow"),
    task!(About, "version", "settings-build-and-engine", "version"),
    task!(About, "updates", "settings-updates-status", "updates"; "updates-title"),
    task!(About, "updates/preferences", "settings-updates-preferences"; "updates-automatic-checks"),
    task!(About, "graphics", "settings-graphics"),
];

impl Task {
    pub(super) fn label(self) -> &'static str {
        tr(if self.key == "settings-updates-status" {
            "updates-title"
        } else {
            self.key
        })
    }
}

pub(crate) fn setting_destination(key: &str) -> Option<SettingsSection> {
    TASKS.iter().find(|t| t.key == key).map(|t| t.section)
}

pub(crate) fn settings_address(path: &str) -> UiAction {
    if let Some(task) = TASKS.iter().find(|t| t.path == path.trim_matches('/')) {
        UiAction::OpenSetting(task.key)
    } else if let Some(section) = SettingsSection::from_path(path) {
        UiAction::OpenSettingsSection(section)
    } else {
        UiAction::OpenSettings
    }
}

fn normalise(text: &str) -> String {
    text.split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(str::to_lowercase)
        .collect::<Vec<_>>()
        .join(" ")
}

struct Entry {
    task: Task,
    title: String,
    aliases: String,
    section: String,
}

// Read the same two choices the Appearance card offers, including older Macs.
fn material_labels(glass: &NativeGlass) -> Option<[&'static str; 2]> {
    if !glass.vibrancy_available || glass.reduce_transparency {
        return None;
    }
    #[cfg(any(target_os = "macos", target_os = "windows"))]
    {
        Some(
            crate::settings::SidebarMaterial::ALL.map(|choice| choice.label(glass.window_backdrop)),
        )
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        None
    }
}

fn index(materials: Option<[&str; 2]>) -> Vec<Entry> {
    TASKS
        .iter()
        .map(|&task| {
            let mut terms = task
                .keywords
                .iter()
                .chain(task.related)
                .map(|&s| tr(s))
                .collect::<Vec<_>>();
            if task.key == "settings-base"
                && let Some([first, second]) = materials
            {
                terms.extend([tr("settings-sidebar-material"), first, second]);
            }
            Entry {
                task,
                title: normalise(task.label()),
                aliases: normalise(&terms.join(" ")),
                section: normalise(task.section.label()),
            }
        })
        .collect()
}

fn rank(query: &str, entries: &[Entry], updates: bool, summaries: bool) -> Vec<Task> {
    let query = normalise(query);
    if query.is_empty() {
        return Vec::new();
    }
    let mut ranked = Vec::new();
    for entry in entries {
        let task = entry.task;
        if (task.key == "settings-updates-preferences" && !updates)
            || (task.key == "settings-quiet-summary" && !summaries)
        {
            continue;
        }
        let score = if entry.title == query {
            0
        } else if entry.title.starts_with(&query)
            || entry.aliases.split_whitespace().any(|term| term == query)
        {
            1
        } else if entry.title.contains(&query) {
            2
        } else if entry.aliases.contains(&query) {
            3
        } else if query
            .split_whitespace()
            .all(|w| entry.title.contains(w) || entry.aliases.contains(w))
        {
            4
        } else if query.split_whitespace().all(|w| {
            entry.title.contains(w) || entry.aliases.contains(w) || entry.section.contains(w)
        }) && query
            .split_whitespace()
            .any(|w| entry.title.contains(w) || entry.aliases.contains(w))
        {
            5
        } else {
            continue;
        };
        ranked.push((score, task));
    }
    ranked.sort_by_key(|(score, _)| *score);
    // A broad section name is one additional destination, never a match
    // for every preference that happens to live in that section.
    for section in SettingsSection::ALL {
        if normalise(section.label()).contains(&query)
            && !ranked.iter().any(|(_, t)| t.section == section)
            && let Some(&task) = TASKS.iter().find(|t| t.section == section)
        {
            ranked.push((6, task));
        }
    }
    ranked.into_iter().map(|(_, task)| task).collect()
}

pub(super) fn find(
    ctx: &egui::Context,
    query: &str,
    updates: bool,
    glass: &NativeGlass,
) -> Vec<Task> {
    if query.trim().is_empty() {
        return Vec::new();
    }
    #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
    let summaries = crate::macos_sheet::summary_available();
    #[cfg(not(all(target_os = "macos", target_arch = "aarch64")))]
    let summaries = false;
    // Reduce Transparency can change the available controls during a search.
    let materials = material_labels(glass);
    let id = egui::Id::unique("settings_index").with((crate::l10n::language(), materials));
    let entries = ctx.data_mut(|d| {
        d.get_temp_mut_or_insert_with(id, || std::sync::Arc::new(index(materials)))
            .clone()
    });
    rank(query, &entries, updates, summaries)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn search_targets_are_unique_and_routes_round_trip() {
        let mut keys = std::collections::HashSet::new();
        for t in TASKS {
            assert!(keys.insert(t.key));
            assert!(matches!(settings_address(t.path),UiAction::OpenSetting(id) if id==t.key));
            for key in [t.key].iter().chain(t.keywords.iter()).chain(t.related) {
                assert_ne!(tr(key), *key);
            }
        }
    }

    #[test]
    fn matches_tasks_without_records_or_unavailable_features() {
        let entries = index(None);
        for (q, key) in [
            ("clear history", "chrome-clear-all-history"),
            ("passwords", "settings-saved-logins"),
            ("pull-to-refresh", "settings-trackpad"),
            ("Wallpaper", "newtab-backdrop"),
            ("Horizon", "newtab-backdrop"),
            ("Match window", "newtab-backdrop"),
            ("Neutral", "settings-base"),
            ("animate wallpaper", "newtab-wallpaper-animate"),
            ("idle tabs", "tabs-sleep-title"),
            ("change download folder", "settings-download-folder"),
            ("devtools", "settings-developer-tools"),
            ("site permissions", "site-permissions-title"),
            ("ad blocker", "blocking-title"),
            ("load unpacked", "extensions-title"),
            ("Chrome Web Store", "extensions-title"),
            ("Firefox Add-ons", "extensions-title"),
            ("install extension", "extensions-title"),
            ("motion", "settings-motion"),
        ] {
            let hits = rank(q, &entries, true, true);
            assert_eq!(hits.first().map(|t| t.key), Some(key), "{q}");
        }
        assert_eq!(rank("passwords", &entries, true, true).len(), 1);
        assert!(rank("example.invalid", &entries, true, true).is_empty());
        for key in ["settings-updates-preferences", "settings-quiet-summary"] {
            assert!(
                !rank(tr(key), &entries, false, false)
                    .iter()
                    .any(|t| t.key == key)
            );
        }
    }

    #[test]
    fn search_follows_the_visible_material_choices_when_capabilities_change() {
        let ctx = egui::Context::default();
        let matches = |glass: &NativeGlass, query| {
            find(&ctx, query, false, glass)
                .iter()
                .any(|task| task.key == "settings-base")
        };
        let mut glass = NativeGlass::default();
        assert!(matches(&glass, "Neutral"));
        for term in [
            "Window material",
            "Frosted",
            "Liquid Glass",
            "Mica",
            "Acrylic",
        ] {
            assert!(!matches(&glass, term), "{term}");
        }
        glass.vibrancy_available = true;
        glass.window_backdrop = true;
        #[cfg(not(any(target_os = "macos", target_os = "windows")))]
        assert!(!matches(&glass, "Window material"));
        #[cfg(any(target_os = "macos", target_os = "windows"))]
        {
            #[cfg(target_os = "macos")]
            let (first, second, older) = ("Frosted", "Liquid Glass", "Glass");
            #[cfg(target_os = "windows")]
            let (first, second, older) = ("Mica", "Acrylic", "Mica");
            assert!(matches(&glass, "Window material"));
            assert!(matches(&glass, first));
            assert!(matches(&glass, second));
            glass.window_backdrop = false;
            assert!(matches(&glass, "Solid"));
            assert!(matches(&glass, older));
            assert!(!matches(&glass, second));
        }
        glass.reduce_transparency = true;
        assert!(!matches(&glass, "Window material"));
        assert!(matches(&glass, "Basic"));
    }
}
