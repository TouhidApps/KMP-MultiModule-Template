//! Web analytics: page views and visits of the public website, where
//! visitors come from, and clicks on the store buttons.
//!
//! - The server counts the pages it sends. There is **no script, no cookie
//!   and no visitor ID**, so nothing is stored on a visitor's device and
//!   nobody can be recognised, not even on their next page.
//! - A *visit* is a page view that came from outside the site. Links inside
//!   the site say so in their `Referer` header.
//! - Counts wait in memory and are saved every few seconds, so a page never
//!   waits for its own count.
//!
//! See `docs/features/web-analytics.md`.

mod jobs;
mod model;
pub mod permissions;
mod repository;
mod service;
pub mod settings;

pub use jobs::{CleanupWebAnalytics, WEB_ANALYTICS_CLEANUP};
pub use model::{Client, PageView, Utm, WebCounts, WebKind};
pub use repository::WebAnalyticsRepository;
pub use service::{WebAnalyticsService, WebReport};

/// This feature in [`crate::registry::modules`].
pub const MODULE: crate::registry::Module = crate::registry::Module {
    key: "web_analytics",
    permissions: permissions::GROUP,
    settings: settings::ALL,
    features: &[],
    jobs: &[WEB_ANALYTICS_CLEANUP],
    schedules: jobs::SCHEDULES,
};
