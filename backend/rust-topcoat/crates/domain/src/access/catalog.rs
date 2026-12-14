use std::collections::BTreeSet;

use crate::shared::{PermissionGroup, PermissionSet};

/// Every permission the running build knows, grouped by feature.
#[derive(Debug, Clone)]
pub struct PermissionCatalog {
    groups: Vec<PermissionGroup>,
}

impl PermissionCatalog {
    /// # Panics
    ///
    /// Panics when two groups declare the same key: a programming error that
    /// the catalog test catches.
    #[must_use]
    pub fn new(groups: Vec<PermissionGroup>) -> Self {
        let mut seen = BTreeSet::new();
        for info in groups.iter().flat_map(|group| group.permissions) {
            assert!(
                seen.insert(info.permission.key()),
                "permission `{}` is declared twice",
                info.permission
            );
        }
        Self { groups }
    }

    #[must_use]
    pub fn groups(&self) -> &[PermissionGroup] {
        &self.groups
    }

    #[must_use]
    pub fn contains(&self, key: &str) -> bool {
        self.keys().any(|known| known == key)
    }

    pub fn keys(&self) -> impl Iterator<Item = &'static str> + '_ {
        self.groups
            .iter()
            .flat_map(|group| group.permissions)
            .map(|info| info.permission.key())
    }

    /// `keys` plus the `view` permission of every feature where another
    /// permission is chosen: managing a feature needs its pages.
    #[must_use]
    pub fn with_implied_views(&self, keys: &[String]) -> BTreeSet<String> {
        let mut result: BTreeSet<String> = keys.iter().cloned().collect();
        for key in keys {
            if let Some((feature, _)) = key.split_once('.') {
                let view = format!("{feature}.view");
                if self.contains(&view) {
                    result.insert(view);
                }
            }
        }
        result
    }

    /// Every permission: the default for the built-in Admin role.
    #[must_use]
    pub fn everything(&self) -> PermissionSet {
        PermissionSet::from_keys(self.keys())
    }

    /// Only the `*.view` permissions: the default for the built-in Viewer role.
    #[must_use]
    pub fn read_only(&self) -> PermissionSet {
        PermissionSet::from_keys(
            self.groups
                .iter()
                .flat_map(|group| group.permissions)
                .filter(|info| info.permission.is_read_only())
                .map(|info| info.permission.key()),
        )
    }
}
