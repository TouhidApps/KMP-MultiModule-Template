//! Managing admin accounts: approving registrations, disabling and enabling,
//! and changing an admin's role.

pub mod permissions;
mod service;

pub use service::AdminsService;

/// This feature in [`crate::registry::modules`].
pub const MODULE: crate::registry::Module = crate::registry::Module {
    key: "admins",
    permissions: permissions::GROUP,
    settings: &[],
    features: &[],
    jobs: &[crate::jobs::builtin::SESSIONS_CLEANUP],
    schedules: &[crate::jobs::builtin::SESSIONS_CLEANUP_HOURLY],
};
