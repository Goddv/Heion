//! Per-site compatibility: the browser a site is told it is talking to, and
//! a way to report a site that Servo does not render properly.
//!
//! Sites match on the user agent, and some turn a browser away for what it
//! calls itself rather than for what it can do. The global switch in
//! Settings presents Heion as Firefox everywhere; this lets one site see
//! Chrome, Safari or Servo's own user agent instead. Servo reads the choice
//! from its `user_agent_site_overrides` preference, for each request and for
//! `navigator.userAgent`, so a change takes effect on the next load.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// What a site is told this browser is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Identity {
    Firefox,
    Chrome,
    Safari,
    /// Servo's own user agent, with its Servo token.
    Servo,
}

impl Identity {
    pub const ALL: [Identity; 4] = [
        Identity::Firefox,
        Identity::Chrome,
        Identity::Safari,
        Identity::Servo,
    ];

    pub fn label(self) -> &'static str {
        crate::l10n::text(match self {
            Identity::Firefox => "site-identity-firefox",
            Identity::Chrome => "site-identity-chrome",
            Identity::Safari => "site-identity-safari",
            Identity::Servo => "site-identity-servo",
        })
    }

    /// The user agent, for this platform. `servo` is Servo's own.
    fn user_agent(self, servo: &str) -> String {
        let platform = if cfg!(target_os = "macos") {
            "Macintosh; Intel Mac OS X 10_15_7"
        } else if cfg!(target_os = "windows") {
            "Windows NT 10.0; Win64; x64"
        } else {
            "X11; Linux x86_64"
        };
        match self {
            Identity::Firefox => crate::COMPAT_USER_AGENT.to_owned(),
            Identity::Chrome => format!(
                "Mozilla/5.0 ({platform}) AppleWebKit/537.36 (KHTML, like Gecko) \
                 Chrome/143.0.0.0 Safari/537.36"
            ),
            Identity::Safari => format!(
                "Mozilla/5.0 ({platform}) AppleWebKit/605.1.15 (KHTML, like Gecko) \
                 Version/26.1 Safari/605.1.15"
            ),
            Identity::Servo => servo.to_owned(),
        }
    }
}

/// The site a choice is kept under: the host, without a leading `www.`.
/// Servo applies it to the host's subdomains as well.
pub fn site_of(url: &str) -> Option<String> {
    let url = url::Url::parse(url).ok()?;
    if !matches!(url.scheme(), "http" | "https") {
        return None;
    }
    let host = url.host_str()?.trim_end_matches('.').to_ascii_lowercase();
    let host = host.strip_prefix("www.").unwrap_or(&host).to_owned();
    (!host.is_empty()).then_some(host)
}

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
pub struct SiteCompat {
    sites: BTreeMap<String, Identity>,
    /// Servo's own user agent, read at launch before Heion's setting
    /// replaces it.
    #[serde(skip)]
    servo_user_agent: String,
}

fn path() -> Option<std::path::PathBuf> {
    Some(crate::settings::data_dir()?.join("site-compatibility.json"))
}

impl SiteCompat {
    pub fn load(servo_user_agent: String) -> Self {
        let mut loaded: Self = crate::store::load_or_default(path());
        loaded
            .sites
            .retain(|site, _| !site.is_empty() && !site.contains(char::is_whitespace));
        loaded.servo_user_agent = servo_user_agent;
        loaded
    }

    pub fn identity(&self, site: &str) -> Option<Identity> {
        self.sites.get(site).copied()
    }

    /// Choose what `site` is told, or `None` to follow Settings. Saved at
    /// once.
    pub fn set(&mut self, site: &str, identity: Option<Identity>) {
        match identity {
            Some(identity) => self.sites.insert(site.to_owned(), identity),
            None => self.sites.remove(site),
        };
        if !crate::store::save(path(), self) {
            log::warn!("could not save site compatibility");
        }
    }

    /// Servo's `user_agent_site_overrides`: a host, a tab and a user agent
    /// on each line.
    pub fn preference(&self) -> String {
        self.sites
            .iter()
            .map(|(site, identity)| {
                format!("{site}\t{}", identity.user_agent(&self.servo_user_agent))
            })
            .collect::<Vec<_>>()
            .join("\n")
    }
}

/// A new issue on Heion's tracker about `url`, filled in for the reader to
/// check and send themselves. Only the page's address without its query or
/// fragment goes in, with the versions and what the site was told.
pub fn report_url(url: &str, identity: Option<Identity>, compat_default: bool) -> Option<String> {
    let mut page = url::Url::parse(url).ok()?;
    if !matches!(page.scheme(), "http" | "https") {
        return None;
    }
    page.set_query(None);
    page.set_fragment(None);
    let _ = page.set_username("");
    let _ = page.set_password(None);
    let host = page.host_str().unwrap_or_default().to_owned();
    let told = match identity {
        Some(identity) => identity.label(),
        None if compat_default => Identity::Firefox.label(),
        None => Identity::Servo.label(),
    };
    let os = if cfg!(target_os = "macos") {
        "macOS"
    } else if cfg!(target_os = "windows") {
        "Windows"
    } else {
        "Linux"
    };
    let body = format!(
        "**Page:** {page}\n\
         **Heion:** {heion} ({os}, {arch})\n\
         **Servo:** {servo}\n\
         **Presented as:** {told}\n\n\
         **What goes wrong?**\n\n\n\
         **What should happen?**\n\n",
        heion = crate::updates::installed_version(),
        arch = std::env::consts::ARCH,
        servo = env!("HEION_SERVO_VERSION"),
    );
    let mut issue = url::Url::parse("https://github.com/Goddv/Heion/issues/new").ok()?;
    issue
        .query_pairs_mut()
        .append_pair("title", &format!("Broken site: {host}"))
        .append_pair("body", &body);
    Some(issue.into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sites_are_hosts_without_www() {
        assert_eq!(
            site_of("https://www.Example.com/a?b").as_deref(),
            Some("example.com")
        );
        assert_eq!(
            site_of("http://m.example.com/").as_deref(),
            Some("m.example.com")
        );
        assert_eq!(site_of("heion://settings"), None);
        assert_eq!(site_of("file:///tmp/a.html"), None);
    }

    #[test]
    fn the_preference_is_one_line_per_site() {
        let mut compat = SiteCompat {
            servo_user_agent: "Servo/1".to_owned(),
            ..Default::default()
        };
        compat.sites.insert("a.com".to_owned(), Identity::Servo);
        compat.sites.insert("b.com".to_owned(), Identity::Chrome);
        let preference = compat.preference();
        let lines: Vec<_> = preference.lines().collect();
        assert_eq!(lines[0], "a.com\tServo/1");
        assert!(lines[1].starts_with("b.com\tMozilla/5.0 ("));
        assert!(lines[1].contains("Chrome/"));
    }

    #[test]
    fn a_report_leaves_out_the_query_and_credentials() {
        let report = report_url(
            "https://user:secret@example.com/path?token=1#frag",
            Some(Identity::Chrome),
            true,
        )
        .unwrap();
        assert!(report.starts_with("https://github.com/Goddv/Heion/issues/new?title=Broken+site"));
        assert!(!report.contains("token"));
        assert!(!report.contains("secret"));
        assert!(!report.contains("frag"));
        assert!(report.contains("example.com%2Fpath"));
    }
}
