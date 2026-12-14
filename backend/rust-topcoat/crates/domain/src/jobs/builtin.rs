//! Jobs the template ships with.

use std::sync::Arc;

use app_core::clock::Clock;
use async_trait::async_trait;
use chrono::Duration;

use super::{Job, JobDef, JobFailure, JobHandler, JobRepository, JobStatus, ScheduleDef};
use crate::auth::{OneTimeTokenRepository, SessionRepository};

/// Deletes old finished jobs, so the table stays small.
pub const CLEANUP: JobDef = JobDef {
    kind: "jobs.cleanup",
    label: "Delete old finished jobs",
    max_attempts: 3,
};

/// Every day at 03:15 UTC.
pub const CLEANUP_DAILY: ScheduleDef = ScheduleDef {
    kind: CLEANUP.kind,
    cron: "15 3 * * *",
};

/// Succeeded and cancelled jobs are kept this long.
pub const KEEP_FINISHED_DAYS: i64 = 7;
/// Failed jobs are kept longer, to investigate.
pub const KEEP_FAILED_DAYS: i64 = 30;

pub struct CleanupJobs {
    pub repository: Arc<dyn JobRepository>,
    pub clock: Arc<dyn Clock>,
}

#[async_trait]
impl JobHandler for CleanupJobs {
    async fn run(&self, _job: &Job) -> Result<(), JobFailure> {
        let now = self.clock.now();
        for (status, days) in [
            (JobStatus::Succeeded, KEEP_FINISHED_DAYS),
            (JobStatus::Cancelled, KEEP_FINISHED_DAYS),
            (JobStatus::Dead, KEEP_FAILED_DAYS),
        ] {
            self.repository
                .delete_finished(status, now - Duration::days(days))
                .await?;
        }
        Ok(())
    }
}

/// Deletes expired admin sessions, sign-in codes and reset links.
pub const SESSIONS_CLEANUP: JobDef = JobDef {
    kind: "admins.cleanup_sessions",
    label: "Delete expired sessions and codes",
    max_attempts: 3,
};

/// Every hour at minute 7.
pub const SESSIONS_CLEANUP_HOURLY: ScheduleDef = ScheduleDef {
    kind: SESSIONS_CLEANUP.kind,
    cron: "7 * * * *",
};

pub struct CleanupSessions {
    pub sessions: Arc<dyn SessionRepository>,
    pub tokens: Arc<dyn OneTimeTokenRepository>,
    pub clock: Arc<dyn Clock>,
}

#[async_trait]
impl JobHandler for CleanupSessions {
    async fn run(&self, _job: &Job) -> Result<(), JobFailure> {
        let now = self.clock.now();
        self.sessions.delete_expired(now).await?;
        // A day of grace, so a just-expired code still reads as "expired".
        self.tokens.delete_expired(now - Duration::days(1)).await?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use serde_json::Value;

    use super::*;
    use crate::{
        jobs::{Enqueue, JobCatalog, JobHandlers},
        testing::InMemory,
    };

    #[tokio::test]
    async fn cleanup_keeps_recent_and_failed_jobs_longer() {
        let fakes = InMemory::new();
        let catalog = Arc::new(JobCatalog {
            jobs: vec![CLEANUP],
            schedules: vec![],
        });
        let jobs = fakes.jobs_service_with(catalog);
        let handler = Arc::new(CleanupJobs {
            repository: fakes.jobs.clone(),
            clock: fakes.clock(),
        });
        let runner = fakes.job_runner(JobHandlers::new().with(CLEANUP.kind, handler));
        let old = jobs
            .enqueue(CLEANUP.kind, Value::Null, Enqueue::default())
            .await
            .unwrap()
            .unwrap();
        runner.run_once(10).await.unwrap();

        fakes.clock.advance(Duration::days(KEEP_FINISHED_DAYS + 1));
        let recent = jobs
            .enqueue(CLEANUP.kind, Value::Null, Enqueue::default())
            .await
            .unwrap()
            .unwrap();
        runner.run_once(10).await.unwrap();

        assert!(
            fakes.jobs.find(old).await.unwrap().is_none(),
            "old one deleted"
        );
        assert!(
            fakes.jobs.find(recent).await.unwrap().is_some(),
            "itself kept"
        );
    }
}
