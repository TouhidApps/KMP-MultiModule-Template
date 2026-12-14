//! The domain modules in this build, in one place.
//!
//! A *module* is one feature: its folder under `src/`, its tables, its admin
//! pages and its API. Each feature exposes `pub const MODULE: Module` in its
//! `mod.rs`, and [`modules`] lists them. The web crate has a matching list
//! (`app_web::modules`) for navigation; a test keeps the two in step.
//!
//! - **Add a feature:** create the folder, its `MODULE`, and add one line to
//!   [`modules`]. The order here is the order of the role editor.
//! - **Remove a feature:** delete its folders and its lines here and in
//!   `app_web::modules`, then add a migration that drops its tables.
//!
//! See `docs/guides/add-backend-module.md`.

use crate::{
    access, access::PermissionCatalog, admins, app_status, audit, shared::PermissionGroup, users,
};

/// One feature, as the rest of the system sees it.
#[derive(Debug, Clone, Copy)]
pub struct Module {
    /// Stable, lower case. Every permission of the module starts with
    /// `<key>.` (`users.view`). Never rename: roles store permission keys.
    pub key: &'static str,
    pub permissions: PermissionGroup,
}

/// Every domain module, in role-editor order.
#[must_use]
pub fn modules() -> Vec<Module> {
    vec![
        users::MODULE,
        app_status::MODULE,
        audit::MODULE,
        admins::MODULE,
        access::MODULE,
    ]
}

/// Every permission of every module.
#[must_use]
pub fn permission_catalog() -> PermissionCatalog {
    PermissionCatalog::new(
        modules()
            .into_iter()
            .map(|module| module.permissions)
            .collect(),
    )
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::{modules, permission_catalog};

    #[test]
    fn module_keys_are_unique() {
        let keys: Vec<_> = modules().iter().map(|module| module.key).collect();
        let unique: BTreeSet<_> = keys.iter().collect();
        assert_eq!(keys.len(), unique.len(), "duplicate module key in {keys:?}");
    }

    #[test]
    fn permissions_start_with_their_module_key() {
        for module in modules() {
            for info in module.permissions.permissions {
                let key = info.permission.key();
                let (prefix, action) = key.split_once('.').expect("<module>.<action>");
                assert_eq!(
                    prefix, module.key,
                    "`{key}` is not in module `{}`",
                    module.key
                );
                assert!(
                    !action.is_empty()
                        && action.chars().all(|c| c.is_ascii_lowercase() || c == '_'),
                    "bad permission key `{key}`"
                );
            }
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
