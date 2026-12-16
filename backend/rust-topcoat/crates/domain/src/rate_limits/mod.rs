//! Rate limits of the API, and who calls it most.
//!
//! - Every `/api/` call counts for its network address, its install
//!   (`X-Installation-Id`) and its signed-in user. One that is over the limit
//!   of any of them in the last minute is refused before it does any work.
//! - The counting is in memory ([`RateLimiter`]), so a call never waits for
//!   the database, and **each server counts for itself**.
//! - What admins see is saved every few seconds: all calls per hour, but only
//!   the callers that are busy or were refused.
//!
//! The stricter limits of single features (wrong passwords, codes by email,
//! feedback, reports) stay where they are; this one protects the server.
//!
//! See `docs/features/rate-limits.md`.

mod jobs;
mod limiter;
mod model;
pub mod permissions;
mod repository;
mod service;
pub mod settings;

pub use jobs::{CleanupRateLimits, RATE_LIMITS_CLEANUP};
pub use limiter::{BUSY_CALLS_PER_HOUR, RateLimiter};
pub use model::{BlockedCall, BlockedTimes, CallCounts, CallTally, Caller, CallerKind, Report};
pub use repository::RateLimitRepository;
pub use service::{OverLimit, RateLimitsService};

/// This feature in [`crate::registry::modules`].
pub const MODULE: crate::registry::Module = crate::registry::Module {
    key: "rate_limits",
    permissions: permissions::GROUP,
    settings: settings::ALL,
    features: &[],
    jobs: &[RATE_LIMITS_CLEANUP],
    schedules: jobs::SCHEDULES,
};
