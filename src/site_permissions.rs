//! What each site may do, kept in the profile.
//!
//! Servo asks the embedder every time a new document wants a capability and
//! remembers the answer only for that document's life. Heion keeps the
//! answer per origin and per capability, so a site asks once unless it is
//! set to ask each time. Website settings and the connection popover can
//! change each answer.
//!
//! Only the capabilities a person would recognise are kept: notifications,
//! location, camera and microphone. Anything else is asked every time, as
//! before. An opaque origin has no name to keep an answer under, so it is
//! never remembered either.
//!
//! Camera and microphone access is checked on every new request. Forgetting
//! a decision doesn't stop an existing stream. Other features can cache the
//! answer until the site loads another document.

use serde::{Deserialize, Serialize};

/// A capability Heion remembers answers for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Kind {
    Notifications,
    Location,
    Camera,
    Microphone,
}

impl Kind {
    /// The kind Servo's request is for, if it is one that is remembered.
    pub fn of(feature: servo::PermissionFeature) -> Option<Self> {
        use servo::PermissionFeature as F;
        match feature {
            F::Notifications => Some(Self::Notifications),
            F::Geolocation => Some(Self::Location),
            F::Camera => Some(Self::Camera),
            F::Microphone => Some(Self::Microphone),
            _ => None,
        }
    }

    pub fn label(self) -> &'static str {
        crate::l10n::text(match self {
            Self::Notifications => "site-permission-notifications",
            Self::Location => "site-permission-location",
            Self::Camera => "site-permission-camera",
            Self::Microphone => "site-permission-microphone",
        })
    }
}

/// What the person answered.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Decision {
    Allow,
    Block,
    /// Nothing is settled: the site is on the list, and asks every time.
    Ask,
}

impl Decision {
    /// The choices for a site, the most careful first.
    pub const CHOICES: [Self; 3] = [Self::Block, Self::Ask, Self::Allow];

    /// How things stand, for a list.
    pub fn label(self) -> &'static str {
        crate::l10n::text(match self {
            Self::Allow => "site-permission-allowed",
            Self::Block => "site-permission-blocked",
            Self::Ask => "site-permission-ask",
        })
    }

    /// The same as something to choose.
    pub fn choice(self) -> &'static str {
        crate::l10n::text(match self {
            Self::Allow => "site-permission-allow",
            Self::Block => "site-permission-block",
            Self::Ask => "site-permission-ask",
        })
    }
}

/// One remembered answer.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Grant {
    /// The origin that asked, as Servo serialises it: `https://example.com`.
    pub origin: String,
    pub kind: Kind,
    pub decision: Decision,
}

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
pub struct SitePermissions {
    /// Sorted by origin, then kind, so the settings list reads in order.
    grants: Vec<Grant>,
}

fn path() -> Option<std::path::PathBuf> {
    Some(crate::settings::data_dir()?.join("site-permissions.json"))
}

/// Whether an origin has a name to remember an answer under.
fn nameable(origin: &str) -> bool {
    !origin.is_empty() && origin != "null"
}

/// Keep the capture boundary independent of the remembered decision. A
/// grant can't authorise a background tab, an opaque origin or another site.
pub fn capture_origin(page: Option<&url::Url>, requester: &str, active: bool) -> Option<String> {
    let page = page?;
    let secure = match page.scheme() {
        "https" => true,
        "http" => match page.host()? {
            url::Host::Ipv4(address) => address.is_loopback(),
            url::Host::Ipv6(address) => address.is_loopback(),
            url::Host::Domain(host) => host == "localhost" || host.ends_with(".localhost"),
        },
        _ => false,
    };
    let origin = page.origin().ascii_serialization();
    (active && secure && origin != "null" && origin == requester).then_some(origin)
}

impl SitePermissions {
    pub fn load() -> Self {
        let mut loaded: Self = crate::store::load_or_default(path());
        loaded.grants.retain(|grant| nameable(&grant.origin));
        loaded
            .grants
            .sort_by(|a, b| (&a.origin, a.kind).cmp(&(&b.origin, b.kind)));
        loaded
    }

    /// Answers change only when someone clicks, so each is written at once.
    fn save(&self) {
        if !crate::store::save(path(), self) {
            log::warn!("could not save site permissions");
        }
    }

    /// The remembered answer for `origin` asking for `kind`.
    pub fn decision(&self, origin: &str, kind: Kind) -> Option<Decision> {
        self.grants
            .iter()
            .find(|grant| grant.origin == origin && grant.kind == kind)
            .map(|grant| grant.decision)
    }

    /// Every remembered answer, by origin.
    pub fn all(&self) -> &[Grant] {
        &self.grants
    }

    /// The remembered answers for one origin.
    pub fn for_origin<'a>(&'a self, origin: &'a str) -> impl Iterator<Item = &'a Grant> + 'a {
        self.grants
            .iter()
            .filter(move |grant| grant.origin == origin)
    }

    /// Remember an answer, replacing any earlier one. Returns whether
    /// anything changed.
    fn set(&mut self, origin: &str, kind: Kind, decision: Decision) -> bool {
        if !nameable(origin) {
            return false;
        }
        let key = (origin, kind);
        match self
            .grants
            .binary_search_by(|grant| (grant.origin.as_str(), grant.kind).cmp(&key))
        {
            Ok(index) if self.grants[index].decision == decision => false,
            Ok(index) => {
                self.grants[index].decision = decision;
                true
            },
            Err(index) => {
                self.grants.insert(
                    index,
                    Grant {
                        origin: origin.to_owned(),
                        kind,
                        decision,
                    },
                );
                true
            },
        }
    }

    /// Take a site's answer off the list, so it asks as if for the first
    /// time. Returns whether there was one.
    fn unset(&mut self, origin: &str, kind: Kind) -> bool {
        let before = self.grants.len();
        self.grants
            .retain(|grant| !(grant.origin == origin && grant.kind == kind));
        self.grants.len() != before
    }

    /// Remember an answer and write it to the profile.
    pub fn remember(&mut self, origin: &str, kind: Kind, decision: Decision) {
        if self.set(origin, kind, decision) {
            self.save();
        }
    }

    /// Forget an answer and write that to the profile.
    pub fn forget(&mut self, origin: &str, kind: Kind) {
        if self.unset(origin, kind) {
            self.save();
        }
    }
}

