//! Which features this build contains, in one place.
//!
//! Adding a feature: declare its `permissions::GROUP` and list it here (the
//! order is the order of the role editor). Removing one: delete the line.
//! Step 0.3 of `docs/ROADMAP.md` extends this into a full module registry
//! (navigation and scheduled jobs too).

use crate::access::PermissionCatalog;
use crate::{access, admins, app_status, audit, users};

#[must_use]
pub fn permission_catalog() -> PermissionCatalog {
    PermissionCatalog::new(vec![
        users::permissions::GROUP,
        app_status::permissions::GROUP,
        audit::permissions::GROUP,
        admins::permissions::GROUP,
        access::permissions::GROUP,
    ])
}

#[cfg(test)]
mod tests {
    use super::permission_catalog;

    #[test]
    fn every_key_is_unique_and_well_formed() {
        let catalog = permission_catalog();
        for key in catalog.keys() {
            let (feature, action) = key.split_once('.').expect("<feature>.<action>");
            let valid = |part: &str| {
                !part.is_empty() && part.chars().all(|c| c.is_ascii_lowercase() || c == '_')
            };
            assert!(
                valid(feature) && valid(action),
                "bad permission key `{key}`"
            );
        }
    }

    #[test]
    fn viewer_defaults_are_read_only() {
        let catalog = permission_catalog();
        let viewer = catalog.read_only();
        assert!(viewer.contains_key("users.view"));
        assert!(!viewer.contains_key("users.manage"));
    }
}
