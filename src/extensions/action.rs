//! Translate static browser actions to native controls. Scripted actions use
//! the separate extension runtime and its own control model.
//! No extension markup is loaded into a browsing context. Only an explicit
//! click on a displayed HTTPS link can cause a network request.
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::io::Cursor;

use base64::Engine;
use html5ever::tokenizer::{
    BufferQueue, CharacterTokens, StartTag, TagToken, Token, TokenSink, TokenSinkResult, Tokenizer,
    states::RawKind,
};
use serde::Deserialize;
use url::Url;

#[derive(Deserialize)]
#[serde(untagged)]
pub(super) enum Icons {
    Single(String),
    Sizes(BTreeMap<String, String>),
}

impl Icons {
    fn png(&self) -> Option<&str> {
        match self {
            Self::Single(name) => Some(name.as_str()),
            Self::Sizes(sizes) => sizes
                .iter()
                .filter(|(_, file)| file.ends_with(".png"))
                .filter_map(|(size, file)| {
                    Some((size.parse::<u32>().ok()?.abs_diff(32), file.as_str()))
                })
                .min_by_key(|(distance, _)| *distance)
                .map(|(_, file)| file),
        }
        .filter(|file| file.ends_with(".png"))
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Definition {
    default_title: Option<String>,
    default_icon: Option<Icons>,
    default_popup: Option<String>,
}

type Thumbnail = (egui::Id, egui::ColorImage);

#[derive(Debug)]
pub(crate) struct Action {
    pub title: Option<String>,
    icon: Option<Thumbnail>,
    variants: BTreeMap<String, Thumbnail>,
    pub popup: Vec<Item>,
}

/// Browser actions accept both package-root and relative paths. The returned
/// name must still pass package validation before the initial file read.
pub(super) fn icon_path(value: &str) -> &str {
    value
        .strip_prefix('/')
        .or_else(|| value.strip_prefix("./"))
        .unwrap_or(value)
}

impl Action {
    /// Decode once, within the same limits as the manifest icon. A missing
    /// optional asset leaves the action's original artwork in place.
    pub(super) fn snapshot_icons(
        &mut self,
        paths: impl IntoIterator<Item = String>,
        mut load: impl FnMut(&str, &str) -> Result<String, String>,
    ) {
        for path in paths {
            if let Ok(data) = load(&path, ".png")
                && let Some(image) = thumbnail(&data)
            {
                self.variants.insert(path, image);
            }
        }
    }

    /// The worker can choose a prepared image. Never resolve a runtime path
    /// against a package, the disk, a data URI or a remote URL.
    pub(crate) fn icon_for(&self, path: &str) -> Option<&Thumbnail> {
        self.variants.get(icon_path(path)).or(self.icon.as_ref())
    }
}

#[derive(Debug, PartialEq)]
pub(crate) enum Item {
    Heading(String),
    Text(String),
    Link(String, Url),
    Details(String, Vec<Item>),
    Divider,
}

fn thumbnail(data: &str) -> Option<Thumbnail> {
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(data)
        .ok()?;
    let mut reader = image::ImageReader::with_format(Cursor::new(bytes), image::ImageFormat::Png);
    let mut limits = image::Limits::default();
    // Some store extensions provide just one high-resolution master icon.
    // Downsample once and keep the original 4 MiB decoder budget.
    limits.max_image_width = Some(1024);
    limits.max_image_height = Some(1024);
    limits.max_alloc = Some(4 << 20);
    reader.limits(limits);
    let image = reader.decode().ok()?.thumbnail(48, 48).into_rgba8();
    let size = [image.width() as usize, image.height() as usize];
    // An import ID can be reused after uninstall. Hash once, when loading the image.
    let key = egui::Id::unique(("extension-icon", size, image.as_raw()));
    Some((key, egui::ColorImage::from_rgba_unmultiplied(size, &image)))
}

pub(super) fn read(
    definition: Option<Definition>,
    icons: Option<Icons>,
    program: &mut super::package::Program,
    mut load: impl FnMut(&str, &str) -> Result<String, String>,
) -> Result<Option<Action>, String> {
    let icon = definition
        .as_ref()
        .and_then(|d| d.default_icon.as_ref())
        .and_then(Icons::png)
        .or_else(|| icons.as_ref().and_then(Icons::png))
        .and_then(|file| load(icon_path(file), ".png").ok())
        .and_then(|data| thumbnail(&data));
    let mut action = Action {
        icon,
        variants: BTreeMap::new(),
        title: None,
        popup: Vec::new(),
    };
    let declared = definition.is_some();
    if let Some(def) = definition {
        action.title = def
            .default_title
            .filter(|s| !s.trim().is_empty() && s.len() <= 100 && safe_text(s));
        if let Some(file) = def.default_popup.filter(|s| !s.is_empty()) {
            let suffix = if file.ends_with(".htm") {
                ".htm"
            } else {
                ".html"
            };
            let html = load(&file, suffix)?;
            match parse(&html) {
                Ok(items) => action.popup = items,
                Err(_) => program.set_popup(&file, &html)?,
            }
        }
    }
    Ok((declared
        || action.title.is_some()
        || action.icon.is_some()
        || !action.popup.is_empty()
        || program.document.is_some())
    .then_some(action))
}

fn safe_text(text: &str) -> bool {
    !text
        .chars()
        .any(|c| c.is_control() || matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}'))
}

#[derive(Default)]
struct Popup {
    items: Vec<Item>,
    text: String,
    heading: bool,
    link: Option<Url>,
    // Only one level of disclosure is supported.
    details: Option<(String, Vec<Item>)>,
    summary: bool,
    skip: bool,
    invalid: bool,
    count: usize,
}

impl Popup {
    fn push(&mut self, item: Item) {
        self.count += 1;
        if self.count > 40 {
            self.invalid = true;
        } else if let Some((_, body)) = &mut self.details {
            body.push(item);
        } else {
            self.items.push(item);
        }
    }

    fn flush(&mut self) {
        let line = self.text.split_whitespace().collect::<Vec<_>>().join(" ");
        self.text.clear();
        if line.is_empty() {
            return;
        }
        if line.len() > 1024 || !safe_text(&line) {
            self.invalid = true;
        } else if self.summary {
            if let Some((summary, _)) = &mut self.details {
                *summary = line;
            }
        } else if let Some(link) = &self.link {
            self.push(Item::Link(line, link.clone()));
        } else if self.heading {
            self.push(Item::Heading(line));
        } else {
            self.push(Item::Text(line));
        }
    }
}

#[derive(Default)]
struct Sink(RefCell<Popup>);

impl TokenSink for Sink {
    type Handle = ();

    fn process_token(&self, token: Token, _: u64) -> TokenSinkResult<()> {
        let mut p = self.0.borrow_mut();
        if p.invalid {
            return TokenSinkResult::Continue;
        }
        match token {
            CharacterTokens(text) if !p.skip => p.text.push_str(&text),
            TagToken(tag) => {
                let start = tag.kind == StartTag;
                let name = tag.name.as_ref();
                if tag
                    .attrs
                    .iter()
                    .any(|attr| attr.name.local.starts_with("on"))
                {
                    p.invalid = true;
                }
                match name {
                    "title" | "style" => {
                        p.skip = start;
                        if start {
                            return TokenSinkResult::RawData(RawKind::Rawtext);
                        }
                    },
                    "html" | "head" | "body" | "meta" | "link" | "span" | "b" | "i" | "em"
                    | "strong" | "small" | "code" => {},
                    "div" | "p" | "br" | "ul" | "ol" | "li" | "nav" | "section" | "article"
                    | "main" | "footer" | "header" => p.flush(),
                    "hr" => {
                        p.flush();
                        p.push(Item::Divider);
                    },
                    "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => {
                        p.flush();
                        p.heading = start;
                    },
                    "a" => {
                        p.flush();
                        if start {
                            p.link = tag
                                .attrs
                                .iter()
                                .find(|attr| &*attr.name.local == "href")
                                .filter(|attr| attr.value.len() <= 2048)
                                .and_then(|attr| Url::parse(&attr.value).ok())
                                .filter(|url| {
                                    url.scheme() == "https"
                                        && url.has_host()
                                        && url.username().is_empty()
                                        && url.password().is_none()
                                });
                            p.invalid |= p.link.is_none();
                        } else {
                            p.link = None;
                        }
                    },
                    "details" => {
                        p.flush();
                        match (start, p.details.take()) {
                            (true, None) => p.details = Some(Default::default()),
                            (false, Some((title, body)))
                                if !title.is_empty() && !body.is_empty() =>
                            {
                                p.push(Item::Details(title, body));
                            },
                            _ => p.invalid = true,
                        }
                    },
                    "summary" => {
                        p.flush();
                        p.invalid |= p.details.is_none();
                        p.summary = start;
                    },
                    _ => p.invalid = true,
                }
            },
            _ => {},
        }
        TokenSinkResult::Continue
    }
}

fn parse(html: &str) -> Result<Vec<Item>, String> {
    if html.len() > 32 * 1024 {
        return Err("The toolbar popup exceeds 32 KiB.".into());
    }
    let input = BufferQueue::default();
    input.push_back(html.into());
    let tokenizer = Tokenizer::new(Sink::default(), Default::default());
    let _ = tokenizer.feed(&input);
    tokenizer.end();
    let mut p = tokenizer.sink.0.into_inner();
    p.flush();
    if p.invalid || p.items.is_empty() || p.details.is_some() || p.skip || p.link.is_some() {
        return Err("This toolbar popup is unsupported. Use simple text, headings, disclosures and HTTPS links without scripts or forms.".into());
    }
    Ok(p.items)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::extensions::Extensions;
    use serde_json::json;
    use std::fs;

    #[test]
    fn sample_toolbar_pin_does_not_grant_access() {
        let tmp = tempfile::tempdir().unwrap();
        let profile = Some(tmp.path().join("extensions.json"));
        let mut ext = Extensions::from_path(profile.clone());
        let sample =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/extensions/reader");
        ext.install(&sample).unwrap();
        let id = ext.all()[0].id;
        ext.set_pinned(id, true).unwrap();
        let mut ext = Extensions::from_path(profile);
        let entry = &ext.all()[0];
        assert!(entry.pinned && !entry.enabled);
        assert!(matches!(
            entry.action.as_ref().unwrap().popup.as_slice(),
            [Item::Text(_), Item::Details(_, _), Item::Link(_, _)]
        ));
        let page = Url::parse("https://example.com/").unwrap();
        assert!(ext.css_for(&page, false).is_empty());
        ext.set_enabled(id, true).unwrap();
        assert!(ext.css_for(&page, false).contains("line-height"));
        assert!(ext.css_for(&page, true).is_empty());
        ext.set_enabled(id, false).unwrap();
        assert!(ext.all()[0].pinned && ext.css_for(&page, false).is_empty());
    }

    #[test]
    fn both_manifest_versions_keep_the_popup_and_selected_icon_after_restart() {
        for (mv, key) in [(2, "browser_action"), (3, "action")] {
            let tmp = tempfile::tempdir().unwrap();
            let dir = tmp.path();
            let manifest = json!({
                "name":"Reader tools", "version":"1", "manifest_version": mv,
                key: {"default_popup":"tools.html","default_title":"Tools",
                    "default_icon":{"16":"not-selected.png","32":"icon.png"}}
            });
            fs::write(dir.join("manifest.json"), manifest.to_string()).unwrap();
            fs::write(
                dir.join("tools.html"),
                r#"<!doctype html>
                <html><head><meta charset="utf-8"><title>Hidden</title>
                <style>body { color: red }</style></head>
                <body><h2>Read &amp; save</h2>
                <details><summary>More</summary><p>Example</p></details>
                <a href="https://example.org/">Open</a></body></html>"#,
            )
            .unwrap();
            fs::write(
                dir.join("icon.png"),
                include_bytes!("../../assets/icon/heion-128.png"),
            )
            .unwrap();
            let profile = Some(dir.join("extensions.json"));
            let mut ext = Extensions::from_path(profile.clone());
            ext.install(dir).unwrap();
            fs::remove_file(dir.join("tools.html")).unwrap();
            fs::remove_file(dir.join("icon.png")).unwrap();
            let reloaded = Extensions::from_path(profile);
            let entry = &reloaded.all()[0];
            assert!(!entry.enabled && !entry.pinned && entry.hosts.is_empty());
            let action = entry.action.as_ref().unwrap();
            assert!(action.icon.is_some());
            assert_eq!(action.title.as_deref(), Some("Tools"));
            assert_eq!(
                action.popup,
                [
                    Item::Heading("Read & save".into()),
                    Item::Details("More".into(), vec![Item::Text("Example".into())]),
                    Item::Link("Open".into(), Url::parse("https://example.org/").unwrap()),
                ]
            );
        }
    }

    #[test]
    fn icons_from_an_imported_map_survive_restart_and_fall_back_to_the_default() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        let manifest = json!({
            "name":"Toolbar toggle", "version":"1", "manifest_version":3,
            "icons":{"48":"images/enabled.png"},
            "action":{"default_title":"Toggle"},
            "background":{"service_worker":"scripts/worker.js"}
        });
        fs::write(dir.join("manifest.json"), manifest.to_string()).unwrap();
        fs::create_dir(dir.join("scripts")).unwrap();
        fs::create_dir(dir.join("images")).unwrap();
        fs::write(
            dir.join("scripts/worker.js"),
            r#"
            importScripts("./icons.js");
            chrome.action.onClicked.addListener(() => chrome.action.setIcon({path:icons.disabled}));
        "#,
        )
        .unwrap();
        fs::write(
            dir.join("scripts/icons.js"),
            r#"
            const icons = {
                enabled: {48:"/images/enabled.png"},
                disabled: {48:"/images/disabled.png"}
            };
            // "images/unrelated.png"
            const invalid = ["images/broken.png", "../bad.png", "https://example.com/remote.png"];
        "#,
        )
        .unwrap();
        for (name, red) in [("enabled", 0), ("disabled", 255), ("unrelated", 99)] {
            let image = image::RgbaImage::from_pixel(64, 64, image::Rgba([red, 127, 0, 255]));
            image.save(dir.join(format!("images/{name}.png"))).unwrap();
        }
        fs::write(dir.join("images/broken.png"), b"broken").unwrap();
        let profile = Some(dir.join("extensions.json"));
        let mut ext = Extensions::from_path(profile.clone());
        ext.install(dir).unwrap();
        fs::remove_dir_all(dir.join("images")).unwrap();
        let reloaded = Extensions::from_path(profile);
        let entry = &reloaded.all()[0];
        let action = entry.action.as_ref().unwrap();
        assert!(entry.has_worker() && !entry.interactive() && action.popup.is_empty());
        assert!(!entry.files.contains_key("images/unrelated.png"));
        let (original, _) = action.icon_for("").unwrap();
        let (disabled, image) = action.icon_for("/images/disabled.png").unwrap();
        assert_ne!(original, disabled);
        assert!(image.resolution().iter().all(|n| *n <= 48));
        assert_eq!(
            &action.icon_for("./images/disabled.png").unwrap().0,
            disabled
        );
        for unknown in [
            "images/broken.png",
            "unknown.png",
            "../bad.png",
            "https://example.com/remote.png",
        ] {
            assert_eq!(&action.icon_for(unknown).unwrap().0, original);
        }
    }

    #[test]
    fn unsupported_popup_behaviour_is_refused_up_front() {
        for html in [
            "<script src='popup.js'></script>",
            "<form><input type='submit'></form>",
            "<button>Click</button>",
            "<iframe src='https://example.com'></iframe>",
            "<a href='file:///'>File</a>",
            "<a href='https://a@example.org/'>Link</a>",
            "<p onclick='return false'>Go</p>",
            "<details><summary>Unfinished</summary>",
            &"<hr>".repeat(41),
            &"x".repeat(32769),
        ] {
            assert!(parse(html).is_err());
        }
    }
}
