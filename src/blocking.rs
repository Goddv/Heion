//! Per-profile policy and session statistics. The compiled EasyList and
//! EasyPrivacy rules are shared by all regular and private tabs.
use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;

use adblock::{Engine, request::Request};
use content_security_policy::Destination;
use serde::{Deserialize, Serialize};
use servo::{WebResourceRequest, WebView};
use url::Url;

#[derive(Default, Deserialize, Serialize)]
#[serde(default)]
struct Policy {
    disabled: bool,
    exceptions: Vec<String>,
}

fn path() -> Option<PathBuf> {
    Some(crate::settings::data_dir()?.join("blocking.json"))
}

pub struct Blocker {
    engine: Rc<Engine>,
    policy: Policy,
    total: u64,
    per_host: HashMap<String, u64>,
}

pub fn web(url: &Url) -> bool {
    matches!(url.scheme(), "http" | "https") && url.host().is_some()
}

fn resource_kind(destination: Destination) -> &'static str {
    match destination {
        Destination::Frame | Destination::IFrame => "subdocument",
        Destination::Script
        | Destination::Worker
        | Destination::SharedWorker
        | Destination::ServiceWorker
        | Destination::AudioWorklet
        | Destination::PaintWorklet => "script",
        Destination::Image => "image",
        Destination::Style | Destination::Xslt => "stylesheet",
        Destination::Font => "font",
        Destination::Audio | Destination::Video | Destination::Track => "media",
        Destination::Embed | Destination::Object => "object",
        Destination::None | Destination::Json => "xmlhttprequest",
        Destination::Report => "csp_report",
        _ => "other",
    }
}

fn compiled_rules() -> Engine {
    let mut engine = Engine::default();
    // Keep the FlatBuffer mapped from the executable. Otherwise the engine
    // would copy the entire list into the heap on first use.
    #[repr(C, align(8))]
    struct Aligned<const N: usize>([u8; N]);
    const DATA: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/filters.dat"));
    static RULES: Aligned<{ DATA.len() }> =
        Aligned(*include_bytes!(concat!(env!("OUT_DIR"), "/filters.dat")));
    // SAFETY: this immutable static slice always returns the same bytes,
    // built by the matching adblock version, for the entire process lifetime.
    unsafe { engine.deserialize_from_owner(RULES.0.as_slice()) }
        .expect("filters compiled with the same version of adblock");
    engine
}

impl Blocker {
    pub fn load() -> Self {
        let mut policy: Policy = crate::store::load_or_default(path());
        policy.exceptions.sort_unstable();
        policy.exceptions.dedup();
        Self {
            engine: Rc::new(compiled_rules()),
            policy,
            total: 0,
            per_host: HashMap::new(),
        }
    }

    fn save(&self) {
        if !crate::store::save(path(), &self.policy) {
            log::warn!("Could not save ad blocking preferences");
        }
    }

    pub fn enabled(&self) -> bool {
        !self.policy.disabled
    }
    pub fn set_enabled(&mut self, enabled: bool) {
        self.policy.disabled = !enabled;
        self.save();
    }

    pub fn excepted(&self, host: &str) -> bool {
        self.policy
            .exceptions
            .binary_search_by(|name| name.as_str().cmp(host))
            .is_ok()
    }
    pub fn exceptions(&self) -> &[String] {
        &self.policy.exceptions
    }
    pub fn set_excepted(&mut self, host: &str, excepted: bool) {
        match (
            self.policy
                .exceptions
                .binary_search_by(|name| name.as_str().cmp(host)),
            excepted,
        ) {
            (Err(index), true) if !host.is_empty() => {
                self.policy.exceptions.insert(index, host.to_owned());
            },
            (Ok(index), false) => {
                self.policy.exceptions.remove(index);
            },
            _ => return,
        }
        self.save();
    }
    pub fn reset_exceptions(&mut self) {
        self.policy.exceptions.clear();
        self.save();
    }
    pub fn blocked_count(&self) -> u64 {
        self.total
    }
    pub fn blocked_for(&self, host: &str) -> u64 {
        self.per_host.get(host).copied().unwrap_or_default()
    }

