//! The admin panel's modules: what each feature adds to the sidebar.
//!
//! Each admin section declares `pub const MODULE: WebModule` next to its
//! pages (for example `app/admin/users.rs`), and [`modules`] lists them.
//! `app_domain::registry::modules` is the domain side; the tests below fail
//! when the two lists drift apart.
//!
//! See `docs/guides/add-backend-module.md`.

use app_domain::shared::Permission;
use topcoat::context::Cx;

use crate::app::admin;

/// Sidebar sections, top to bottom. A section shows only when the signed-in
/// admin can open at least one of its entries.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum NavSection {
    /// No heading: the dashboard.
    Overview,
    /// App users and their devices.
    People,
    /// Pages, FAQs, notices, banners, media.
    Content,
    /// Push notifications and emails.
    Engagement,
    /// Feedback and contact messages.
    Support,
    /// Logs, analytics, errors, health.
    Monitoring,
    /// Settings, app status, admins, roles.
    Administration,
}

impl NavSection {
    pub const ALL: [Self; 7] = [
        Self::Overview,
        Self::People,
        Self::Content,
        Self::Engagement,
        Self::Support,
        Self::Monitoring,
        Self::Administration,
    ];

    /// The heading shown above the section's links.
    #[must_use]
    pub fn heading(self) -> Option<&'static str> {
        match self {
            Self::Overview => None,
            Self::People => Some("People"),
            Self::Content => Some("Content"),
            Self::Engagement => Some("Engagement"),
            Self::Support => Some("Support"),
            Self::Monitoring => Some("Monitoring"),
            Self::Administration => Some("Administration"),
        }
    }

    /// A stable name for the section in the page (`data-nav-section`), so the
    /// admin script can remember which groups the admin opened.
    #[must_use]
    pub fn key(self) -> &'static str {
        match self {
            Self::Overview => "overview",
            Self::People => "people",
            Self::Content => "content",
            Self::Engagement => "engagement",
            Self::Support => "support",
            Self::Monitoring => "monitoring",
            Self::Administration => "administration",
        }
    }
}

/// One sidebar link.
#[derive(Clone, Copy)]
pub struct NavEntry {
    pub label: &'static str,
    pub section: NavSection,
    /// The permission the page's `permission_layer!` requires; `None` for
    /// pages every admin may open. Admins only see links they can open.
    pub permission: Option<Permission>,
    /// The page URL, e.g. `|cx| href!(index).resolve(cx)`.
    pub href: fn(&Cx) -> String,
    /// Highlight only on this exact URL, not on pages below it.
    pub exact: bool,
}

/// One feature in the admin panel.
#[derive(Clone, Copy)]
pub struct WebModule {
    /// The same key as the feature's `app_domain` module (`users`), or a
    /// web-only key such as `dashboard`.
    pub key: &'static str,
    pub nav: &'static [NavEntry],
}

/// Every admin panel module. The order inside a section is the sidebar order.
#[must_use]
pub fn modules() -> Vec<WebModule> {
    vec![
        admin::MODULE,
        admin::users::MODULE,
        admin::devices::MODULE,
        admin::landing::MODULE,
        admin::pages::MODULE,
        admin::legal::MODULE,
        admin::faqs::MODULE,
        admin::notices::MODULE,
        admin::banners::MODULE,
        admin::media::MODULE,
        admin::push::MODULE,
        admin::emails::MODULE,
        admin::feedback::MODULE,
        admin::app_analytics::MODULE,
        admin::web_analytics::MODULE,
        admin::login_analytics::MODULE,
        admin::app_errors::MODULE,
        admin::server_errors::MODULE,
        admin::outgoing_calls::MODULE,
        admin::rate_limits::MODULE,
        admin::audit_logs::MODULE,
        admin::jobs::MODULE,
        admin::system_health::MODULE,
        admin::app_status::MODULE,
        admin::features::MODULE,
        admin::settings::MODULE,
        admin::backups::MODULE,
        admin::admins::MODULE,
        admin::roles::MODULE,
    ]
}

/// Web modules with no domain module behind them.
#[cfg(test)]
const WEB_ONLY: [&str; 1] = ["dashboard"];

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use app_domain::registry::{self, permission_catalog};

    use super::{WEB_ONLY, modules};

    #[test]
    fn keys_are_unique() {
        let keys: Vec<_> = modules().iter().map(|module| module.key).collect();
        let unique: BTreeSet<_> = keys.iter().collect();
        assert_eq!(keys.len(), unique.len(), "duplicate web module in {keys:?}");
    }

    #[test]
    fn every_domain_module_has_a_web_module_and_back() {
        let web: BTreeSet<_> = modules().iter().map(|module| module.key).collect();
        let domain: BTreeSet<_> = registry::modules()
            .iter()
            .map(|module| module.key)
            .collect();

        for key in &domain {
            assert!(
                web.contains(key),
                "domain module `{key}` is missing from app_web::modules"
            );
        }
        for key in &web {
            assert!(
                domain.contains(key) || WEB_ONLY.contains(key),
                "web module `{key}` has no domain module; add it to WEB_ONLY if that is intended"
            );
        }
    }

    #[test]
    fn nav_permissions_exist_and_belong_to_their_module() {
        let catalog = permission_catalog();
        for module in modules() {
            for entry in module.nav {
                if let Some(permission) = entry.permission {
                    assert!(
                        catalog.contains(permission.key()),
                        "`{}` links with unknown permission `{permission}`",
                        entry.label
                    );
                    assert!(
                        permission.key().starts_with(&format!("{}.", module.key)),
                        "`{}` uses `{permission}` from another module",
                        entry.label
                    );
                }
            }
        }
    }
}
