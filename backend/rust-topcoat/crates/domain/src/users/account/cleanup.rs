//! The job that deletes expired app tokens and codes.

use std::sync::Arc;

use app_core::clock::Clock;
use async_trait::async_trait;
use chrono::Duration;

use super::{
    history::{SIGN_IN_HISTORY_DAYS, SignInHistoryRepository},
    repository::{AppCodeRepository, AppTokenRepository},
};
use crate::jobs::{Job, JobDef, JobFailure, JobHandler, ScheduleDef};

pub const TOKENS_CLEANUP: JobDef = JobDef {
    kind: "users.cleanup_tokens",
    label: "Delete expired app sign-ins, codes and old sign-in history",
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
    pub sign_ins: Arc<dyn SignInHistoryRepository>,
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
        self.sign_ins
            .delete_before(now - Duration::days(SIGN_IN_HISTORY_DAYS))
            .await?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use uuid::Uuid;

    use super::*;
    use crate::{
        jobs::JobStatus,
        testing::InMemory,
        users::account::{SignInEvent, SignInMethod},
    };

    #[tokio::test]
    async fn old_sign_in_history_is_deleted() {
        let fakes = InMemory::new();
        let now = fakes.clock.now();
        for days_ago in [SIGN_IN_HISTORY_DAYS + 1, SIGN_IN_HISTORY_DAYS - 1] {
            fakes
                .sign_ins
                .record(&SignInEvent {
                    id: Uuid::now_v7(),
                    user_id: Uuid::nil(),
                    method: SignInMethod::Password,
                    ip: None,
                    user_agent: None,
                    at: now - Duration::days(days_ago),
                })
                .await
                .unwrap();
        }
        let handler = CleanupAppTokens {
            tokens: fakes.app_tokens.clone(),
            codes: fakes.app_codes.clone(),
            sign_ins: fakes.sign_ins.clone(),
            clock: fakes.clock(),
        };
        let job = Job {
            id: Uuid::now_v7(),
            kind: TOKENS_CLEANUP.kind.to_owned(),
            payload: serde_json::Value::Null,
            status: JobStatus::Running,
            attempts: 1,
            max_attempts: 3,
            run_at: now,
            locked_until: None,
            last_error: None,
            unique_key: None,
            created_at: now,
            finished_at: None,
        };

        handler.run(&job).await.unwrap();

        let kept = fakes.sign_ins.all();
        assert_eq!(kept.len(), 1);
        assert_eq!(kept[0].at, now - Duration::days(SIGN_IN_HISTORY_DAYS - 1));
    }
}
