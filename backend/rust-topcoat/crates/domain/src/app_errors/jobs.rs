//! The scheduled work: alerts, the daily summary and the cleanup.

use std::sync::Arc;

use async_trait::async_trait;

use super::service::AppErrorsService;
use crate::jobs::{Job, JobDef, JobFailure, JobHandler, ScheduleDef};

pub const APP_ERRORS_SPIKES: JobDef = JobDef {
    kind: "app_errors.spikes",
    label: "Email app errors that suddenly happen often",
    max_attempts: 2,
};

pub const APP_ERRORS_SUMMARY: JobDef = JobDef {
    kind: "app_errors.daily_summary",
    label: "Email the daily summary of app errors",
    max_attempts: 3,
};

pub const APP_ERRORS_CLEANUP: JobDef = JobDef {
    kind: "app_errors.cleanup",
    label: "Delete app errors that no longer happen",
    max_attempts: 3,
};

pub(super) const SCHEDULES: &[ScheduleDef] = &[
    ScheduleDef {
        kind: APP_ERRORS_SPIKES.kind,
        cron: "*/15 * * * *",
    },
    // 09:05 in Dhaka.
    ScheduleDef {
        kind: APP_ERRORS_SUMMARY.kind,
        cron: "5 3 * * *",
    },
    ScheduleDef {
        kind: APP_ERRORS_CLEANUP.kind,
        cron: "35 3 * * *",
    },
];

pub struct CheckSpikes(pub Arc<AppErrorsService>);

#[async_trait]
impl JobHandler for CheckSpikes {
    async fn run(&self, _job: &Job) -> Result<(), JobFailure> {
        self.0.alert_spikes().await?;
        Ok(())
    }
}

pub struct SendSummary(pub Arc<AppErrorsService>);

#[async_trait]
impl JobHandler for SendSummary {
    async fn run(&self, _job: &Job) -> Result<(), JobFailure> {
        self.0.send_daily_summary().await?;
        Ok(())
    }
}

pub struct CleanupAppErrors(pub Arc<AppErrorsService>);

#[async_trait]
impl JobHandler for CleanupAppErrors {
    async fn run(&self, _job: &Job) -> Result<(), JobFailure> {
        self.0.delete_old().await?;
        Ok(())
    }
}
