//! Settings navigation is transient. A tab owns its query and history, but
//! session restore only remembers the plain heion://settings URL.
use crate::l10n::text as tr;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum SettingsSection {
    Profiles,
    #[default]
    General,
    NewTab,
    Appearance,
    Sidebar,
    Privacy,
    Passwords,
    Websites,
    About,
}

impl SettingsSection {
    pub const ALL: [Self; 9] = [
        Self::Profiles,
        Self::General,
        Self::NewTab,
        Self::Appearance,
        Self::Sidebar,
        Self::Privacy,
        Self::Passwords,
        Self::Websites,
        Self::About,
    ];

    pub fn label(self) -> &'static str {
        tr(match self {
            Self::Profiles => "profiles-title",
            Self::General => "common-general",
            Self::NewTab => "settings-nav-new-tab",
            Self::Appearance => "common-appearance",
            Self::Sidebar => "settings-nav-sidebar",
            Self::Privacy => "settings-nav-privacy",
            Self::Passwords => "settings-nav-passwords",
            Self::Websites => "settings-nav-websites",
            Self::About => "settings-nav-about",
        })
    }

    pub fn from_path(path: &str) -> Option<Self> {
        Some(match path.trim_matches('/') {
            "profiles" => Self::Profiles,
            "general" => Self::General,
            "newtab" | "home" => Self::NewTab,
            "appearance" => Self::Appearance,
            "sidebar" | "tabs" => Self::Sidebar,
            "privacy" => Self::Privacy,
            "passwords" => Self::Passwords,
            "websites" => Self::Websites,
            "about" => Self::About,
            _ => return None,
        })
    }
}

#[derive(Default, Debug)]
pub struct SettingsPage {
    pub section: SettingsSection,
    pub query: String,
    pub offset: f32,
    pub selected: usize,
}

#[derive(Default)]
pub struct SettingsNavigation {
    pub page: SettingsPage,
    pub pending: Option<&'static str>,
    pub restore_scroll: bool,
    back: Vec<SettingsPage>,
    forward: Vec<SettingsPage>,
}

impl SettingsNavigation {
    pub fn open(&mut self, section: SettingsSection, target: Option<&'static str>) {
        if self.page.section != section || !self.page.query.is_empty() || target.is_some() {
            if self.back.len() >= 32 {
                self.back.remove(0);
            }
            self.back.push(std::mem::take(&mut self.page));
            self.forward.clear();
        }
        self.page.section = section;
        self.page.offset = 0.0;
        self.pending = target;
        self.restore_scroll = true;
    }

    pub fn query_changed(&mut self) {
        self.page.selected = 0;
        self.page.offset = 0.0;
        self.restore_scroll = true;
        self.pending = None;
        self.forward.clear();
    }

    pub fn can_return_to_results(&self) -> bool {
        self.back
            .last()
            .is_some_and(|page| !page.query.trim().is_empty())
    }

    pub fn travel(&mut self, forward: bool) {
        let (from, to) = if forward {
            (&mut self.forward, &mut self.back)
        } else {
            (&mut self.back, &mut self.forward)
        };
        if let Some(page) = from.pop() {
            to.push(std::mem::replace(&mut self.page, page));
            self.pending = None;
            self.restore_scroll = true;
        }
    }
}

impl super::Tab {
    pub fn store_settings_navigation(&mut self, nav: Box<SettingsNavigation>) {
        self.can_go_back = !nav.back.is_empty();
        self.can_go_forward = !nav.forward.is_empty();
        self.settings_navigation = Some(nav);
    }

    pub fn edit_settings_navigation(&mut self, change: impl FnOnce(&mut SettingsNavigation)) {
        if let Some(mut nav) = self.settings_navigation.take() {
            change(&mut nav);
            self.store_settings_navigation(nav);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::{Tab, TabId};

    #[test]
    fn directed_jump_then_back_restores_the_original_result_in_one_tab() {
        let mut tab = Tab::new_settings(TabId::from_raw(1));
        let other = Tab::new_settings(TabId::from_raw(2));
        tab.edit_settings_navigation(|nav| {
            nav.page.query = "camera".into();
            nav.page.offset = 120.0;
            nav.page.selected = 1;
            nav.open(SettingsSection::Websites, Some("site-permissions-title"));
            assert!(nav.page.query.is_empty() && nav.can_return_to_results());
        });
        assert!(tab.can_go_back);
        tab.edit_settings_navigation(|nav| {
            nav.travel(false);
            assert_eq!(nav.page.query, "camera");
            assert_eq!(nav.page.offset, 120.0);
            assert_eq!(nav.page.selected, 1);
            assert!(nav.pending.is_none());
        });
        assert!(tab.can_go_forward && !tab.can_go_back);
        tab.edit_settings_navigation(|nav| {
            nav.travel(true);
            assert_eq!(nav.page.section, SettingsSection::Websites);
            nav.travel(false);
            nav.query_changed();
        });
        assert!(!tab.can_go_forward);
        assert!(other.settings_navigation.unwrap().page.query.is_empty());
    }
}
