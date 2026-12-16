//! App analytics: which screens are opened, what is clicked, which business
//! events happen, and how many installs are active.
//!
//! - Only **counts per day** are kept, plus one row per active install and
//!   day. There is no list of who did what, and nothing links to a user.
//! - The app sends names only (`screen_view`, `profile`, `save_button`).
//!   Anything that is not a plain name is dropped, so no typed text or
//!   personal data can be stored.
//!
//! See `docs/features/app-analytics.md`.

mod jobs;
mod model;
pub mod permissions;
mod repository;
mod service;
pub mod settings;

pub use jobs::{APP_ANALYTICS_CLEANUP, CleanupAppAnalytics};
pub use model::{
    EventBatch, EventCount, EventInput, EventKey, EventKind, EventSender, MAX_PER_REQUEST, Period,
    VersionCount,
};
pub use repository::AppAnalyticsRepository;
pub use service::{AnalyticsReport, AppAnalyticsService, EventsRecorded};

/// This feature in [`crate::registry::modules`].
pub const MODULE: crate::registry::Module = crate::registry::Module {
    key: "app_analytics",
    permissions: permissions::GROUP,
    settings: settings::ALL,
    features: &[],
    jobs: &[APP_ANALYTICS_CLEANUP],
    schedules: jobs::SCHEDULES,
};
