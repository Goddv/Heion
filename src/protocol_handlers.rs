//! Sites that open links of a scheme, such as `mailto:` or `web+music:`.
//!
//! A page offers itself with `navigator.registerProtocolHandler(scheme,
//! url)`. Servo checks the scheme (one of the safelisted ones, or `web+`
//! and letters) and that the handler address is HTTP(S), on the page's own
//! origin and has a `%s` in it, then asks the embedder. Heion asks the
//! person, keeps the answer in the profile so the site does not ask again,
//! and from then on opens links of that scheme on the handler page, with
//! the link in place of `%s`.
//!
//! One handler serves a scheme at a time: the one allowed last. Blocked
//! offers are kept too, so a site that was turned down is not asked about
//! again; Settings lists both, with a way to forget each.

use serde::{Deserialize, Serialize};
use url::Url;

/// What the person answered.
pub use crate::site_permissions::Decision;

/// One remembered answer to a site's offer.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Handler {
    /// The scheme, lowercase, without the colon: `mailto`.
    pub scheme: String,
    /// The handler address, with `%s` where the link goes.
    pub template: String,
    pub decision: Decision,
}

impl Handler {
    /// The host of the handler page, to name the site by.
    pub fn host(&self) -> String {
        Url::parse(&self.template)
            .ok()
            .and_then(|url| url.host_str().map(str::to_owned))
            .unwrap_or_else(|| self.template.clone())
    }
}

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
pub struct ProtocolHandlers {
    /// Sorted by scheme. Within a scheme an allowed handler comes first:
    /// it is the one in use.
    handlers: Vec<Handler>,
}

fn path() -> Option<std::path::PathBuf> {
    Some(crate::settings::data_dir()?.join("protocol-handlers.json"))
}

/// Whether a page may offer to handle `scheme`, by the rule Servo applies
/// before asking: kept here so a hand-edited profile cannot add others.
fn claimable(scheme: &str) -> bool {
    const SAFELISTED: &[&str] = &[
        "bitcoin",
        "ftp",
        "ftps",
        "geo",
        "im",
        "irc",
        "ircs",
        "magnet",
        "mailto",
        "matrix",
        "mms",
        "news",
        "nntp",
        "openpgp4fpr",
        "sftp",
        "sip",
        "sms",
        "smsto",
        "ssh",
        "tel",
        "urn",
        "webcal",
        "wtai",
        "xmpp",
    ];
    SAFELISTED.contains(&scheme)
        || scheme
            .strip_prefix("web+")
            .is_some_and(|rest| !rest.is_empty() && rest.bytes().all(|b| b.is_ascii_lowercase()))
}

/// Whether `template` is an address a handler may have.
fn usable_template(template: &str) -> bool {
    template.contains("%s")
        && Url::parse(template).is_ok_and(|url| matches!(url.scheme(), "http" | "https"))
}

impl ProtocolHandlers {
    pub fn load() -> Self {
        let mut loaded: Self = crate::store::load_or_default(path());
        loaded
            .handlers
            .retain(|handler| claimable(&handler.scheme) && usable_template(&handler.template));
        loaded.sort();
        loaded
    }

    fn sort(&mut self) {
        // Stable, so of two allowed handlers for a scheme (only a
        // hand-edited file has those) the first stays in use.
        self.handlers.sort_by(|a, b| {
            (&a.scheme, a.decision != Decision::Allow)
                .cmp(&(&b.scheme, b.decision != Decision::Allow))
        });
    }

    /// Answers change only when someone clicks, so each is written at once.
    fn save(&self) {
        if !crate::store::save(path(), self) {
            log::warn!("could not save protocol handlers");
        }
    }

    /// Every remembered answer, by scheme.
    pub fn all(&self) -> &[Handler] {
        &self.handlers
    }

    /// The remembered answer to `template` offering to handle `scheme`.
    pub fn decision(&self, scheme: &str, template: &str) -> Option<Decision> {
        self.handlers
            .iter()
            .find(|handler| handler.scheme == scheme && handler.template == template)
            .map(|handler| handler.decision)
    }

    /// Remember an answer. Allowing a handler puts it in use for its
    /// scheme, and the one used before is forgotten, so the site that had
    /// it may offer itself again. Returns whether anything changed.
    fn set(&mut self, scheme: &str, template: &str, decision: Decision) -> bool {
        if !claimable(scheme) || !usable_template(template) {
            return false;
        }
        if self.decision(scheme, template) == Some(decision) {
            return false;
        }
        self.handlers.retain(|handler| {
            handler.scheme != scheme
                || (handler.template != template
                    && !(decision == Decision::Allow && handler.decision == Decision::Allow))
        });
        self.handlers.push(Handler {
            scheme: scheme.to_owned(),
            template: template.to_owned(),
            decision,
        });
        self.sort();
        true
    }

    /// Forget an answer. Returns whether there was one.
    fn unset(&mut self, scheme: &str, template: &str) -> bool {
        let before = self.handlers.len();
        self.handlers
            .retain(|handler| !(handler.scheme == scheme && handler.template == template));
        self.handlers.len() != before
    }

    /// Remember an answer and write it to the profile.
    pub fn remember(&mut self, scheme: &str, template: &str, decision: Decision) {
        if self.set(scheme, template, decision) {
            self.save();
        }
    }

