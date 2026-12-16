use std::sync::Arc;

use async_trait::async_trait;

use super::service::WebAnalyticsService;
use crate::jobs::{Job, JobDef, JobFailure, JobHandler, ScheduleDef};

pub const WEB_ANALYTICS_CLEANUP: JobDef = JobDef {
    kind: "web_analytics.cleanup",
    label: "Delete old web analytics",
    max_attempts: 3,
};

pub(super) const SCHEDULES: &[ScheduleDef] = &[ScheduleDef {
    kind: WEB_ANALYTICS_CLEANUP.kind,
    cron: "15 4 * * *",
}];

pub struct CleanupWebAnalytics(pub Arc<WebAnalyticsService>);

#[async_trait]
impl JobHandler for CleanupWebAnalytics {
    async fn run(&self, _job: &Job) -> Result<(), JobFailure> {
        self.0.delete_old().await?;
        Ok(())
    }
}