    fn active(&self, page: &Url, private: bool) -> bool {
        self.enabled()
            && web(page)
            && (private || !self.excepted(page.host_str().unwrap_or_default()))
    }

    pub fn blocks(&mut self, page: &Url, request: &WebResourceRequest, private: bool) -> bool {
        if request.is_for_main_frame || !self.active(page, private) || !web(request.url.as_url()) {
            return false;
        }
        // Match domain and third-party rules against the requesting frame
        // when referrer policy permits it. Exceptions and counts belong to
        // the top page. Servo supplies the current target on every redirect.
        let source = request
            .referrer_url
            .as_ref()
            .map(servo::ServoUrl::as_url)
            .filter(|url| web(url))
            .unwrap_or(page);
        let Ok(request) = Request::new(
            request.url.as_str(),
            source.as_str(),
            resource_kind(request.destination),
            request.method.as_str(),
        ) else {
            return false;
        };
        if !self.engine.check_network_request(&request).should_block() {
            return false;
        }
        if !private {
            self.total += 1;
            let host = page.host_str().unwrap_or_default();
            if let Some(count) = self.per_host.get_mut(host) {
                *count += 1;
            } else {
                // Don't retain an unbounded host history during long sessions.
                if self.per_host.len() >= 1024 {
                    self.per_host.clear();
                }
                self.per_host.insert(host.to_owned(), 1);
            }
        }
        true
    }

    pub fn site_css(&self, page: &Url, private: bool) -> String {
        if !self.active(page, private) {
            return String::new();
        }
        hidden_css(
            self.engine
                .url_cosmetic_resources(page.as_str())
                .hide_selectors,
        )
    }

    /// Ask the engine only for generic selectors relevant to the document.
    /// No remote code, scriptlets or unbounded DOM observers run in the page.
    pub fn hide_placeholders(&self, view: &WebView, page: &Url, private: bool) {
        if !self.active(page, private) {
            return;
        }
        let rules = self.engine.url_cosmetic_resources(page.as_str());
        if rules.generichide {
            return;
        }
        let engine = self.engine.clone();
        let page = page.clone();
        let target = view.clone();
        view.evaluate_javascript(
            include_str!("../assets/web/cosmetic-keys.js"),
            move |result| {
                let Ok(servo::JSValue::String(keys)) = result else {
                    return;
                };
                if keys.len() > 96 * 1024 || target.url().as_ref() != Some(&page) {
                    return;
                }
                let Ok((classes, ids)) = serde_json::from_str::<(Vec<String>, Vec<String>)>(&keys)
                else {
                    return;
                };
                let selectors = engine.hidden_class_id_selectors(classes, ids, &rules.exceptions);
                apply_styles(&target, &page, &hidden_css(selectors));
            },
        );
    }
}

fn hidden_css(selectors: impl IntoIterator<Item = String>) -> String {
    let mut css = String::new();
    for selector in selectors {
        if selector.contains(['{', '}']) || selector.starts_with('@') {
            continue;
        }
        css.push_str(&selector);
        css.push_str("{display:none!important}\n");
    }
    css
}

