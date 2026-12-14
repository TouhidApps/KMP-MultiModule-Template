//! Background jobs and schedules.
//!
//! - Features declare job kinds ([`JobDef`]) and schedules ([`ScheduleDef`])
//!   in their `MODULE`, and give each kind a [`JobHandler`] in the
//!   composition root (`app_web::jobs`).
//! - [`JobsService::enqueue`] queues work; [`JobRunner`] runs it with retries;
//!   [`Scheduler`] queues scheduled runs. Every server may run both: claims
//!   use `FOR UPDATE SKIP LOCKED` and schedules move by compare-and-set.
//!
//! See `docs/features/jobs.md`.

pub mod builtin;
mod model;
pub mod permissions;
mod repository;
mod service;

pub use model::{
    JOB_TIMEOUT_SECONDS, Job, JobCatalog, JobDef, JobFailure, JobFilter, JobHandler, JobHandlers,
    JobStatus, LEASE_SECONDS, MAX_ERROR_CHARS, ScheduleDef, ScheduleState, retry_delay,
};
pub use repository::JobRepository;
pub use service::{Enqueue, JobRunner, JobsService, ScheduleView, Scheduler};

/// This module, as the registry sees it.
pub const MODULE: crate::registry::Module = crate::registry::Module {
    key: "jobs",
    permissions: permissions::GROUP,
    settings: &[],
    features: &[],
    jobs: &[builtin::CLEANUP],
    schedules: &[builtin::CLEANUP_DAILY],
};
