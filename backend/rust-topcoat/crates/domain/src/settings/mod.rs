//! Settings that admins change at runtime, without a deploy.
//!
//! - Features **declare** their settings in code (`SettingDef`: key, type,
//!   default, label, whether the app may read it) and list them in their
//!   `MODULE`. Nothing needs seeding: a setting nobody changed uses its default.
//! - The database stores only changed values, as text, plus a version number
//!   that grows on every save (`GET /api/v1/app/config` will use it as `ETag`).
//! - [`SettingsService::snapshot`] is cached in memory for a few seconds, so
//!   reading settings on every request costs nothing.
//!
//! See `docs/features/settings.md`.

pub mod general;
mod model;
pub mod permissions;
mod repository;
mod service;

pub use model::{
    SettingDef, SettingKind, SettingValue, SettingsCatalog, SettingsGroup, SettingsSnapshot,
    StoredSettings,
};
pub use repository::SettingsRepository;
pub use service::{CACHE_SECONDS, SettingsService};

/// This feature in [`crate::registry::modules`].
pub const MODULE: crate::registry::Module = crate::registry::Module {
    key: "settings",
    permissions: permissions::GROUP,
    settings: general::ALL,
    features: &[],
    jobs: &[],
    schedules: &[],
};
