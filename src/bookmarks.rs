//! Bookmark files, in the Netscape format every browser imports and exports.
//!
//! Heion keeps no separate bookmarks: a Space's pinned tabs and folders, and
//! the favourites, are what other browsers call bookmarks. Exporting writes
//! those. Importing adds a file's bookmarks to the sidebar as tabs in
//! folders, which load when first opened.
//!
//! Heion's folders do not nest, so a folder inside a folder becomes one named
//! by its path, "Work / Docs". The folders Heion writes for a Space or for the
//! favourites carry an attribute other browsers ignore, so a file exported
//! here comes back as the same Spaces and favourites. Any other file's
//! bookmarks go to the active Space.

use url::Url;

use crate::library::Library;
use crate::state::{BrowserState, FolderId, TabKind, is_internal_scheme};

/// Marks a top-level folder written for one Space.
const SPACE: &str = "HEION_SPACE";
/// Marks the top-level folder written for the favourites.
const FAVOURITES: &str = "HEION_FAVOURITES";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Link {
    pub title: String,
    pub url: String,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Role {
    #[default]
    Plain,
    Space,
    Favourites,
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Folder {
    pub name: String,
    pub role: Role,
    pub links: Vec<Link>,
    pub folders: Vec<Folder>,
}

impl Folder {
    fn count(&self) -> usize {
        self.links.len() + self.folders.iter().map(Folder::count).sum::<usize>()
    }
}

// ── Reading

/// Read a bookmarks file. Anything that is not a folder or a link is passed
/// over, so a file another browser wrote with extra markup still reads.
pub fn parse(html: &str) -> Folder {
    let mut stack = vec![Folder::default()];
    // For each open list: whether it opened a folder of its own.
    let mut lists: Vec<bool> = Vec::new();
    // A folder heading waiting for the list that holds its contents.
    let mut heading: Option<Folder> = None;
    let mut rest = html;

    // A heading never followed by a list is an empty folder.
    fn settle(stack: &mut [Folder], heading: &mut Option<Folder>) {
        if let Some(folder) = heading.take()
            && let Some(parent) = stack.last_mut()
        {
            parent.folders.push(folder);
        }
    }

    while let Some(start) = rest.find('<') {
        rest = &rest[start..];
        if let Some(comment) = rest.strip_prefix("<!--") {
            rest = comment.find("-->").map_or("", |end| &comment[end + 3..]);
            continue;
        }
        let Some(end) = tag_end(rest) else { break };
        let tag = &rest[1..end];
        rest = &rest[end + 1..];
        let (name, attributes) = tag
            .split_once(|c: char| c.is_ascii_whitespace())
            .unwrap_or((tag, ""));
        match name.to_ascii_lowercase().as_str() {
            "dl" => {
                let opened = heading.take();
                lists.push(opened.is_some());
                if let Some(folder) = opened {
                    stack.push(folder);
                }
            },
            "/dl" => {
                settle(&mut stack, &mut heading);
                if lists.pop() == Some(true) && stack.len() > 1 {
                    let folder = stack.pop().unwrap_or_default();
                    if let Some(parent) = stack.last_mut() {
                        parent.folders.push(folder);
                    }
                }
            },
            "h3" => {
                settle(&mut stack, &mut heading);
                let (text, after) = element_text(rest, "h3");
                rest = after;
                let attributes = parse_attributes(attributes);
                let has = |key: &str| {
                    attributes
                        .iter()
                        .any(|(name, value)| name == key && value.eq_ignore_ascii_case("true"))
                };
                let role = if has(&SPACE.to_ascii_lowercase()) {
                    Role::Space
                } else if has(&FAVOURITES.to_ascii_lowercase()) {
                    Role::Favourites
                } else {
                    Role::Plain
                };
                heading = Some(Folder {
                    name: text,
                    role,
                    ..Folder::default()
                });
            },
            "a" => {
                settle(&mut stack, &mut heading);
                let (text, after) = element_text(rest, "a");
                rest = after;
                let href = parse_attributes(attributes)
                    .into_iter()
                    .find(|(name, _)| name == "href")
                    .map(|(_, value)| value);
                if let (Some(url), Some(folder)) = (href, stack.last_mut()) {
                    folder.links.push(Link {
                        title: text,
                        url: url.trim().to_owned(),
                    });
                }
            },
            _ => {},
        }
    }
    settle(&mut stack, &mut heading);
    // A file cut short still gives what it held.
    while stack.len() > 1 {
        let folder = stack.pop().unwrap_or_default();
        if let Some(parent) = stack.last_mut() {
            parent.folders.push(folder);
        }
    }
    stack.pop().unwrap_or_default()
}

/// Where the tag starting at `text[0] == '<'` ends, minding quoted values.
fn tag_end(text: &str) -> Option<usize> {
    let mut quote = None;
    for (index, c) in text.char_indices().skip(1) {
        match (quote, c) {
            (None, '"' | '\'') => quote = Some(c),
            (Some(open), _) if c == open => quote = None,
            (None, '>') => return Some(index),
            _ => {},
        }
    }
    None
}

/// The text up to the closing tag of `name`, and what follows it.
fn element_text<'a>(rest: &'a str, name: &str) -> (String, &'a str) {
    let close = format!("</{name}");
    let lower = rest.to_ascii_lowercase();
    let Some(at) = lower.find(&close) else {
        return (String::new(), rest);
    };
    let after = &rest[at..];
    let after = after.find('>').map_or("", |end| &after[end + 1..]);
    let mut text = String::new();
    let mut inside = &rest[..at];
    // Drop any markup inside, keeping its text.
    while let Some(open) = inside.find('<') {
        text.push_str(&inside[..open]);
        inside = inside[open..]
            .find('>')
            .map_or("", |end| &inside[open + end + 1..]);
    }
    text.push_str(inside);
    let text = decode(&text);
    (text.split_whitespace().collect::<Vec<_>>().join(" "), after)
}

/// `name="value"` pairs, names lowercased, values decoded.
fn parse_attributes(text: &str) -> Vec<(String, String)> {
    let mut attributes = Vec::new();
    let mut rest = text.trim_start();
    while !rest.is_empty() {
        let name_end = rest
            .find(|c: char| c == '=' || c.is_ascii_whitespace())
            .unwrap_or(rest.len());
        let name = rest[..name_end].to_ascii_lowercase();
        rest = rest[name_end..].trim_start();
        let value = if let Some(after) = rest.strip_prefix('=') {
            let after = after.trim_start();
            match after.chars().next() {
                Some(quote @ ('"' | '\'')) => {
                    let body = &after[1..];
                    let end = body.find(quote).unwrap_or(body.len());
                    rest = body.get(end + 1..).unwrap_or("");
                    &body[..end]
                },
                _ => {
                    let end = after
                        .find(|c: char| c.is_ascii_whitespace())
                        .unwrap_or(after.len());
                    rest = &after[end..];
                    &after[..end]
                },
            }
        } else {
            ""
        };
        if !name.is_empty() {
            attributes.push((name, decode(value)));
        }
        rest = rest.trim_start();
    }
    attributes
}

fn decode(text: &str) -> String {
    let mut decoded = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find('&') {
        decoded.push_str(&rest[..at]);
        rest = &rest[at..];
        let entity = rest[1..]
            .find(';')
            .filter(|end| *end <= 10)
            .map(|end| &rest[1..end + 1]);
        let character = entity.and_then(|entity| match entity {
            "amp" => Some('&'),
            "lt" => Some('<'),
            "gt" => Some('>'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            "nbsp" => Some(' '),
            _ => {
                let number = entity.strip_prefix('#')?;
                let code = match number.strip_prefix(['x', 'X']) {
                    Some(hex) => u32::from_str_radix(hex, 16).ok()?,
                    None => number.parse().ok()?,
                };
                char::from_u32(code)
            },
        });
        match (entity, character) {
            (Some(entity), Some(character)) => {
                decoded.push(character);
                rest = &rest[entity.len() + 2..];
            },
            _ => {
                decoded.push('&');
                rest = &rest[1..];
            },
        }
    }
    decoded.push_str(rest);
    decoded
}

// ── Writing

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// Write `root`'s folders and links as a bookmarks file.
pub fn render(root: &Folder) -> String {
    fn list(out: &mut String, folder: &Folder, depth: usize) {
        let indent = "    ".repeat(depth);
        out.push_str(&format!("{indent}<DL><p>\n"));
        for child in &folder.folders {
            let marker = match child.role {
                Role::Plain => String::new(),
                Role::Space => format!(" {SPACE}=\"true\""),
                Role::Favourites => format!(" {FAVOURITES}=\"true\""),
            };
            out.push_str(&format!(
                "{indent}    <DT><H3{marker}>{}</H3>\n",
                escape(&child.name)
            ));
            list(out, child, depth + 1);
        }
        for link in &folder.links {
            out.push_str(&format!(
                "{indent}    <DT><A HREF=\"{}\">{}</A>\n",
                escape(&link.url),
                escape(&link.title)
            ));
        }
        out.push_str(&format!("{indent}</DL><p>\n"));
    }

    let mut out = String::from(
        "<!DOCTYPE NETSCAPE-Bookmark-file-1>\n\
         <!-- This is an automatically generated file.\n     \
         It will be read and overwritten.\n     \
         DO NOT EDIT! -->\n\
         <META HTTP-EQUIV=\"Content-Type\" CONTENT=\"text/html; charset=UTF-8\">\n\
         <TITLE>Bookmarks</TITLE>\n\
         <H1>Bookmarks</H1>\n",
    );
    list(&mut out, root, 0);
    out
}

/// Heion's bookmarks: the favourites, then each Space's pinned tabs and
/// folders, in sidebar order.
pub fn collect(browser: &BrowserState, library: &Library, favourites_name: &str) -> Folder {
    let mut root = Folder::default();
    if !library.favourites.is_empty() {
        root.folders.push(Folder {
            name: favourites_name.to_owned(),
            role: Role::Favourites,
            links: library
                .favourites
                .iter()
                .map(|favourite| Link {
                    title: favourite.title.clone(),
                    url: favourite.url.clone(),
                })
                .collect(),
            folders: Vec::new(),
        });
    }
    for space in &browser.workspaces {
        let link = |tab: &crate::state::Tab| {
            let (url, title) = match &tab.pin_anchor {
                Some(anchor) => (&anchor.url, &anchor.title),
                None => (&tab.url, &tab.title),
            };
            let web = tab.kind == TabKind::Web
                && Url::parse(url).is_ok_and(|url| !is_internal_scheme(url.scheme()));
            web.then(|| Link {
                title: title.clone(),
                url: url.clone(),
            })
        };
        root.folders.push(Folder {
            name: space.name.clone(),
            role: Role::Space,
            links: space
                .tabs
                .iter()
                .filter(|tab| tab.pinned && tab.folder.is_none())
                .filter_map(&link)
                .collect(),
            folders: space
                .folders
                .iter()
                .map(|folder| Folder {
                    name: folder.name.clone(),
                    links: space
                        .tabs
                        .iter()
                        .filter(|tab| tab.folder == Some(folder.id))
                        .filter_map(&link)
                        .collect(),
                    ..Folder::default()
                })
                .collect(),
        });
    }
    root
}

// ── Importing

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Outcome {
    pub added: usize,
    /// Already there, or not a web address.
    pub skipped: usize,
}

/// The names an import gives folders that have none of their own.
pub struct Names<'a> {
    /// For a folder whose name is blank.
    pub untitled: &'a str,
    /// For the bookmarks at the top of a file, outside any folder.
    pub loose: &'a str,
}

/// Add `root`'s bookmarks to the sidebar as tabs in folders. A folder written
/// for a Space goes to the Space of that name, made if missing, with its own
/// pinned tabs pinned again; the favourites folder goes to the favourites;
/// everything else goes to folders in the active Space. Bookmarks already in
/// the folder they would go to are skipped, so importing a file twice adds
/// nothing.
pub fn import(
    browser: &mut BrowserState,
    library: &mut Library,
    root: &Folder,
    names: &Names,
) -> Outcome {
    let untitled = names.untitled;
    let mut outcome = Outcome::default();
    let active = browser.active_workspace;
    if !root.links.is_empty() {
        let loose = browser.folder_named(active, names.loose);
        for link in &root.links {
            add(browser, active, Some(loose), link, &mut outcome);
        }
    }
    for folder in &root.folders {
        match folder.role {
            Role::Favourites => favourites(library, folder, &mut outcome),
            Role::Space => {
                let space = browser
                    .workspaces
                    .iter()
                    .position(|space| space.name == folder.name)
                    .unwrap_or_else(|| browser.add_workspace(name_or(&folder.name, untitled)));
                for link in &folder.links {
                    add(browser, space, None, link, &mut outcome);
                }
                for child in &folder.folders {
                    place(
                        browser,
                        space,
                        child,
                        name_or(&child.name, untitled),
                        untitled,
                        &mut outcome,
                    );
                }
            },
            Role::Plain => {
                place(
                    browser,
                    active,
                    folder,
                    name_or(&folder.name, untitled),
                    untitled,
                    &mut outcome,
                );
            },
        }
    }
    outcome
}

fn name_or(name: &str, untitled: &str) -> String {
    if name.trim().is_empty() {
        untitled.to_owned()
    } else {
        name.to_owned()
    }
}

/// A folder and everything under it, flattened into folders named by path.
fn place(
    browser: &mut BrowserState,
    space: usize,
    folder: &Folder,
    path: String,
    untitled: &str,
    outcome: &mut Outcome,
) {
    // A folder holding only folders is just part of their names.
    if !folder.links.is_empty() || folder.folders.is_empty() {
        let id = browser.folder_named(space, &path);
        for link in &folder.links {
            add(browser, space, Some(id), link, outcome);
        }
    }
    for child in &folder.folders {
        let name = format!("{path} / {}", name_or(&child.name, untitled));
        place(browser, space, child, name, untitled, outcome);
    }
}

/// The address a bookmark is compared by, or `None` for one Heion will not
/// pin: scripts, data, internal pages and other browsers' own addresses.
fn address(url: &str) -> Option<String> {
    let url = Url::parse(url.trim()).ok()?;
    matches!(url.scheme(), "http" | "https" | "file").then(|| url.to_string())
}

/// Add one bookmark: in `folder`, or pinned when it has none.
fn add(
    browser: &mut BrowserState,
    space: usize,
    folder: Option<FolderId>,
    link: &Link,
    outcome: &mut Outcome,
) {
    let Some(url) = address(&link.url) else {
        outcome.skipped += 1;
        return;
    };
    let present = browser.workspaces[space].tabs.iter().any(|tab| {
        tab.folder == folder
            && (folder.is_some() || tab.pinned)
            && address(
                tab.pin_anchor
                    .as_ref()
                    .map_or(&tab.url, |anchor| &anchor.url),
            )
            .is_some_and(|existing| existing == url)
    });
    if present {
        outcome.skipped += 1;
    } else {
        browser.add_bookmark(space, folder, &url, link.title.trim());
        outcome.added += 1;
    }
}

fn favourites(library: &mut Library, folder: &Folder, outcome: &mut Outcome) {
    let mut links = folder.links.clone();
    fn nested(folder: &Folder, links: &mut Vec<Link>) {
        for child in &folder.folders {
            links.extend(child.links.iter().cloned());
            nested(child, links);
        }
    }
    nested(folder, &mut links);
    for link in links {
        match address(&link.url) {
            Some(url)
                if !library
                    .favourites
                    .iter()
                    .any(|f| address(&f.url).as_deref() == Some(&url)) =>
            {
                library.toggle_favourite(&url, link.title.trim());
                outcome.added += 1;
            },
            _ => outcome.skipped += 1,
        }
    }
}

/// How many bookmarks a file holds, for saying none were found.
pub fn count(root: &Folder) -> usize {
    root.count()
}

#[cfg(test)]
mod tests {
    use super::*;

    const NAMES: Names = Names {
        untitled: "Untitled",
        loose: "Imported",
    };

    const CHROME: &str = r#"<!DOCTYPE NETSCAPE-Bookmark-file-1>
<!-- This is an automatically generated file.
     It will be read and overwritten.
     DO NOT EDIT! -->
<META HTTP-EQUIV="Content-Type" CONTENT="text/html; charset=UTF-8">
<TITLE>Bookmarks</TITLE>
<H1>Bookmarks</H1>
<DL><p>
    <DT><H3 ADD_DATE="1700000000" PERSONAL_TOOLBAR_FOLDER="true">Bookmarks bar</H3>
    <DL><p>
        <DT><A HREF="https://example.com/" ADD_DATE="1700000000" ICON="data:image/png;base64,AAA=">Example &amp; Co</A>
        <DT><H3>Dev</H3>
        <DL><p>
            <DT><A HREF="https://github.com/">GitHub</A>
            <DT><H3>Rust</H3>
            <DL><p>
                <DT><A HREF="https://doc.rust-lang.org/">The &lt;Rust&gt; docs</A>
            </DL><p>
        </DL><p>
        <DT><H3>Empty</H3>
        <DL><p>
        </DL><p>
        <DT><A HREF="https://example.com/">Example again</A>
        <DT><A HREF="javascript:alert(1)">Bookmarklet</A>
    </DL><p>
    <dt><a href='https://loose.example/'>Loose&#x21;</a>
</DL><p>
"#;

    #[test]
    fn reads_nested_folders_and_entities() {
        let root = parse(CHROME);
        assert_eq!(
            root.links,
            [Link {
                title: "Loose!".into(),
                url: "https://loose.example/".into()
            }]
        );
        let bar = &root.folders[0];
        assert_eq!(bar.name, "Bookmarks bar");
        assert_eq!(bar.links.len(), 3);
        assert_eq!(bar.links[0].title, "Example & Co");
        let dev = &bar.folders[0];
        assert_eq!(dev.name, "Dev");
        assert_eq!(dev.folders[0].links[0].title, "The <Rust> docs");
        assert_eq!(bar.folders[1].name, "Empty");
        assert!(bar.folders[1].links.is_empty());
        assert_eq!(count(&root), 6);
    }

    #[test]
    fn imports_into_the_active_space_by_path_once() {
        let mut browser = BrowserState::new("https://start.example");
        let mut library = Library::default();
        let root = parse(CHROME);
        let first = import(&mut browser, &mut library, &root, &NAMES);
        // The second example.com and the bookmarklet are skipped.
        assert_eq!(
            first,
            Outcome {
                added: 4,
                skipped: 2
            }
        );
        let space = &browser.workspaces[0];
        let names: Vec<_> = space.folders.iter().map(|f| f.name.as_str()).collect();
        assert_eq!(
            names,
            [
                "Imported",
                "Bookmarks bar",
                "Bookmarks bar / Dev",
                "Bookmarks bar / Dev / Rust",
                "Bookmarks bar / Empty"
            ]
        );
        // Imported bookmarks are tabs in folders, which the sidebar lists
        // whether or not its pinned section is shown.
        let imported: Vec<_> = space
            .tabs
            .iter()
            .filter(|t| t.folder.is_some())
            .map(|t| (t.url.as_str(), t.pinned))
            .collect();
        assert_eq!(
            imported,
            [
                ("https://loose.example/", false),
                ("https://example.com/", false),
                ("https://github.com/", false),
                ("https://doc.rust-lang.org/", false)
            ]
        );

        let again = import(&mut browser, &mut library, &root, &NAMES);
        assert_eq!(
            again,
            Outcome {
                added: 0,
                skipped: 6
            }
        );
    }

    #[test]
    fn round_trips_spaces_folders_and_favourites() {
        let mut browser = BrowserState::new("https://start.example");
        let mut library = Library::default();
        library.toggle_favourite("https://fav.example/", "Fav \"quoted\"");
        let research = browser.add_workspace("Research & Notes");
        browser.add_bookmark(research, None, "https://paper.example/", "Paper");
        let folder = browser.add_folder(research, "Reading <list>".into());
        browser.add_bookmark(
            research,
            Some(folder),
            "https://read.example/?a=1&b=2",
            "Read",
        );
        // An open tab is not a bookmark.
        browser.add_tab(research, "https://open.example/");

        let file = render(&collect(&browser, &library, "Favourites"));
        let reread = parse(&file);
        assert_eq!(reread, collect(&browser, &library, "Favourites"));

        let mut clean = BrowserState::new("https://start.example");
        let mut fresh = Library::default();
        let outcome = import(&mut clean, &mut fresh, &reread, &NAMES);
        assert_eq!(
            outcome,
            Outcome {
                added: 3,
                skipped: 0
            }
        );
        assert_eq!(fresh.favourites[0].title, "Fav \"quoted\"");
        let space = clean
            .workspaces
            .iter()
            .find(|space| space.name == "Research & Notes")
            .expect("the Space is made");
        assert_eq!(space.folders[0].name, "Reading <list>");
        let urls: Vec<_> = space
            .tabs
            .iter()
            .map(|t| (t.url.as_str(), t.folder.is_some()))
            .collect();
        assert_eq!(
            urls,
            [
                ("https://paper.example/", false),
                ("https://read.example/?a=1&b=2", true)
            ]
        );
        // The clean profile's own first Space has nothing pinned; apart from
        // it, exporting again gives the same file.
        let pinned = |folder: &Folder| {
            folder.role != Role::Space || !folder.links.is_empty() || !folder.folders.is_empty()
        };
        let mut expected = collect(&browser, &library, "Favourites");
        expected.folders.retain(pinned);
        let mut again = collect(&clean, &fresh, "Favourites");
        again.folders.retain(pinned);
        assert_eq!(render(&again), render(&expected));
    }

    #[test]
    fn survives_a_file_cut_short() {
        let root = parse("<DL><p><DT><H3>Half</H3><DL><p><DT><A HREF=\"https://a.example/\">A");
        assert_eq!(root.folders[0].name, "Half");
        assert_eq!(root.folders[0].links[0].url, "https://a.example/");
        assert!(parse("not a bookmarks file").folders.is_empty());
    }
}
