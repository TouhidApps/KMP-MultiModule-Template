use std::sync::Arc;

use async_trait::async_trait;

use super::service::LoginAnalyticsService;
use crate::jobs::{Job, JobDef, JobFailure, JobHandler, ScheduleDef};

pub const LOGIN_ANALYTICS_CLEANUP: JobDef = JobDef {
    kind: "login_analytics.cleanup",
    label: "Delete old sign-in tries",
    max_attempts: 3,
};

pub(super) const SCHEDULES: &[ScheduleDef] = &[ScheduleDef {
    kind: LOGIN_ANALYTICS_CLEANUP.kind,
    cron: "25 4 * * *",
}];

pub struct CleanupLoginAnalytics(pub Arc<LoginAnalyticsService>);

#[async_trait]
impl JobHandler for CleanupLoginAnalytics {
    async fn run(&self, _job: &Job) -> Result<(), JobFailure> {
        self.0.delete_old().await?;
        Ok(())
    }
}
