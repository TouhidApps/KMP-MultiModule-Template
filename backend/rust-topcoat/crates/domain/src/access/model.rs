use app_core::error::{AppResult, Validator};
use chrono::{DateTime, Utc};
use uuid::Uuid;

use super::catalog::PermissionCatalog;
use crate::shared::PermissionSet;

/// The roles created by the first roles migration. Their ids are fixed, so
/// code and SQL can refer to them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BuiltinRole {
    /// Every permission, including ones added later. Cannot be edited or deleted.
    Owner,
    /// Every permission that existed when the role was created. Editable.
    Admin,
    /// Read-only. New registrations get this role. Editable.
    Viewer,
}

impl BuiltinRole {
    pub const ALL: [Self; 3] = [Self::Owner, Self::Admin, Self::Viewer];

    #[must_use]
    pub fn id(self) -> Uuid {
        Uuid::from_u128(match self {
            Self::Owner => 0x0000_0000_0000_7000_8000_0000_0000_0001,
            Self::Admin => 0x0000_0000_0000_7000_8000_0000_0000_0002,
            Self::Viewer => 0x0000_0000_0000_7000_8000_0000_0000_0003,
        })
    }

    #[must_use]
    pub fn key(self) -> &'static str {
        match self {
            Self::Owner => "owner",
            Self::Admin => "admin",
            Self::Viewer => "viewer",
        }
    }

    #[must_use]
    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|role| role.key() == key)
    }

    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Owner => "Owner",
            Self::Admin => "Admin",
            Self::Viewer => "Viewer",
        }
    }

    #[must_use]
    pub fn description(self) -> &'static str {
        match self {
            Self::Owner => {
                "Full access, including features added later. Only owners can change other owners."
            }
            Self::Admin => "Can change everything except other owners.",
            Self::Viewer => "Can look at everything but change nothing.",
        }
    }

    /// The permissions this role starts with.
    #[must_use]
    pub fn default_permissions(self, catalog: &PermissionCatalog) -> PermissionSet {
        match self {
            Self::Owner => PermissionSet::All,
            Self::Admin => catalog.everything(),
            Self::Viewer => catalog.read_only(),
        }
    }

    /// The role as first created. Used by the in-memory fakes; the SQL
    /// migration creates the same rows.
    #[must_use]
    pub fn seed(self, catalog: &PermissionCatalog, created_at: DateTime<Utc>) -> Role {
        Role {
            id: self.id(),
            builtin: Some(self),
            name: self.name().to_owned(),
            description: self.description().to_owned(),
            permissions: self.default_permissions(catalog),
            created_at,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Role {
    pub id: Uuid,
    /// `None` for roles that admins created.
    pub builtin: Option<BuiltinRole>,
    pub name: String,
    pub description: String,
    pub permissions: PermissionSet,
    pub created_at: DateTime<Utc>,
}

impl Role {
    #[must_use]
    pub fn is_owner(&self) -> bool {
        self.builtin == Some(BuiltinRole::Owner)
    }
}

/// A role and how many admins have it, for the roles list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RoleSummary {
    pub role: Role,
    pub admin_count: u64,
}

pub const MAX_NAME_CHARS: usize = 50;
pub const MAX_DESCRIPTION_CHARS: usize = 200;

/// What the role editor submits.
#[derive(Debug, Clone, Default)]
pub struct RoleInput {
    pub name: String,
    pub description: String,
    pub permissions: Vec<String>,
}

impl RoleInput {
    /// Trims the text and checks it, and that every permission exists.
    /// Choosing `x.manage` also grants `x.view`.
    pub fn validate(
        &self,
        catalog: &PermissionCatalog,
    ) -> AppResult<(String, String, PermissionSet)> {
        let name = self.name.trim();
        let description = self.description.trim();
        let mut rules = Validator::new();
        rules
            .check(!name.is_empty(), "name", "Enter a name.")
            .check(
                name.chars().count() <= MAX_NAME_CHARS,
                "name",
                "Use at most 50 characters.",
            )
            .check(
                description.chars().count() <= MAX_DESCRIPTION_CHARS,
                "description",
                "Use at most 200 characters.",
            )
            .check(
                self.permissions.iter().all(|key| catalog.contains(key)),
                "permissions",
                "Choose permissions from the list.",
            );
        rules.finish()?;
        Ok((
            name.to_owned(),
            description.to_owned(),
            PermissionSet::Only(catalog.with_implied_views(&self.permissions)),
        ))
    }
}
