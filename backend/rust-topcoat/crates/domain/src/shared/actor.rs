use std::{collections::BTreeSet, fmt};

use app_core::error::AppError;
use uuid::Uuid;

/// One thing an admin may do, such as `users.manage`.
///
/// Each feature declares its own permissions as constants (see
/// `users::permissions`) and lists them in a [`PermissionGroup`]. Keys are
/// stored in the database, so never rename one: add a new key and migrate.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Permission(&'static str);

impl Permission {
    /// `key` is `<feature>.<action>`, lower case with underscores.
    #[must_use]
    pub const fn new(key: &'static str) -> Self {
        Self(key)
    }

    #[must_use]
    pub const fn key(self) -> &'static str {
        self.0
    }

    /// `view` permissions only read data.
    #[must_use]
    pub fn is_read_only(self) -> bool {
        self.0
            .split_once('.')
            .is_some_and(|(_, action)| action == "view")
    }
}

impl fmt::Display for Permission {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.0)
    }
}

/// A permission with the text shown in the role editor.
#[derive(Debug, Clone, Copy)]
pub struct PermissionInfo {
    pub permission: Permission,
    pub label: &'static str,
    pub description: &'static str,
}

/// The permissions of one feature, shown together in the role editor.
#[derive(Debug, Clone, Copy)]
pub struct PermissionGroup {
    pub label: &'static str,
    pub permissions: &'static [PermissionInfo],
}

/// The permissions granted to a role.
///
/// The owner role holds [`PermissionSet::All`], so it keeps full access when a
/// new feature adds permissions. Other roles hold an explicit list of keys.
/// Keys that no feature declares any more are kept but never match.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PermissionSet {
    All,
    Only(BTreeSet<String>),
}

impl PermissionSet {
    #[must_use]
    pub fn none() -> Self {
        Self::Only(BTreeSet::new())
    }

    pub fn from_keys<I, S>(keys: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        Self::Only(keys.into_iter().map(Into::into).collect())
    }

    #[must_use]
    pub fn contains(&self, permission: Permission) -> bool {
        self.contains_key(permission.key())
    }

    #[must_use]
    pub fn contains_key(&self, key: &str) -> bool {
        match self {
            Self::All => true,
            Self::Only(keys) => keys.contains(key),
        }
    }

    /// The stored keys, empty for [`PermissionSet::All`].
    pub fn keys(&self) -> impl Iterator<Item = &str> {
        let keys = match self {
            Self::All => None,
            Self::Only(keys) => Some(keys.iter().map(String::as_str)),
        };
        keys.into_iter().flatten()
    }

    /// Whether every permission in `other` is also in `self`.
    #[must_use]
    pub fn covers(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::All, _) => true,
            (Self::Only(_), Self::All) => false,
            (Self::Only(mine), Self::Only(theirs)) => theirs.is_subset(mine),
        }
    }
}

/// The signed-in admin performing an action, as seen by services and the audit log.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Actor {
    pub admin_id: Uuid,
    pub email: String,
    pub role_name: String,
    pub permissions: PermissionSet,
}

impl Actor {
    #[must_use]
    pub fn can(&self, permission: Permission) -> bool {
        self.permissions.contains(permission)
    }

    /// Fails with `forbidden` unless the actor holds `permission`.
    /// Services call this on every change, never only the UI.
    pub fn require(&self, permission: Permission) -> Result<(), AppError> {
        if self.can(permission) {
            Ok(())
        } else {
            Err(AppError::Forbidden)
        }
    }

    #[must_use]
    pub fn is_owner(&self) -> bool {
        self.permissions == PermissionSet::All
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const VIEW: Permission = Permission::new("things.view");
    const MANAGE: Permission = Permission::new("things.manage");

    fn actor(permissions: PermissionSet) -> Actor {
        Actor {
            admin_id: Uuid::nil(),
            email: "a@example.com".into(),
            role_name: "Test".into(),
            permissions,
        }
    }

    #[test]
    fn only_listed_permissions_are_granted() {
        let reader = actor(PermissionSet::from_keys(["things.view"]));

        assert!(reader.can(VIEW));
        assert!(!reader.can(MANAGE));
        assert_eq!(reader.require(MANAGE).unwrap_err().code(), "forbidden");
        assert!(!reader.is_owner());
    }

    #[test]
    fn all_grants_permissions_added_later() {
        let owner = actor(PermissionSet::All);

        assert!(owner.can(Permission::new("future.manage")));
        assert!(owner.is_owner());
    }

    #[test]
    fn covers_is_a_subset_check() {
        let both = PermissionSet::from_keys(["things.view", "things.manage"]);
        let view = PermissionSet::from_keys(["things.view"]);

        assert!(both.covers(&view));
        assert!(!view.covers(&both));
        assert!(!both.covers(&PermissionSet::All));
        assert!(PermissionSet::All.covers(&both));
    }

    #[test]
    fn view_permissions_are_read_only() {
        assert!(VIEW.is_read_only());
        assert!(!MANAGE.is_read_only());
    }
}
