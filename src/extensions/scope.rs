use url::{Host, Position, Url};

pub(super) fn web(url: &Url) -> bool {
    matches!(url.scheme(), "http" | "https") && url.has_host()
}

/// Store pages and internal or credentialed URLs are off limits for every
/// extension surface, including CSS, network rules and tab metadata.
pub(super) fn regular(url: &Url) -> bool {
    web(url)
        && url.username().is_empty()
        && url.password().is_none()
        && url.as_str().len() <= 8192
        && url.host_str().is_some_and(|host| {
            ![
                "addons.mozilla.org",
                "chromewebstore.google.com",
                "chrome.google.com",
            ]
            .iter()
            .any(|d| at_or_below(host.trim_end_matches('.'), d))
        })
}

pub(super) fn domain(value: &str) -> Result<(), String> {
    // Use canonical ASCII names throughout, including punycode for IDNs. Do
    // not silently normalise escapes, credentials or implicit IPv4 forms.
    if value.is_empty()
        || value.len() > 253
        || value.split('.').any(|label| {
            label.is_empty()
                || label.len() > 63
                || label.starts_with('-')
                || label.ends_with('-')
                || !label
                    .bytes()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
        })
        || !Host::parse(value).is_ok_and(|host| host.to_string() == value)
    {
        return Err(format!(
            "Use an exact lowercase web host instead of {value:?}."
        ));
    }
    Ok(())
}

pub(super) fn at_or_below(host: &str, domain: &str) -> bool {
    host == domain || host.strip_suffix(domain).is_some_and(|s| s.ends_with('.'))
}

#[derive(Debug)]
pub(super) struct Pattern {
    scheme: String,
    host: String,
    subdomains: bool,
    path: String,
    prefix: bool,
}

impl Pattern {
    pub fn parse(raw: &str, grant: bool) -> Result<Self, String> {
        let invalid =
            || format!("Unsupported site pattern {raw:?}. Choose a specific HTTP or HTTPS host.");
        let (scheme, rest) = raw.split_once("://").ok_or_else(invalid)?;
        let (host, suffix) = rest.split_once('/').ok_or_else(invalid)?;
        if !matches!(scheme, "http" | "https" | "*")
            || host == "*"
            || raw.len() > 512
            || !raw.bytes().all(|c| c.is_ascii_graphic())
            || suffix.contains(['#', '\\'])
            || suffix.trim_end_matches('*').contains('*')
            || suffix.ends_with("**")
        {
            return Err(invalid());
        }
        if grant && suffix != "*" {
            return Err(
                "Host permissions must end in /*. Put path restrictions in matches.".into(),
            );
        }
        let subdomains = host.starts_with("*.");
        let host = host.strip_prefix("*.").unwrap_or(host);
        domain(host)?;
        if subdomains
            && (psl::domain_str(host).is_none() || host.parse::<std::net::Ipv4Addr>().is_ok())
        {
            return Err(invalid());
        }
        Ok(Self {
            scheme: scheme.into(),
            host: host.into(),
            subdomains,
            path: format!("/{}", suffix.trim_end_matches('*')),
            prefix: suffix.ends_with('*'),
        })
    }

    pub fn matches(&self, url: &Url) -> bool {
        let Some(host) = url.host_str() else {
            return false;
        };
        let path = &url[Position::BeforePath..Position::AfterQuery];
        (self.scheme == "*" || self.scheme == url.scheme())
            && (host == self.host || self.subdomains && at_or_below(host, &self.host))
            && (if self.prefix {
                path.starts_with(&self.path)
            } else {
                path == self.path
            })
    }

    pub fn covers(&self, pattern: &Self) -> bool {
        (self.scheme == "*" || self.scheme == pattern.scheme)
            && (self.subdomains && at_or_below(&pattern.host, &self.host)
                || !pattern.subdomains && self.host == pattern.host)
    }

    pub fn permits_host(&self, host: &str) -> bool {
        self.host == host || self.subdomains && at_or_below(host, &self.host)
    }
}
