use std::sync::Arc;

use async_trait::async_trait;

use super::service::AppAnalyticsService;
use crate::jobs::{Job, JobDef, JobFailure, JobHandler, ScheduleDef};

pub const APP_ANALYTICS_CLEANUP: JobDef = JobDef {
    kind: "app_analytics.cleanup",
    label: "Delete old app analytics",
    max_attempts: 3,
};

pub(super) const SCHEDULES: &[ScheduleDef] = &[ScheduleDef {
    kind: APP_ANALYTICS_CLEANUP.kind,
    cron: "5 4 * * *",
}];

pub struct CleanupAppAnalytics(pub Arc<AppAnalyticsService>);

#[async_trait]
impl JobHandler for CleanupAppAnalytics {
    async fn run(&self, _job: &Job) -> Result<(), JobFailure> {
        self.0.delete_old().await?;
        Ok(())
    }
}
