//! Roles and permissions for admins.
//!
//! - Each feature declares its permissions in its own `permissions.rs`.
//! - [`crate::registry::permission_catalog`] lists every feature's group; the
//!   role editor shows it as a matrix.
//! - Roles are stored in the database. Three are built in: **Owner** (every
//!   permission, now and later; cannot be edited or deleted), **Admin** and
//!   **Viewer** (editable, not deletable). Teams add their own.
//!
//! Rules that stop privilege escalation live in [`RolesService`] and
//! [`crate::admins::AdminsService::change_role`]: nobody grants a permission
//! they do not hold, and only owners change or disable an owner.

mod catalog;
mod model;
pub mod permissions;
mod repository;
mod service;

pub use catalog::PermissionCatalog;
pub use model::{BuiltinRole, Role, RoleInput, RoleSummary};
pub use repository::RoleRepository;
pub use service::RolesService;

/// This feature in [`crate::registry::modules`].
pub const MODULE: crate::registry::Module = crate::registry::Module {
    key: "roles",
    permissions: permissions::GROUP,
    settings: &[],
    features: &[],
    jobs: &[],
    schedules: &[],
};