/// The origin of a page address, as Servo names a requesting document.
pub fn origin_of(url: &str) -> Option<String> {
    let origin = url::Url::parse(url).ok()?.origin();
    origin.is_tuple().then(|| origin.ascii_serialization())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_answer_is_kept_per_origin_and_kind_and_can_be_forgotten() {
        let mut permissions = SitePermissions::default();
        assert!(permissions.set("https://b.example", Kind::Camera, Decision::Allow));
        assert!(permissions.set("https://a.example", Kind::Location, Decision::Block));
        assert!(permissions.set("https://a.example", Kind::Camera, Decision::Allow));
        assert!(!permissions.set("https://a.example", Kind::Camera, Decision::Allow));
        assert!(permissions.set("https://a.example", Kind::Camera, Decision::Block));

        assert_eq!(
            permissions.decision("https://a.example", Kind::Camera),
            Some(Decision::Block)
        );
        assert_eq!(
            permissions.decision("https://a.example", Kind::Microphone),
            None
        );
        let order: Vec<_> = permissions
            .all()
            .iter()
            .map(|grant| (grant.origin.as_str(), grant.kind))
            .collect();
        assert_eq!(
            order,
            [
                ("https://a.example", Kind::Location),
                ("https://a.example", Kind::Camera),
                ("https://b.example", Kind::Camera),
            ]
        );
        assert_eq!(permissions.for_origin("https://a.example").count(), 2);

        assert!(permissions.unset("https://a.example", Kind::Location));
        assert!(!permissions.unset("https://a.example", Kind::Location));
        assert_eq!(
            permissions.decision("https://a.example", Kind::Location),
            None
        );
    }

    #[test]
    fn asking_each_time_is_kept_like_an_answer_and_can_be_changed() {
        let site = "https://meet.example";
        let mut permissions = SitePermissions::default();
        for decision in Decision::CHOICES {
            assert!(permissions.set(site, Kind::Camera, decision));
            assert_eq!(permissions.decision(site, Kind::Camera), Some(decision));
        }
        assert!(permissions.set(site, Kind::Camera, Decision::Ask));
        assert_eq!(permissions.all().len(), 1);
        let json = serde_json::to_string(&permissions).unwrap();
        assert!(json.contains("\"ask\""));
        let back: SitePermissions = serde_json::from_str(&json).unwrap();
        assert_eq!(back.decision(site, Kind::Camera), Some(Decision::Ask));
        assert_eq!(back.decision(site, Kind::Microphone), None);
    }

    #[test]
    fn an_opaque_origin_is_never_remembered() {
        let mut permissions = SitePermissions::default();
        assert!(!permissions.set("null", Kind::Notifications, Decision::Allow));
        assert!(!permissions.set("", Kind::Notifications, Decision::Allow));
        assert!(permissions.all().is_empty());
    }

    #[test]
    fn a_page_address_names_the_origin_servo_asks_with() {
        assert_eq!(
            origin_of("https://example.com/a/b?c").as_deref(),
            Some("https://example.com")
        );
        assert_eq!(
            origin_of("http://127.0.0.1:8765/form").as_deref(),
            Some("http://127.0.0.1:8765")
        );
        assert_eq!(origin_of("data:text/html,hi"), None);
        assert_eq!(origin_of("not a url"), None);
    }

    #[test]
    fn the_saved_file_reads_back() {
        let mut permissions = SitePermissions::default();
        permissions.set("https://example.com", Kind::Notifications, Decision::Allow);
        let json = serde_json::to_string(&permissions).unwrap();
        assert!(json.contains("\"notifications\""));
        assert!(json.contains("\"allow\""));
        let back: SitePermissions = serde_json::from_str(&json).unwrap();
        assert_eq!(back.all(), permissions.all());
    }

    #[test]
    fn capture_requires_a_secure_active_origin_including_the_port() {
        for origin in [
            "https://example.com:8443",
            "http://127.0.0.1:8000",
            "http://localhost",
            "http://[::1]",
        ] {
            let url = url::Url::parse(&format!("{origin}/meeting")).unwrap();
            assert_eq!(
                super::capture_origin(Some(&url), origin, true).as_deref(),
                Some(origin)
            );
            assert!(super::capture_origin(Some(&url), origin, false).is_none());
            assert!(super::capture_origin(Some(&url), "https://example.com", true).is_none());
        }
        for page in [
            "http://example.com",
            "http://localhost.example.com",
            "data:,test",
            "file:///call.html",
        ] {
            let url = url::Url::parse(page).unwrap();
            assert!(
                super::capture_origin(Some(&url), &url.origin().ascii_serialization(), true)
                    .is_none()
            );
        }
        assert!(super::capture_origin(None, "null", true).is_none());
    }
}
