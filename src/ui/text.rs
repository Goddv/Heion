//! Text and rectangles, without a `Ui` in sight.
//!
//! Trimming a title to fit, the initial for a favicon that never arrived,
//! keeping a popup inside the window, and turning whatever somebody typed in
//! the address bar into a URL or a search. All of it is arithmetic on strings
//! and rects, so all of it is testable without a window.

use egui::{Pos2, Rect, Vec2, pos2};

use crate::settings::SearchEngine;

/// The host part of a URL, without `www.` — the short name a person would use
/// for a site.
///
/// Here rather than beside one of its callers because there are three now: the
/// new tab page's resume cards, the trouble pages' "did you mean", and the
/// crash handler working out which site went down.
pub fn host_of(url: &str) -> String {
    url.split("://")
        .nth(1)
        .unwrap_or(url)
        .split('/')
        .next()
        .unwrap_or(url)
        .trim_start_matches("www.")
        .to_owned()
}

/// A saved page's name, falling back to its address when it has no title.
pub fn display_name<'a>(title: &'a str, url: &'a str) -> &'a str {
    if !title.is_empty() {
        return title;
    }
    url.split("://")
        .nth(1)
        .and_then(|rest| rest.split('/').next())
        .unwrap_or(url)
}

/// Whether a colour is light enough that a mark on it wants to be dark.
///
/// Rec. 601 luma, which is close enough for deciding between black and white
/// and is what everything else that has to make this call uses.
pub(crate) fn color_is_light(color: egui::Color32) -> bool {
    let luma =
        0.299 * f32::from(color.r()) + 0.587 * f32::from(color.g()) + 0.114 * f32::from(color.b());
    luma > 140.0
}

/// Stands in for a favicon, which is not stored anywhere yet.
pub fn initial(title: &str, url: &str) -> String {
    display_name(title, url)
        .chars()
        .find(|c| c.is_alphanumeric())
        .map(|c| c.to_uppercase().to_string())
        .unwrap_or_else(|| "?".to_owned())
}

/// Shorten to `limit` characters on a character boundary, with an ellipsis.
pub fn ellipsize(text: &str, limit: usize) -> String {
    if text.chars().count() <= limit {
        return text.to_owned();
    }
    text.chars()
        .take(limit.saturating_sub(1))
        .collect::<String>()
        + "…"
}

const POPUP_MARGIN: f32 = 8.0;

fn popup_bounds(bounds: Rect) -> Rect {
    bounds.shrink(POPUP_MARGIN.min(bounds.width().min(bounds.height()).max(0.0) * 0.5))
}

fn fit_popup(origin: Pos2, size: Vec2, bounds: Rect) -> Rect {
    let size = size.max(Vec2::ZERO).min(bounds.size());
    let max_origin = bounds.max - size;
    Rect::from_min_size(origin.clamp(bounds.min, max_origin.max(bounds.min)), size)
}

/// Fit the popup to the available bounds, including oversized menus.
pub fn clamp_into(rect: Rect, bounds: Rect) -> Rect {
    fit_popup(rect.min, rect.size(), popup_bounds(bounds))
}

/// Prefer room below the trigger. Flip above it when that fits, or use the
/// larger side as a viewport when the contents need to scroll.
pub fn anchored_popup(anchor: Rect, size: Vec2, bounds: Rect, centered: bool) -> Rect {
    const GAP: f32 = 6.0;
    let bounds = popup_bounds(bounds);
    let below = (anchor.bottom() + GAP).clamp(bounds.top(), bounds.bottom());
    let above = (anchor.top() - GAP).clamp(bounds.top(), bounds.bottom());
    let below_room = bounds.bottom() - below;
    let above_room = above - bounds.top();
    let flip = size.y > below_room && above_room > below_room;
    let room = if flip { above_room } else { below_room };
    let width = size.x.min(bounds.width());
    let left = if centered {
        anchor.center().x - width * 0.5
    } else {
        anchor.left()
    };
    // An unusually large trigger can leave too little room on either side
    // for a usable viewport. The popup may overlap it in that case.
    if room < size.y.min(80.0) {
        return fit_popup(pos2(left, below), size, bounds);
    }
    let height = size.y.min(room);
    fit_popup(
        pos2(left, if flip { above - height } else { below }),
        egui::vec2(width, height),
        bounds,
    )
}