/// The navigation may have changed by the time script runs. Match the
/// complete URL again, and pass CSS as a string, never as markup or code.
pub fn apply_styles(view: &WebView, page: &Url, css: &str) {
    if css.is_empty() || !web(page) {
        return;
    }
    let url = serde_json::to_string(page.as_str()).unwrap();
    let css = serde_json::to_string(css).unwrap();
    view.evaluate_javascript(
        format!(
            r#"(() => {{
      if (window !== top || location.href !== {url} || !document.documentElement) return;
      const style = document.createElement('style');
      style.textContent = {css};
      (document.head || document.documentElement).appendChild(style);
    }})()"#
        ),
        |_| {},
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    fn blocker() -> Blocker {
        Blocker {
            engine: Rc::new(compiled_rules()),
            policy: Policy::default(),
            total: 0,
            per_host: HashMap::new(),
        }
    }

    fn request(target: &str, destination: Destination, source: Option<&str>) -> WebResourceRequest {
        WebResourceRequest {
            method: "GET".parse().unwrap(),
            headers: Default::default(),
            url: Url::parse(target).unwrap().into(),
            destination,
            referrer_url: source.map(|url| Url::parse(url).unwrap().into()),
            is_for_main_frame: false,
            is_redirect: false,
        }
    }

    #[test]
    fn frame_rules_use_the_requesting_site_but_exceptions_and_counts_use_the_tab() {
        let mut blocker = blocker();
        let shop = Url::parse("https://shop.example/").unwrap();
        // EasyPrivacy exempts Stripe's own frame from its third-party rule
        // for m.stripe.com. A stripe.com frame is first-party to the request.
        let stripe = |source| request("https://m.stripe.com/6", Destination::None, source);
        for source in ["https://m.stripe.network/", "https://js.stripe.com/"] {
            assert!(!blocker.blocks(&shop, &stripe(Some(source)), false));
        }
        assert_eq!(blocker.blocked_count(), 0);

        let other = stripe(Some("https://frame.example/"));
        blocker.policy.exceptions.push("frame.example".into());
        assert!(blocker.blocks(&shop, &other, false));
        assert_eq!(blocker.blocked_for("shop.example"), 1);
        assert_eq!(blocker.blocked_for("frame.example"), 0);
        blocker.policy.exceptions.push("shop.example".into());
        assert!(!blocker.blocks(&shop, &other, false));
        assert!(blocker.blocks(&shop, &other, true));
        assert_eq!(blocker.blocked_count(), 1);
    }

    #[test]
    fn redirects_check_the_current_target_and_fall_back_to_the_tab_without_a_web_referrer() {
        let mut blocker = blocker();
        let page = Url::parse("https://shop.example/").unwrap();
        let mut load = request("https://shop.example/pay", Destination::None, None);
        assert!(!blocker.blocks(&page, &load, false));
        load.is_redirect = true;
        load.url = Url::parse("https://m.stripe.com/6").unwrap().into();
        assert!(blocker.blocks(&page, &load, false));
        load.referrer_url = Some(Url::parse("https://m.stripe.network/").unwrap().into());
        assert!(!blocker.blocks(&page, &load, false));
        load.referrer_url = Some(Url::parse("about:blank").unwrap().into());
        assert!(blocker.blocks(&page, &load, false));
        let stripe = Url::parse("https://m.stripe.network/").unwrap();
        assert!(!blocker.blocks(&stripe, &load, false));
        load.is_for_main_frame = true;
        assert!(!blocker.blocks(&page, &load, false));
        assert_eq!(blocker.blocked_count(), 2);
    }

    #[test]
    fn shipped_rules_protect_pages_and_keep_private_requests_out_of_counts() {
        let mut blocker = blocker();
        let page = Url::parse("https://news.example/").unwrap();
        let script = |url| request(url, Destination::Script, None);
        let tracker = script("https://www.google-analytics.com/analytics.js");
        let advert = script("https://pagead2.googlesyndication.com/pagead/js/adsbygoogle.js");
        let normal = script("https://news.example/article.js");
        assert!(blocker.active(&page, false));
        assert!(blocker.blocks(&page, &advert, false));
        assert!(blocker.blocks(&page, &tracker, true));
        assert!(!blocker.blocks(&page, &normal, false));
        assert_eq!(blocker.blocked_count(), 1);
        assert_eq!(blocker.blocked_for("news.example"), 1);
        blocker.policy.exceptions.push("news.example".into());
        assert!(!blocker.active(&page, false));
        assert!(blocker.active(&page, true));
        assert!(blocker.active(&Url::parse("https://sub.news.example/").unwrap(), false));
        assert!(!blocker.active(&Url::parse("heion://settings/").unwrap(), false));
        blocker.policy.disabled = true;
        assert!(!blocker.active(&page, true));
    }
}
