//! Controls for the site data exposed by Servo's embedder.

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Selection {
    #[default]
    CookiesAndStorage,
    Cookies,
    SessionCookies,
}

impl Selection {
    pub const ALL: [Self; 3] = [Self::CookiesAndStorage, Self::Cookies, Self::SessionCookies];

    pub fn label(self) -> &'static str {
        crate::l10n::text(match self {
            Self::CookiesAndStorage => "browsing-data-cookies-and-storage",
            Self::Cookies => "browsing-data-all-cookies",
            Self::SessionCookies => "browsing-data-session-cookies",
        })
    }

    pub fn clear(self, manager: &servo::SiteDataManager) {
        use servo::StorageType;
        match self {
            Self::Cookies => manager.clear_cookies(None),
            Self::SessionCookies => manager.clear_session_cookies(None),
            Self::CookiesAndStorage => {
                let storage = StorageType::Local | StorageType::Session;
                let sites: Vec<_> = manager
                    .site_data(storage)
                    .iter()
                    .map(servo::SiteData::name)
                    .collect();
                let names: Vec<_> = sites.iter().map(String::as_str).collect();
                if !names.is_empty() {
                    manager.clear_site_data(&names, storage);
                }
                manager.clear_cookies(None);
            },
        }
    }
}

/// A site keeping data on this Mac, by registrable domain, and what it keeps.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct SiteEntry {
    pub name: String,
    pub cookies: bool,
    pub storage: bool,
}

impl SiteEntry {
    pub fn label(&self) -> &'static str {
        crate::l10n::text(match (self.cookies, self.storage) {
            (true, true) => "site-data-cookies-and-storage",
            (true, false) => "site-data-cookies",
            _ => "site-data-storage",
        })
    }
}

/// Every site keeping cookies or web storage, sorted by name.
pub(crate) fn sites(manager: &servo::SiteDataManager) -> Vec<SiteEntry> {
    use servo::StorageType;
    manager
        .site_data(StorageType::all())
        .iter()
        .map(|site| {
            let kinds = site.storage_types();
            SiteEntry {
                name: site.name(),
                cookies: kinds.contains(StorageType::Cookies),
                storage: kinds.intersects(StorageType::Local | StorageType::Session),
            }
        })
        .collect()
}

/// Remove everything one site keeps: its cookies, which signs out of it,
/// and its storage.
pub(crate) fn clear_site(manager: &servo::SiteDataManager, name: &str) {
    manager.clear_site_data(&[name], servo::StorageType::all());
}

#[cfg(test)]
mod tests {
    use super::SiteEntry;

    #[test]
    fn a_site_says_what_it_keeps() {
        let site = |cookies, storage| SiteEntry {
            name: "example.com".to_owned(),
            cookies,
            storage,
        };
        assert_eq!(
            site(true, true).label(),
            crate::l10n::text("site-data-cookies-and-storage")
        );
        assert_eq!(
            site(true, false).label(),
            crate::l10n::text("site-data-cookies")
        );
        assert_eq!(
            site(false, true).label(),
            crate::l10n::text("site-data-storage")
        );
        assert_ne!(site(true, false).label(), site(false, true).label());
    }
}
