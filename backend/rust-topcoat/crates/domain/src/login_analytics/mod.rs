//! Login analytics: every try to sign in, of admins and of app users, with
//! how it ended, the method, the address and the device, plus how many
//! people who start to sign up get an account.
//!
//! - The web layer records each try after the sign-in services answered, so
//!   those know nothing of this module. A try that cannot be recorded never
//!   stops a sign-in.
//! - Email addresses are not stored: only a fingerprint, to find and count
//!   the same person, and a hint (`a***@example.com`). What was typed as a
//!   password or code is never passed in.
//!
//! The history on a user's page is separate ([`crate::users::account`]).
//! See `docs/features/login-analytics.md`.

mod jobs;
mod model;
pub mod permissions;
mod repository;
mod service;
pub mod settings;

pub use jobs::{CleanupLoginAnalytics, LOGIN_ANALYTICS_CLEANUP};
pub use model::{
    Attempt, AttemptFilter, AttemptTally, Audience, Device, Funnel, Method, NewAttempt, Outcome,
    ResultFilter, email_fingerprint,
};
pub use repository::LoginAnalyticsRepository;
pub use service::{LoginAnalyticsService, LoginReport};

/// This feature in [`crate::registry::modules`].
pub const MODULE: crate::registry::Module = crate::registry::Module {
    key: "login_analytics",
    permissions: permissions::GROUP,
    settings: settings::ALL,
    features: &[],
    jobs: &[LOGIN_ANALYTICS_CLEANUP],
    schedules: jobs::SCHEDULES,
};
