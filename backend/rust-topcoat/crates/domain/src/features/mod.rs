//! Feature switches: turn parts of the app on or off without a release.
//!
//! - Modules **declare** their switches in code (`FeatureDef`: key, label,
//!   default) and list them in their `MODULE`. Nothing needs seeding.
//! - Admins change a switch on `/admin/features`: on or off, and optionally
//!   only for some platforms, from a build number, or for a share of installs
//!   (rollout). Only changed switches are stored.
//! - The app reads its answers in `GET /api/v1/app/config`; server code asks
//!   [`FeatureSnapshot::is_on`], which honours on/off only.
//!
//! See `docs/features/feature-switches.md`.

mod model;
pub mod permissions;
mod repository;
mod service;

pub use model::{
    ClientInfo, FeatureCatalog, FeatureDef, FeatureRule, FeatureRuleInput, FeatureSnapshot,
    FeatureState, MAX_MIN_BUILD, StoredFeature, rollout_bucket,
};
pub use repository::FeatureRepository;
pub use service::{CACHE_SECONDS, FeatureSwitchService};

/// This feature in [`crate::registry::modules`].
pub const MODULE: crate::registry::Module = crate::registry::Module {
    key: "features",
    permissions: permissions::GROUP,
    settings: &[],
    features: &[],
    jobs: &[],
    schedules: &[],
};
