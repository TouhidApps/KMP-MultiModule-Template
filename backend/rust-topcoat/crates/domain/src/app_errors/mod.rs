//! App error monitor: errors and crashes the app reports, grouped so that
//! one bug is one line however often it happens.
//!
//! - Anyone can call the endpoint, so reports are limited, masked
//!   ([`crate::shared::masked_text`]) and never linked to a user or an install.
//! - Stored per group: hourly counts by platform and version, and the newest
//!   [`MAX_SAMPLES`] samples. A crash loop therefore stays small.
//! - Jobs email spikes and a daily summary, and delete old data.
//! - Admins can turn reporting off; the app learns it from remote config and
//!   from the answer to its next report.
//!
//! See `docs/features/app-errors.md`.

mod emails;
mod fingerprint;
mod jobs;
mod model;
pub mod permissions;
mod repository;
mod service;
pub mod settings;

pub use emails::EMAILS;
pub use jobs::{
    APP_ERRORS_CLEANUP, APP_ERRORS_SPIKES, APP_ERRORS_SUMMARY, CheckSpikes, CleanupAppErrors,
    SendSummary,
};
pub use model::{
    ErrorCount, ErrorFilter, ErrorGroup, ErrorInput, ErrorReport, ErrorSample, ErrorSender,
    ErrorTotals, MAX_PER_REQUEST, MAX_SAMPLES,
};
pub use repository::{AppErrorRepository, SpikeQuery};
pub use service::{AppErrorsService, CHART_DAYS, ErrorDetails, Recorded};

pub use crate::shared::{ErrorStatus, hour_of};

/// This feature in [`crate::registry::modules`].
pub const MODULE: crate::registry::Module = crate::registry::Module {
    key: "app_errors",
    permissions: permissions::GROUP,
    settings: settings::ALL,
    features: &[],
    jobs: &[APP_ERRORS_SPIKES, APP_ERRORS_SUMMARY, APP_ERRORS_CLEANUP],
    schedules: jobs::SCHEDULES,
};
