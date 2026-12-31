//! Strict import. Refuse an unsupported condition instead of dropping a
//! restriction and silently applying the extension more broadly.
use std::collections::BTreeSet;
use std::fs;
use std::io::Read;
use std::path::Path;

use serde::Deserialize;
use url::Url;

use super::scope::{Pattern, at_or_below, domain};
use super::{Entry, Files, action, css, package};

pub(super) const MAX_BYTES: usize = 256 * 1024;
pub(super) const MAX_FILES: usize = 32;
const MAX_PATTERNS: usize = 64;
const MAX_RULES: usize = 256;

#[derive(Deserialize)]
enum Timing {
    #[serde(rename = "document_start")]
    Start,
    #[serde(rename = "document_end")]
    End,
    #[serde(rename = "document_idle")]
    Idle,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Manifest {
    manifest_version: u8,
    name: String,
    version: String,
    #[serde(default)]
    default_locale: Option<String>,
    #[serde(rename = "description")]
    _description: Option<String>,
    icons: Option<action::Icons>,
    action: Option<action::Definition>,
    browser_action: Option<action::Definition>,
    background: Option<package::Background>,
    // Store metadata has no effect on access. In particular we never
    // fetch a manifest-supplied homepage or update URL.
    #[serde(rename = "browser_specific_settings")]
    _browser_settings: Option<serde::de::IgnoredAny>,
    #[serde(rename = "update_url")]
    _update_url: Option<String>,
    #[serde(rename = "homepage_url")]
    _homepage: Option<String>,
    #[serde(rename = "author")]
    _author: Option<String>,
    #[serde(default)]
    permissions: Vec<String>,
    #[serde(default)]
    host_permissions: Vec<String>,
    #[serde(default)]
    content_scripts: Vec<ContentScript>,
    declarative_net_request: Option<Rulesets>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ContentScript {
    matches: Vec<String>,
    #[serde(default)]
    exclude_matches: Vec<String>,
    #[serde(default)]
    css: Vec<String>,
    #[serde(default)]
    js: Vec<String>,
    world: Option<String>,
    #[serde(rename = "run_at")]
    timing: Option<Timing>,
    #[serde(default)]
    all_frames: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Rulesets {
    rule_resources: Vec<Resource>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Resource {
    id: String,
    enabled: bool,
    path: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct StaticRule {
    id: u32,
    priority: Option<u32>,
    action: Action,
    condition: Condition,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Action {
    #[serde(rename = "type")]
    kind: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Condition {
    request_domains: Option<Vec<String>>,
    initiator_domains: Option<Vec<String>>,
    url_filter: Option<String>,
}

#[derive(Debug)]
pub(super) struct Rule {
    targets: Vec<String>,
    initiators: Vec<String>,
}

impl Rule {
    pub fn matches(&self, page: &Url, request: &Url) -> bool {
        let matches_host = |url: &Url, domains: &[String]| {
            url.host_str()
                .is_some_and(|host| domains.iter().any(|d| at_or_below(host, d)))
        };
        matches_host(request, &self.targets)
            && (self.initiators.is_empty() || matches_host(page, &self.initiators))
    }
}

#[derive(Debug)]
pub(super) struct Content {
    include: Vec<Pattern>,
    exclude: Vec<Pattern>,
    pub css: Vec<String>,
    pub js: Vec<String>,
    pub early: bool,
    pub frames: bool,
}

impl Content {
    pub fn matches(&self, page: &Url) -> bool {
        self.include.iter().any(|p| p.matches(page))
            && !self.exclude.iter().any(|p| p.matches(page))
    }
}

pub(super) fn file_name(name: &str, suffix: &str) -> Result<(), String> {
    if name.len() > 240
        || !name.ends_with(suffix)
        || name.split('/').any(|part| {
            part.is_empty()
                || part.starts_with('.')
                || part.ends_with('.')
                || !part
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || b"-_.".contains(&c))
        })
    {
        return Err(format!(
            "Use a relative {suffix} file inside the extension folder."
        ));
    }
    Ok(())
}

pub(super) fn local_file(directory: &Path, name: &str) -> Result<String, String> {
    let mut path = directory.to_owned();
    for piece in std::iter::once("").chain(name.split('/')) {
        if !piece.is_empty() {
            path.push(piece);
        }
        let meta = fs::symlink_metadata(&path).map_err(|e| format!("Cannot open {name}: {e}"))?;
        #[cfg(windows)]
        {
            use std::os::windows::fs::MetadataExt;
            if meta.file_attributes() & 0x400 != 0 {
                return Err("Extensions cannot use Windows reparse points.".into());
            }
        }
        if meta.is_symlink() || !(meta.is_dir() || meta.is_file()) {
            return Err("Extensions cannot use linked or special files.".into());
        }
    }
    let mut data = Vec::new();
    fs::File::open(&path)
        .and_then(|f| f.take(MAX_BYTES as u64 + 1).read_to_end(&mut data))
        .map_err(|e| format!("Cannot read {name}: {e}"))?;
    snapshot_file(name, data)
}

/// Keep the profile format text-only. Only a selected toolbar PNG can be binary.
pub(super) fn snapshot_file(name: &str, data: Vec<u8>) -> Result<String, String> {
    if name.ends_with(".png") {
        use base64::Engine;
        Ok(base64::engine::general_purpose::STANDARD.encode(data))
    } else {
        String::from_utf8(data).map_err(|_| format!("Cannot read {name} as UTF-8."))
    }
}

fn rule_list(source: &str, grants: &[Pattern], rules: &mut Vec<Rule>) -> Result<(), String> {
    let raw: Vec<StaticRule> = serde_json::from_str(source)
        .map_err(|e| format!("Unsupported static request rule: {e}"))?;
    if raw.is_empty() || rules.len() + raw.len() > MAX_RULES {
        return Err("Provide 1 to 256 static rules across all rule files.".into());
    }
    let mut ids = BTreeSet::new();
    for rule in raw {
        if rule.id == 0
            || !ids.insert(rule.id)
            || rule.priority == Some(0)
            || rule.action.kind != "block"
        {
            return Err("Only block actions with unique positive rule IDs and positive priorities are supported.".into());
        }
        let condition = rule.condition;
        let targets = match (condition.request_domains, condition.url_filter) {
            (Some(list), None) => list,
            (None, Some(filter)) => vec![
                filter
                    .strip_prefix("||")
                    .and_then(|v| v.strip_suffix('^'))
                    .ok_or("Only ||domain.example^ URL filters are supported.")?
                    .to_owned(),
            ],
            _ => {
                return Err(
                    "Each block rule requires requestDomains or one ||domain.example^ filter."
                        .into(),
                );
            },
        };
        if targets.is_empty()
            || condition
                .initiator_domains
                .as_ref()
                .is_some_and(Vec::is_empty)
        {
            return Err("Domain lists cannot be empty.".into());
        }
        let initiators = condition.initiator_domains.unwrap_or_default();
        for host in targets.iter().chain(&initiators) {
            domain(host)?;
        }
        if targets
            .iter()
            .any(|host| !grants.iter().any(|grant| grant.permits_host(host)))
        {
            return Err("Every blocked domain needs a matching host_permissions entry.".into());
        }
        rules.push(Rule {
            targets,
            initiators,
        });
    }
    Ok(())
}

pub(super) fn read(
    id: u64,
    enabled: bool,
    mut read_file: impl FnMut(&str) -> Result<String, String>,
) -> Result<Entry, String> {
    let mut files = Files::new();
    let mut remaining = MAX_BYTES;
    let mut load = |name: &str, suffix: &str| -> Result<String, String> {
        file_name(name, suffix)?;
        // A popup and worker can share code. Capture their first approved
        // copy exactly once, including cycles in the module graph.
        if matches!(suffix, ".js" | ".mjs" | ".css" | ".png")
            && let Some(source) = files.get(name)
        {
            return Ok(source.clone());
        }
        if files.len() == MAX_FILES {
            return Err("Choose an extension using at most 32 files.".into());
        }
        let source = read_file(name)?;
        remaining = remaining
            .checked_sub(source.len())
            .ok_or("Extension files must total at most 256 KiB.")?;
        if files.insert(name.to_owned(), source.clone()).is_some() {
            return Err(format!("Repeated file reference: {name}."));
        }
        Ok(source)
    };
    let json = load("manifest.json", ".json")?;
    let manifest: Manifest = serde_json::from_str(&json)
        .map_err(|error| format!("Unsupported manifest.json. {error}"))?;
    let mv = manifest.manifest_version;
    if !matches!(mv, 2 | 3) {
        return Err("Only Manifest V2 and V3 are supported.".into());
    }
    let catalog = super::i18n::load(manifest.default_locale.as_deref(), &mut load)?;
    let localized = super::i18n::expand(&manifest.name, &catalog)?;
    let name = localized.trim();
    let version = &manifest.version;
    if name.is_empty()
        || name.len() > 100
        || name.chars().any(|c| {
            c.is_control() || matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
        })
        || version.split('.').count() > 4
        || version.split('.').any(|part| {
            part.is_empty()
                || part.len() > 5
                || !part.bytes().all(|c| c.is_ascii_digit())
                || part.parse::<u16>().is_err()
        })
    {
        return Err("Provide a short extension name and a numeric version such as 1.0.".into());
    }
    if mv == 2
        && (!manifest.host_permissions.is_empty() || manifest.declarative_net_request.is_some())
    {
        return Err("Use permissions for V2 site access. Static rules require Manifest V3.".into());
    }
    let mut hosts = manifest.host_permissions;
    let mut program = package::Program::default();
    let mut static_rules = false;
    let mut tabs = false;
    let mut active_tab = false;
    let mut scripting = false;
    for permission in manifest.permissions {
        match permission.as_str() {
            "tabs" => tabs = true,
            "scripting" if mv == 3 => scripting = true,
            "activeTab" => active_tab = true,
            "storage" => program.storage = true,
            "alarms" => program.alarms = true,
            "declarativeNetRequest" | "declarativeNetRequestWithHostAccess"
                if mv == 3 && !static_rules =>
            {
                static_rules = true;
            },
            _ if mv == 2 && permission.contains("://") => hosts.push(permission),
            _ => return Err(format!("Unsupported extension permission: {permission:?}")),
        }
    }
    if scripting && !active_tab {
        return Err("Script actions require activeTab access.".into());
    }
    let invoke = active_tab && (mv == 2 || scripting);
    if static_rules != manifest.declarative_net_request.is_some() {
        return Err(
            "Static rules require a declarativeNetRequest permission and a ruleset.".into(),
        );
    }
    let mut patterns = hosts.len();
    let grants: Vec<_> = hosts
        .iter()
        .map(|s| Pattern::parse(s, true))
        .collect::<Result<_, _>>()?;
    let mut hosts: BTreeSet<_> = hosts.into_iter().collect();
    let mut content = Vec::new();
    let mut styles = 0;
    for group in manifest.content_scripts {
        if group.matches.is_empty()
            || group.css.is_empty() && group.js.is_empty()
            || group
                .world
                .as_deref()
                .is_some_and(|world| world != "ISOLATED")
            || group.all_frames && !group.css.is_empty()
        {
            return Err(
                "Use isolated scripts with explicit web matches. Styles run on the top page only."
                    .into(),
            );
        }
        if group.js.len() > MAX_FILES || group.css.len() > MAX_FILES {
            return Err("Too many files in a content script.".into());
        }
        patterns += group.matches.len() + group.exclude_matches.len();
        let mut include = Vec::new();
        for raw in group.matches {
            let pattern = Pattern::parse(&raw, false)?;
            if !grants.is_empty() && !grants.iter().any(|g| g.covers(&pattern)) {
                return Err(format!(
                    "The site match {raw} is outside the requested host permissions."
                ));
            }
            hosts.insert(raw);
            include.push(pattern);
        }
        let exclude = group
            .exclude_matches
            .iter()
            .map(|s| Pattern::parse(s, false))
            .collect::<Result<_, _>>()?;
        for file in &group.css {
            let source = load(file, ".css")?;
            css::validate(&source).map_err(|reason| format!("{file}: {reason}"))?;
        }
        let js = group
            .js
            .iter()
            .map(|name| {
                let path = package::script_path("manifest.json", name)?;
                load(
                    &path,
                    if path.ends_with(".mjs") {
                        ".mjs"
                    } else {
                        ".js"
                    },
                )?;
                Ok::<_, String>(path)
            })
            .collect::<Result<Vec<_>, _>>()?;
        styles += group.css.len();
        content.push(Content {
            include,
            exclude,
            css: group.css,
            js,
            early: matches!(group.timing, Some(Timing::Start)),
            frames: group.all_frames,
        });
    }
    if patterns > MAX_PATTERNS {
        return Err("Use at most 64 site patterns.".into());
    }
    let mut network = Vec::new();
    if let Some(spec) = manifest.declarative_net_request {
        let mut ids = BTreeSet::new();
        if spec.rule_resources.is_empty() || grants.is_empty() {
            return Err("Static rules require a file and specific host_permissions.".into());
        }
        for file in spec.rule_resources {
            if !file.enabled || file.id.is_empty() || !ids.insert(file.id) {
                return Err("Provide enabled static rulesets with unique IDs.".into());
            }
            rule_list(&load(&file.path, ".json")?, &grants, &mut network)?;
        }
    }
    let ((3, definition, None) | (2, None, definition)) =
        (mv, manifest.action, manifest.browser_action)
    else {
        return Err("Use action in Manifest V3 or browser_action in V2.".into());
    };
    if let Some(background) = manifest.background {
        program.set_background(mv, background, &mut load)?;
    }
    if program.alarms && program.background.is_empty() {
        return Err("Alarms require a background script.".into());
    }
    let mut action = action::read(definition, manifest.icons, &mut program, &mut load)?;
    let icon_paths = program.snapshot_scripts(&mut load)?;
    if let Some(action) = &mut action {
        action.snapshot_icons(icon_paths, &mut load);
    }
    if content.is_empty()
        && network.is_empty()
        && action.as_ref().is_none_or(|a| a.popup.is_empty())
        && program.background.is_empty()
        && program.popup.is_empty()
    {
        return Err(
            "No supported styles, block rules, background scripts or toolbar popup were found."
                .into(),
        );
    }
    if invoke {
        package::invocation_files(&mut files, &mut read_file, &mut remaining)?;
    }
    Ok(Entry {
        id,
        listing: None,
        action,
        program,
        tabs,
        active_tab,
        invoke,
        catalog,
        host: None,
        storage_key: None,
        pinned: false,
        enabled,
        name: name.into(),
        version: version.clone(),
        manifest_version: mv,
        hosts: hosts.into_iter().collect(),
        styles,
        rules: network.len(),
        content,
        grants,
        network,
        files,
    })
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn script_snapshots_are_disabled_and_revalidated_without_rereading_the_folder() {
        for (mv, action, background) in [
            (
                2,
                "browser_action",
                json!({"scripts":["worker.js"], "persistent":false}),
            ),
            (3, "action", json!({"service_worker":"worker.js"})),
        ] {
            let manifest = json!({
                "manifest_version":mv, "name":"Test", "version":"1",
                "permissions":["storage", "alarms"],
                "background":background,
                action:{"default_popup":"popup.html"},
            });
            let mut files = Files::from([
                ("manifest.json".into(), manifest.to_string()),
                ("worker.js".into(), "importScripts('lib/event.js');".into()),
                ("lib/event.js".into(), "importScripts('shared.js');".into()),
                ("shared.js".into(), "const step = 1;".into()),
                (
                    "popup.html".into(),
                    "<button id=add>+</button><script src='shared.js'></script>".into(),
                ),
            ]);
            let entry = read(1, false, |path| {
                files
                    .remove(path)
                    .ok_or_else(|| format!("Repeated read of {path}"))
            })
            .unwrap();
            assert!(files.is_empty());
            assert!(!entry.enabled && !entry.pinned && entry.host.is_none());
            assert!(entry.hosts.is_empty());
            assert!(entry.program.alarms && entry.program.storage);
            assert_eq!(entry.program.background, ["worker.js"]);
            assert_eq!(entry.program.popup, ["shared.js"]);
            let mut snapshot = entry.files;
            let load = |files: &Files| {
                read(1, false, |path| {
                    files
                        .get(path)
                        .cloned()
                        .ok_or_else(|| format!("Missing {path}"))
                })
            };
            assert!(load(&snapshot).is_ok());
            snapshot.remove("lib/event.js");
            assert!(load(&snapshot).is_err());
        }
    }

    #[test]
    fn scripted_popup_permissions_stay_explicit() {
        let mut manifest = json!({
            "manifest_version":3, "name":"Test", "version":"1",
            "action":{"default_popup":"popup.html"},
        });
        let import = |manifest: &serde_json::Value| {
            read(1, false, |path| match path {
                "manifest.json" => Ok(manifest.to_string()),
                "popup.html" => Ok("<script src='popup.js'></script>".into()),
                "popup.js" => Ok("void 0".into()),
                _ => Err("Missing file".into()),
            })
        };
        let entry = import(&manifest).unwrap();
        assert!(!entry.program.storage && !entry.program.alarms);
        for permission in ["alarms", "cookies", "scripting", "declarativeNetRequest"] {
            manifest["permissions"] = json!(["storage", permission]);
            assert!(import(&manifest).is_err(), "{permission}");
        }
    }
}
