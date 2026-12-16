//! Server error log: what goes wrong in this server, grouped so that one bug
//! is one line however often it happens.
//!
//! - Nothing calls this module to report an error. Every `tracing::error!`,
//!   panic and finally failed job is captured by
//!   `app_infrastructure::telemetry` and saved in the background.
//! - Errors of a request carry its ID, the one in the `X-Request-Id` answer
//!   header, so a user's report leads to the error.
//! - Texts are masked ([`crate::shared::masked_text`]). Bodies, query strings
//!   and real addresses of requests are never captured.
//!
//! See `docs/features/server-errors.md`.

mod jobs;
mod model;
pub mod permissions;
mod repository;
mod service;
pub mod settings;

pub use jobs::{CleanupServerErrors, SERVER_ERRORS_CLEANUP};
pub use model::{
    CapturedError, MAX_SAMPLES, ServerErrorFilter, ServerErrorGroup, ServerErrorReport,
    ServerErrorSample, ServerErrorSource, ServerErrorTotals,
};
pub use repository::ServerErrorRepository;
pub use service::{CHART_DAYS, ServerErrorDetails, ServerErrorsService};

/// This feature in [`crate::registry::modules`].
pub const MODULE: crate::registry::Module = crate::registry::Module {
    key: "server_errors",
    permissions: permissions::GROUP,
    settings: settings::ALL,
    features: &[],
    jobs: &[SERVER_ERRORS_CLEANUP],
    schedules: jobs::SCHEDULES,
};
