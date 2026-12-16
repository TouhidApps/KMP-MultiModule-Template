use std::sync::Arc;

use async_trait::async_trait;

use super::service::RateLimitsService;
use crate::jobs::{Job, JobDef, JobFailure, JobHandler, ScheduleDef};

pub const RATE_LIMITS_CLEANUP: JobDef = JobDef {
    kind: "rate_limits.cleanup",
    label: "Delete old API callers",
    max_attempts: 3,
};

pub(super) const SCHEDULES: &[ScheduleDef] = &[ScheduleDef {
    kind: RATE_LIMITS_CLEANUP.kind,
    cron: "35 4 * * *",
}];

pub struct CleanupRateLimits(pub Arc<RateLimitsService>);

#[async_trait]
impl JobHandler for CleanupRateLimits {
    async fn run(&self, _job: &Job) -> Result<(), JobFailure> {
        self.0.delete_old().await?;
        Ok(())
    }
}
