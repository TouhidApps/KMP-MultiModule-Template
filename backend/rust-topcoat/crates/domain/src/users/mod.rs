//! The KMP app's end users, as managed from the admin panel.

pub mod account;
mod model;
pub mod permissions;
mod repository;
mod service;

pub use model::{AppUser, UserFilter, UserStats, UserStatus};
pub use repository::UserRepository;
pub use service::UsersService;

/// This feature in [`crate::registry::modules`].
pub const MODULE: crate::registry::Module = crate::registry::Module {
    key: "users",
    permissions: permissions::GROUP,
    settings: &[],
    jobs: &[account::TOKENS_CLEANUP],
    schedules: &[account::TOKENS_CLEANUP_HOURLY],
};
