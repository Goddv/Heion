//! Heion's own pages for the native frontends.
//!
//! The egui chrome paints `heion://newtab` itself. Here the toolkit owns the
//! chrome and the engine owns the content area, so the new tab page is HTML
//! the engine renders: a search field that submits straight to the search
//! engine, the favourites and the most-visited sites. Settings and history
//! are native windows instead, where the toolkit's own controls belong.

use std::fmt::Write as _;

use super::model::Browser;
use crate::l10n::text as tr;

pub const NEW_TAB: &str = "heion://newtab";

pub fn is_internal(url: &str) -> bool {
    url.starts_with("heion://")
}

/// Colours taken from the toolkit, so the page sits in the window it is in.
pub struct Look<'a> {
    pub dark: bool,
    /// The desktop's accent, as `#rrggbb`.
    pub accent: &'a str,
}

/// The HTML for an internal address. Anything unknown is the new tab page.
pub fn html(_url: &str, browser: &mut Browser, look: &Look<'_>) -> String {
    new_tab(browser, look)
}

fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            c => out.push(c),
        }
    }
    out
}

/// Only addresses a page may link to: no `javascript:` tiles.
fn safe_href(url: &str) -> Option<String> {
    let parsed = url::Url::parse(url).ok()?;
    matches!(parsed.scheme(), "http" | "https" | "file").then(|| escape(parsed.as_str()))
}

fn initial(title: &str, url: &str) -> String {
    let host = url::Url::parse(url).ok().and_then(|url| {
        url.host_str()
            .map(|h| h.trim_start_matches("www.").to_owned())
    });
    let source = host.as_deref().unwrap_or(title);
    source
        .chars()
        .find(|c| c.is_alphanumeric())
        .map(|c| c.to_uppercase().collect())
        .unwrap_or_else(|| "•".to_owned())
}

fn tiles(out: &mut String, heading: &str, sites: &[(String, String)]) {
    let entries: Vec<_> = sites
        .iter()
        .filter_map(|(url, title)| safe_href(url).map(|href| (href, url, title)))
        .collect();
    if entries.is_empty() {
        return;
    }
    let _ = write!(
        out,
        "<section><h2>{}</h2><div class=\"tiles\">",
        escape(heading)
    );
    for (href, url, title) in entries {
        let label = if title.trim().is_empty() {
            url.as_str()
        } else {
            title.as_str()
        };
        let _ = write!(
            out,
            "<a class=\"tile\" href=\"{href}\" title=\"{t}\"><span class=\"badge\">{i}</span><span class=\"name\">{t}</span></a>",
            t = escape(label),
            i = escape(&initial(label, url)),
        );
    }
    out.push_str("</div></section>");
}

fn new_tab(browser: &mut Browser, look: &Look<'_>) -> String {
    let (action, field) = browser.prefs.search_engine.form();
    let engine = browser.prefs.search_engine.label();
    let (bg, fg, card, muted) = if look.dark {
        (
            "#1e1e20",
            "#f2f2f4",
            "rgba(255,255,255,0.07)",
            "rgba(242,242,244,0.6)",
        )
    } else {
        (
            "#fafafb",
            "#1c1c1e",
            "rgba(0,0,0,0.045)",
            "rgba(28,28,30,0.6)",
        )
    };
    let accent = if look.accent.len() == 7 && look.accent.starts_with('#') {
        look.accent
    } else {
        "#3584e4"
    };
    let favourites: Vec<(String, String)> = browser
        .library
        .favourites
        .iter()
        .take(16)
        .map(|f| (f.url.clone(), f.title.clone()))
        .collect();
    let top: Vec<(String, String)> = browser
        .library
        .top_sites(8)
        .iter()
        .map(|site| (site.url.clone(), site.title.clone()))
        .collect();

    let mut body = String::new();
    tiles(&mut body, tr("common-favourites"), &favourites);
    tiles(&mut body, tr("common-most-visited"), &top);

    format!(
        r#"<!DOCTYPE html>
<html><head><meta charset="utf-8"><meta name="color-scheme" content="{scheme}">
<title>{title}</title>
<style>
:root {{ --bg:{bg}; --fg:{fg}; --card:{card}; --muted:{muted}; --accent:{accent}; }}
* {{ box-sizing:border-box; }}
html,body {{ margin:0; min-height:100%; background:var(--bg); color:var(--fg);
  font-family: system-ui, "Cantarell", "Noto Sans", sans-serif; }}
main {{ max-width:720px; margin:0 auto; padding:18vh 24px 48px; }}
form {{ display:flex; gap:8px; }}
input {{ flex:1; font:inherit; font-size:17px; padding:12px 18px; border-radius:999px;
  border:1px solid transparent; background:var(--card); color:var(--fg); outline:none; }}
input:focus {{ border-color:var(--accent); }}
h2 {{ font-size:13px; font-weight:600; color:var(--muted); margin:40px 4px 12px;
  text-transform:uppercase; letter-spacing:.04em; }}
.tiles {{ display:grid; grid-template-columns:repeat(auto-fill,minmax(112px,1fr)); gap:10px; }}
.tile {{ display:flex; flex-direction:column; align-items:center; gap:8px; padding:14px 8px;
  border-radius:12px; background:var(--card); color:var(--fg); text-decoration:none; min-width:0; }}
.tile:hover {{ outline:2px solid var(--accent); }}
.badge {{ width:36px; height:36px; border-radius:50%; display:flex; align-items:center;
  justify-content:center; background:var(--accent); color:#fff; font-weight:700; }}
.name {{ font-size:13px; max-width:100%; overflow:hidden; text-overflow:ellipsis; white-space:nowrap; }}
</style></head>
<body><main>
<form action="{action}" method="get" role="search">
<input name="{field}" placeholder="{placeholder}" aria-label="{placeholder}" autofocus autocomplete="off">
</form>
{body}
</main></body></html>"#,
        scheme = if look.dark { "dark" } else { "light" },
        title = escape(tr("common-new-tab")),
        placeholder = escape(&format!("{} {engine}", tr("common-search"))),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::library::Library;
    use crate::linux::prefs::Prefs;

    #[test]
    fn the_new_tab_page_searches_the_chosen_engine_and_escapes_titles() {
        let mut library = Library::default();
        library.toggle_favourite("https://example.org/", "<b>Example</b>");
        library.toggle_favourite("javascript:alert(1)", "nope");
        let mut browser = Browser::new(Prefs::default(), library);
        let html = html(
            NEW_TAB,
            &mut browser,
            &Look {
                dark: true,
                accent: "#ff0000",
            },
        );
        assert!(html.contains(r#"action="https://duckduckgo.com/""#));
        assert!(html.contains("&lt;b&gt;Example&lt;/b&gt;"));
        assert!(!html.contains("javascript:"));
        assert!(html.contains("--accent:#ff0000"));
    }
}