/// Turn address-bar input into a loadable URL: pass URLs through, prefix bare
/// addresses with a scheme, and send everything else to the chosen search
/// engine.
///
/// A bare address gets `https://`, except where a person typing it means a
/// server on their own machine or network: `localhost`, a loopback address, or
/// any host given with a port, which get `http://`. A number such as `3.14` is
/// a search, not a domain.
pub fn normalize_url(input: &str, search_engine: SearchEngine) -> String {
    typed_address(input).unwrap_or_else(|| search_engine.query_url(&url_escape(input.trim())))
}

/// Where `input` leads as an address, or nothing when it is a search.
pub(super) fn typed_address(input: &str) -> Option<String> {
    let input = input.trim();
    if let Some(internal) = crate::state::internal_rest(input) {
        // Addresses saved before the rename still say `zervo://`.
        return Some(format!("heion://{internal}"));
    }
    let lower = input.to_ascii_lowercase();
    Some(if lower.starts_with("file://") {
        input.replace(' ', "%20")
    } else if lower.starts_with("http://")
        || lower.starts_with("https://")
        || lower.starts_with("about:")
    {
        input.to_owned()
    } else if input.starts_with('/') || input.starts_with("~/") {
        // An absolute path is a local file, not a search.
        let path = match input.strip_prefix("~/") {
            Some(rest) => match dirs::home_dir() {
                Some(home) => home.join(rest),
                None => return Some(file_url(input)),
            },
            None => std::path::PathBuf::from(input),
        };
        url::Url::from_file_path(&path)
            .map(String::from)
            .unwrap_or_else(|()| file_url(input))
    } else {
        format!("{}://{input}", bare_address_scheme(input)?)
    })
}

/// A `file://` URL for a path that `Url::from_file_path` would not take,
/// with its spaces escaped at least.
fn file_url(path: &str) -> String {
    format!("file://{}", path.replace(' ', "%20"))
}

/// Whether the input reads as a web address without its scheme, and which
/// scheme it then wants.
fn bare_address_scheme(input: &str) -> Option<&'static str> {
    if input.is_empty() || input.contains(char::is_whitespace) {
        return None;
    }
    let authority = input.split(['/', '?', '#']).next().unwrap_or_default();
    // `name@example.com` is more likely an email address to search for than
    // a page to sign in to.
    if authority.contains('@') {
        return None;
    }
    let (host, port) = if let Some(rest) = authority.strip_prefix('[') {
        let (literal, after) = rest.split_once(']')?;
        literal.parse::<std::net::Ipv6Addr>().ok()?;
        let port = match after {
            "" => None,
            after => Some(after.strip_prefix(':')?),
        };
        (&authority[..literal.len() + 2], port)
    } else {
        match authority.split_once(':') {
            Some((host, port)) => (host, Some(port)),
            None => (authority, None),
        }
    };
    if let Some(port) = port
        && (port.is_empty()
            || !port.bytes().all(|b| b.is_ascii_digit())
            || port.parse::<u16>().is_err())
    {
        return None;
    }
    let host = host.to_ascii_lowercase();
    let local = host == "localhost"
        || host.ends_with(".localhost")
        || host == "[::1]"
        || host
            .parse::<std::net::Ipv4Addr>()
            .is_ok_and(|ip| ip.is_loopback());
    let plausible = local
        || host.starts_with('[')
        || host.parse::<std::net::Ipv4Addr>().is_ok()
        || (port.is_some() && is_hostname(&host, false))
        || is_hostname(&host, true);
    if !plausible {
        return None;
    }
    Some(if local || port.is_some() {
        "http"
    } else {
        "https"
    })
}

/// A dotted name whose labels are letters, digits and hyphens (or anything
/// outside ASCII, for an internationalised name), and whose last label is not
/// a number: `1.5` is not a domain. `dotted` requires at least two labels.
fn is_hostname(host: &str, dotted: bool) -> bool {
    let host = host.strip_suffix('.').unwrap_or(host);
    let labels: Vec<&str> = host.split('.').collect();
    if dotted && labels.len() < 2 {
        return false;
    }
    let label_ok = |label: &&str| {
        !label.is_empty()
            && !label.starts_with('-')
            && !label.ends_with('-')
            && label
                .chars()
                .all(|c| c.is_alphanumeric() || c == '-' || c == '_' || !c.is_ascii())
    };
    labels.iter().all(label_ok)
        && labels
            .last()
            .is_some_and(|tld| !tld.chars().all(|c| c.is_ascii_digit()))
}

