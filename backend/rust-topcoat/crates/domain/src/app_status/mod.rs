//! What the KMP app should show on start: a maintenance screen, a soft update
//! dialog or a forced update. Admins edit it; `GET /api/v1/app/status` reads it.
//!
//! The server decides the update type from the platform and build number the
//! app sends, so the app never compares version strings itself.

mod model;
pub mod permissions;
mod repository;
mod rules;
mod service;

pub use model::{
    AppStatus, Maintenance, MaintenanceInput, Platform, ReleasePolicy, ReleasePolicyInput,
    UpdateType,
};
pub use repository::AppStatusRepository;
pub use rules::resolve_update;
pub use service::AppStatusService;

/// This feature in [`crate::registry::modules`].
pub const MODULE: crate::registry::Module = crate::registry::Module {
    key: "app_status",
    permissions: permissions::GROUP,
    settings: &[],
    features: &[],
    jobs: &[],
    schedules: &[],
};
