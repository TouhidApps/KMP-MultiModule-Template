//! The job that deletes expired app tokens and codes.

use std::sync::Arc;

use app_core::clock::Clock;
use async_trait::async_trait;
use chrono::Duration;

use super::repository::{AppCodeRepository, AppTokenRepository};
use crate::jobs::{Job, JobDef, JobFailure, JobHandler, ScheduleDef};

pub const TOKENS_CLEANUP: JobDef = JobDef {
    kind: "users.cleanup_tokens",
    label: "Delete expired app sign-ins and codes",
    max_attempts: 3,
};

/// Every hour at minute 37.
pub const TOKENS_CLEANUP_HOURLY: ScheduleDef = ScheduleDef {
    kind: TOKENS_CLEANUP.kind,
    cron: "37 * * * *",
};

pub struct CleanupAppTokens {
    pub tokens: Arc<dyn AppTokenRepository>,
    pub codes: Arc<dyn AppCodeRepository>,
    pub clock: Arc<dyn Clock>,
}

#[async_trait]
impl JobHandler for CleanupAppTokens {
    async fn run(&self, _job: &Job) -> Result<(), JobFailure> {
        let now = self.clock.now();
        // Spent refresh tokens are kept until they expire: reusing one must
        // still be recognised, to revoke its family.
        self.tokens.delete_expired(now).await?;
        self.codes.delete_expired(now - Duration::days(1)).await?;
        Ok(())
    }
}