pub(crate) fn url_escape(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for byte in input.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(byte as char);
            },
            b' ' => out.push('+'),
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}

pub(crate) fn truncate(text: &str, max_chars: usize) -> String {
    if text.chars().count() <= max_chars {
        text.to_owned()
    } else {
        let truncated: String = text.chars().take(max_chars.saturating_sub(1)).collect();
        format!("{truncated}…")
    }
}

#[cfg(test)]
mod popup_tests {
    use super::*;

    #[test]
    fn the_popup_flips_above_a_trigger_near_the_bottom() {
        let window = Rect::from_min_size(Pos2::ZERO, egui::vec2(600.0, 400.0));
        let trigger = Rect::from_min_size(pos2(500.0, 351.0), egui::vec2(65.0, 28.0));
        let popup = anchored_popup(trigger, egui::vec2(240.0, 140.0), window, false);
        assert_eq!(popup.bottom(), trigger.top() - 6.0);
        assert_eq!(popup.right(), window.right() - POPUP_MARGIN);
    }

    #[test]
    fn oversized_menus_fit_a_short_window_even_with_a_large_trigger() {
        let window = Rect::from_min_size(Pos2::ZERO, egui::vec2(300.0, 200.0));
        let trigger = window.shrink(25.0);
        let menu = anchored_popup(trigger, egui::vec2(800.0, 600.0), window, false);
        assert_eq!(menu, window.shrink(POPUP_MARGIN));
    }
}

#[cfg(test)]
mod address_tests {
    use super::*;

    fn go(input: &str) -> String {
        normalize_url(input, SearchEngine::DuckDuckGo)
    }

    fn searched(input: &str) -> bool {
        go(input).starts_with("https://duckduckgo.com/?q=")
    }

    #[test]
    fn internal_addresses_take_the_current_scheme() {
        assert_eq!(go("heion://settings"), "heion://settings");
        assert_eq!(go("zervo://history"), "heion://history");
        assert_eq!(go("  ZERVO://newtab "), "heion://newtab");
    }

    #[test]
    fn urls_pass_through() {
        assert_eq!(go("https://example.com/a?b#c"), "https://example.com/a?b#c");
        assert_eq!(go("HTTP://example.com"), "HTTP://example.com");
        assert_eq!(go("about:blank"), "about:blank");
    }

    #[test]
    fn bare_domains_take_https() {
        assert_eq!(go("example.com"), "https://example.com");
        assert_eq!(go("servo.org/blog?x=1"), "https://servo.org/blog?x=1");
        assert_eq!(go("bücher.de"), "https://bücher.de");
        assert_eq!(go("93.184.216.34"), "https://93.184.216.34");
    }

    #[test]
    fn local_servers_and_ports_take_http() {
        assert_eq!(go("localhost"), "http://localhost");
        assert_eq!(go("localhost:8000"), "http://localhost:8000");
        assert_eq!(go("localhost:3000/app"), "http://localhost:3000/app");
        assert_eq!(go("app.localhost"), "http://app.localhost");
        assert_eq!(go("127.0.0.1"), "http://127.0.0.1");
        assert_eq!(go("[::1]:8080"), "http://[::1]:8080");
        assert_eq!(go("[::1]"), "http://[::1]");
        assert_eq!(go("devbox:8080"), "http://devbox:8080");
        assert_eq!(go("example.com:8443/x"), "http://example.com:8443/x");
        assert_eq!(go("192.168.1.10:5000"), "http://192.168.1.10:5000");
    }

    #[test]
    fn numbers_and_phrases_are_searches() {
        for input in [
            "1.5",
            "3.14",
            "1.2.3",
            "what is 2.5",
            "rust",
            "me@example.com",
            "example.com:port",
            "localhost:99999",
            "[nonsense]:80",
            "c++",
            "-bad-.com",
        ] {
            assert!(searched(input), "{input} -> {}", go(input));
            assert_eq!(typed_address(input), None);
        }
    }

    #[test]
    fn paths_become_file_urls() {
        assert_eq!(go("/tmp/a b.html"), "file:///tmp/a%20b.html");
        assert_eq!(go("file:///tmp/a b.html"), "file:///tmp/a%20b.html");
        let home = dirs::home_dir().expect("a home directory");
        let expected = url::Url::from_file_path(home.join("Docs/x.html")).unwrap();
        assert_eq!(go("~/Docs/x.html"), expected.as_str());
    }
}