    /// Forget an answer and write that to the profile: an allowed handler
    /// stops opening links, and a blocked site may ask again.
    pub fn forget(&mut self, scheme: &str, template: &str) {
        if self.unset(scheme, template) {
            self.save();
        }
    }

    /// A page taking back its own offer. Only an allowed handler goes: a
    /// site that was blocked cannot clear that by unregistering.
    pub fn unregister(&mut self, scheme: &str, template: &str) {
        if self.take_back(scheme, template) {
            self.save();
        }
    }

    fn take_back(&mut self, scheme: &str, template: &str) -> bool {
        self.decision(scheme, template) == Some(Decision::Allow) && self.unset(scheme, template)
    }

    /// Where a link to `url` opens instead, when a site handles its scheme:
    /// the handler address with the link, percent-encoded, in place of the
    /// first `%s`.
    pub fn destination(&self, url: &Url) -> Option<Url> {
        let handler = self.handlers.iter().find(|handler| {
            handler.scheme == url.scheme() && handler.decision == Decision::Allow
        })?;
        destination(&handler.template, url)
    }
}

/// `template` with `url` in place of its first `%s`, percent-encoded with
/// the URL standard's component set, as the HTML standard asks.
fn destination(template: &str, url: &Url) -> Option<Url> {
    const COMPONENT: &percent_encoding::AsciiSet = &percent_encoding::CONTROLS
        .add(b' ')
        .add(b'"')
        .add(b'#')
        .add(b'<')
        .add(b'>')
        .add(b'?')
        .add(b'`')
        .add(b'{')
        .add(b'}')
        .add(b'/')
        .add(b':')
        .add(b';')
        .add(b'=')
        .add(b'@')
        .add(b'[')
        .add(b'\\')
        .add(b']')
        .add(b'^')
        .add(b'|')
        .add(b'$')
        .add(b'%')
        .add(b'&')
        .add(b'+')
        .add(b',');
    let encoded = percent_encoding::utf8_percent_encode(url.as_str(), COMPONENT).to_string();
    let filled = template.replacen("%s", &encoded, 1);
    Url::parse(&filled)
        .ok()
        .filter(|url| matches!(url.scheme(), "http" | "https"))
}

#[cfg(test)]
mod tests {
    use super::*;

    const MAIL: &str = "https://mail.example/compose?to=%s";
    const OTHER: &str = "https://other.example/send?u=%s";

    #[test]
    fn only_claimable_schemes_and_usable_addresses_are_kept() {
        let mut handlers = ProtocolHandlers::default();
        assert!(!handlers.set("http", MAIL, Decision::Allow));
        assert!(!handlers.set("web+", MAIL, Decision::Allow));
        assert!(!handlers.set("web+Music", MAIL, Decision::Allow));
        assert!(!handlers.set("mailto", "https://mail.example/compose", Decision::Allow));
        assert!(!handlers.set("mailto", "ftp://mail.example/%s", Decision::Allow));
        assert!(handlers.set("web+music", MAIL, Decision::Allow));
        assert!(handlers.set("mailto", MAIL, Decision::Allow));
        assert!(!handlers.set("mailto", MAIL, Decision::Allow));
    }

    #[test]
    fn the_handler_allowed_last_serves_the_scheme() {
        let mut handlers = ProtocolHandlers::default();
        handlers.set("mailto", MAIL, Decision::Allow);
        handlers.set("mailto", OTHER, Decision::Block);
        let link = Url::parse("mailto:ann@example.com?subject=Hi there").unwrap();
        assert_eq!(
            handlers.destination(&link).unwrap().as_str(),
            "https://mail.example/compose?to=mailto%3Aann%40example.com%3Fsubject%3DHi%2520there"
        );

        // Allowing another replaces the one in use; the blocked one was it.
        handlers.set("mailto", OTHER, Decision::Allow);
        assert_eq!(handlers.decision("mailto", MAIL), None);
        assert_eq!(
            handlers.destination(&link).unwrap().host_str(),
            Some("other.example")
        );
        assert_eq!(handlers.all().len(), 1);

        assert_eq!(
            handlers.destination(&Url::parse("tel:+15550100").unwrap()),
            None
        );
    }

    #[test]
    fn a_page_takes_back_only_an_allowed_offer() {
        let mut handlers = ProtocolHandlers::default();
        handlers.set("mailto", MAIL, Decision::Block);
        handlers.set("web+chat", OTHER, Decision::Allow);
        assert!(!handlers.take_back("mailto", MAIL));
        assert_eq!(handlers.decision("mailto", MAIL), Some(Decision::Block));
        assert!(handlers.take_back("web+chat", OTHER));
        assert_eq!(
            handlers.destination(&Url::parse("web+chat:x").unwrap()),
            None
        );
    }

    #[test]
    fn allowed_handlers_list_first_within_their_scheme() {
        let mut handlers = ProtocolHandlers::default();
        handlers.set("web+chat", OTHER, Decision::Block);
        handlers.set("mailto", OTHER, Decision::Block);
        handlers.set("mailto", MAIL, Decision::Allow);
        let order: Vec<_> = handlers
            .all()
            .iter()
            .map(|handler| (handler.scheme.as_str(), handler.decision))
            .collect();
        assert_eq!(
            order,
            [
                ("mailto", Decision::Allow),
                ("mailto", Decision::Block),
                ("web+chat", Decision::Block),
            ]
        );
        assert_eq!(handlers.all()[0].host(), "mail.example");
    }
}
