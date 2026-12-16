//! How the server, its database, its jobs and the services it needs are doing.
//!
//! - Numbers come from [`SystemHealthRepository`] at the moment the page opens.
//! - Email, Firebase and file storage are tried for real by [`ServiceChecks`],
//!   apart from the page, because they can take seconds.
//! - Nothing is stored. [`SystemReport::problems`] decides what needs a look.
//!
//! See `docs/features/system-health.md`.

mod model;
pub mod permissions;
mod repository;
mod service;

pub use model::{
    BackupHealth, CheckedService, CheckedServices, DatabaseHealth, PoolHealth, QueueHealth,
    ServerInfo, SystemReport, TableSize,
};
pub use repository::{ServiceChecks, SystemHealthRepository};
pub use service::SystemHealthService;

/// This feature in [`crate::registry::modules`].
pub const MODULE: crate::registry::Module = crate::registry::Module {
    key: "system_health",
    permissions: permissions::GROUP,
    settings: &[],
    features: &[],
    jobs: &[],
    schedules: &[],
};
