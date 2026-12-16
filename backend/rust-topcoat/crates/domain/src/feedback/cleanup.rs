//! The job that deletes the feedback of deleted accounts.

use std::sync::Arc;

use async_trait::async_trait;

use super::service::FeedbackService;
use crate::jobs::{Job, JobDef, JobFailure, JobHandler, ScheduleDef};

pub const FEEDBACK_CLEANUP: JobDef = JobDef {
    kind: "feedback.cleanup",
    label: "Delete the feedback and screenshots of deleted accounts",
    max_attempts: 3,
};

/// Every hour at minute 47.
pub const FEEDBACK_CLEANUP_HOURLY: ScheduleDef = ScheduleDef {
    kind: FEEDBACK_CLEANUP.kind,
    cron: "47 * * * *",
};

pub struct CleanupFeedback(pub Arc<FeedbackService>);

#[async_trait]
impl JobHandler for CleanupFeedback {
    async fn run(&self, _job: &Job) -> Result<(), JobFailure> {
        self.0.delete_orphans().await?;
        Ok(())
    }
}
