//! App installs: what the KMP app reports on start (platform, version,
//! language, push token) and who is signed in on it. The basis for pushes
//! (Phase 3) and analytics (Phase 5). Docs: `docs/features/devices.md`.

mod model;
pub mod permissions;
mod repository;
mod service;

pub use model::{Device, DeviceCheckIn, DeviceFilter, DeviceStats};
pub use repository::DeviceRepository;
pub use service::{ACTIVE_DAYS, DevicesService};

/// This feature in [`crate::registry::modules`].
pub const MODULE: crate::registry::Module = crate::registry::Module {
    key: "devices",
    permissions: permissions::GROUP,
    settings: &[],
    features: &[],
    jobs: &[],
    schedules: &[],
};
