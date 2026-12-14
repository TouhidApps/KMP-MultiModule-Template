use std::{fmt, str::FromStr};

use app_core::{
    error::AppError,
    pagination::{Cursor, Keyed},
};
use chrono::{DateTime, Utc};
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuditAction {
    AdminSignedIn,
    AdminSignedOut,
    UserSuspended,
    UserReactivated,
    MaintenanceUpdated,
    ReleasePolicyUpdated,
    AdminRegistered,
    AdminApproved,
    AdminDisabled,
    AdminEnabled,
    PasswordReset,
    AdminRoleChanged,
    RoleCreated,
    RoleUpdated,
    RoleDeleted,
    SettingsUpdated,
}

impl AuditAction {
    pub const ALL: [Self; 16] = [
        Self::AdminSignedIn,
        Self::AdminSignedOut,
        Self::UserSuspended,
        Self::UserReactivated,
        Self::MaintenanceUpdated,
        Self::ReleasePolicyUpdated,
        Self::AdminRegistered,
        Self::AdminApproved,
        Self::AdminDisabled,
        Self::AdminEnabled,
        Self::PasswordReset,
        Self::AdminRoleChanged,
        Self::RoleCreated,
        Self::RoleUpdated,
        Self::RoleDeleted,
        Self::SettingsUpdated,
    ];

    /// The value stored in the database and used in filters.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::AdminSignedIn => "admin.signed_in",
            Self::AdminSignedOut => "admin.signed_out",
            Self::UserSuspended => "user.suspended",
            Self::UserReactivated => "user.reactivated",
            Self::MaintenanceUpdated => "app_status.maintenance_updated",
            Self::ReleasePolicyUpdated => "app_status.release_policy_updated",
            Self::AdminRegistered => "admin.registered",
            Self::AdminApproved => "admin.approved",
            Self::AdminDisabled => "admin.disabled",
            Self::AdminEnabled => "admin.enabled",
            Self::PasswordReset => "admin.password_reset",
            Self::AdminRoleChanged => "admin.role_changed",
            Self::RoleCreated => "role.created",
            Self::RoleUpdated => "role.updated",
            Self::RoleDeleted => "role.deleted",
            Self::SettingsUpdated => "settings.updated",
        }
    }

    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::AdminSignedIn => "Signed in",
            Self::AdminSignedOut => "Signed out",
            Self::UserSuspended => "Suspended user",
            Self::UserReactivated => "Reactivated user",
            Self::MaintenanceUpdated => "Updated maintenance",
            Self::ReleasePolicyUpdated => "Updated release policy",
            Self::AdminRegistered => "Requested an account",
            Self::AdminApproved => "Approved admin",
            Self::AdminDisabled => "Disabled admin",
            Self::AdminEnabled => "Enabled admin",
            Self::PasswordReset => "Reset password",
            Self::AdminRoleChanged => "Changed admin role",
            Self::RoleCreated => "Created role",
            Self::RoleUpdated => "Updated role",
            Self::RoleDeleted => "Deleted role",
            Self::SettingsUpdated => "Changed settings",
        }
    }
}

impl FromStr for AuditAction {
    type Err = AppError;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        Self::ALL
            .into_iter()
            .find(|action| action.as_str() == value)
            .ok_or_else(|| AppError::field("action", "Unknown audit action."))
    }
}

impl fmt::Display for AuditAction {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// One immutable audit record.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditEntry {
    pub id: Uuid,
    pub actor_admin_id: Uuid,
    /// Copied at write time, so the entry still reads well if the admin is removed.
    pub actor_email: String,
    pub action: AuditAction,
    /// What was acted on, e.g. `user:0190…` or `platform:android`.
    pub target: Option<String>,
    pub created_at: DateTime<Utc>,
}

impl Keyed for AuditEntry {
    fn cursor(&self) -> Cursor {
        Cursor {
            created_at: self.created_at,
            id: self.id,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AuditFilter {
    pub action: Option<AuditAction>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_action_round_trips_through_its_stored_value() {
        for action in AuditAction::ALL {
            assert_eq!(action.as_str().parse::<AuditAction>().unwrap(), action);
        }
    }
}
