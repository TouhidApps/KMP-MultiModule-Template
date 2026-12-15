//! The KMP app's end users, as managed from the admin panel.

pub mod account;
pub mod features;
mod model;
pub mod permissions;
mod repository;
mod service;

pub use model::{AppUser, UserFilter, UserStats, UserStatus};
pub use repository::UserRepository;
pub use service::{MAX_EXPORT_ROWS, UserExport, UsersService};

/// This feature in [`crate::registry::modules`].
pub const MODULE: crate::registry::Module = crate::registry::Module {
    key: "users",
    permissions: permissions::GROUP,
    settings: &[],
    features: features::ALL,
    jobs: &[account::TOKENS_CLEANUP],
    schedules: &[account::TOKENS_CLEANUP_HOURLY],
};
