//! Outgoing call log: what this server asks of other services (push, email,
//! sign-in providers, file storage), how long it took and what went wrong.
//!
//! - The adapters in `app_infrastructure` note each call in a
//!   [`CallRecorder`], which only keeps it in memory: a call never waits for
//!   its own log entry. The server saves what is there every few seconds.
//! - **Every** call is counted, per hour. Single calls are listed too, except
//!   the successful ones of which there can be thousands a minute
//!   ([`Operation::only_counted`]).
//! - Addresses, tokens, recipients and contents are never passed in, and
//!   error texts are masked ([`crate::shared::masked_text`]).
//!
//! See `docs/features/outgoing-calls.md`.

mod jobs;
mod model;
pub mod permissions;
mod recorder;
mod repository;
mod service;
pub mod settings;

pub use jobs::{CleanupOutgoingCalls, OUTGOING_CALLS_CLEANUP};
pub use model::{
    CallBatch, CallFilter, CallStats, CallTally, FinishedCall, Operation, OutgoingCall, Provider,
};
pub use recorder::CallRecorder;
pub use repository::OutgoingCallRepository;
pub use service::OutgoingCallsService;

/// This feature in [`crate::registry::modules`].
pub const MODULE: crate::registry::Module = crate::registry::Module {
    key: "outgoing_calls",
    permissions: permissions::GROUP,
    settings: settings::ALL,
    features: &[],
    jobs: &[OUTGOING_CALLS_CLEANUP],
    schedules: jobs::SCHEDULES,
};
