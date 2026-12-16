//! Background work: which handler runs each job kind, and the loops that run
//! them in this process.
//!
//! - **Add a job:** declare a `JobDef` (and a `ScheduleDef` for recurring
//!   work) in the feature's `MODULE`, implement `JobHandler` next to its
//!   service, and register it in [`handlers`]. A test fails when a declared
//!   kind has no handler.
//! - Every server process runs [`spawn`] unless `JOB_WORKERS=0`. Workers on
//!   different servers never take the same job, and only one server queues
//!   each scheduled run.
//!
//! See `docs/features/jobs.md`.

use std::{sync::Arc, time::Duration};

use app_core::clock::Clock;
use app_domain::{
    app_errors::{
        APP_ERRORS_CLEANUP, APP_ERRORS_SPIKES, APP_ERRORS_SUMMARY, AppErrorsService, CheckSpikes,
        CleanupAppErrors, SendSummary,
    },
    auth::{OneTimeTokenRepository, SessionRepository},
    feedback::{CleanupFeedback, FEEDBACK_CLEANUP, FeedbackService},
    jobs::{
        JOB_TIMEOUT_SECONDS, JobFailure, JobHandlers, JobRepository, JobRunner, Scheduler,
        builtin::{CLEANUP, CleanupJobs, CleanupSessions, SESSIONS_CLEANUP},
    },
    push::{PushService, SEND_JOB, SendPushJob},
    users::account::{
        AppCodeRepository, AppTokenRepository, CleanupAppTokens, SignInHistoryRepository,
        TOKENS_CLEANUP,
    },
};

/// How often an idle worker looks for due jobs.
const POLL_INTERVAL: Duration = Duration::from_secs(2);
/// How often the scheduler checks the schedules (they have minute precision).
const SCHEDULER_INTERVAL: Duration = Duration::from_secs(20);
/// After a database error, wait this long before trying again.
const ERROR_BACKOFF: Duration = Duration::from_secs(10);
/// Jobs a worker takes per claim; each worker runs them one at a time.
const CLAIM_BATCH: i64 = 5;

/// What the handlers need.
pub struct HandlerDeps {
    pub jobs: Arc<dyn JobRepository>,
    pub sessions: Arc<dyn SessionRepository>,
    pub tokens: Arc<dyn OneTimeTokenRepository>,
    pub app_tokens: Arc<dyn AppTokenRepository>,
    pub app_codes: Arc<dyn AppCodeRepository>,
    pub sign_ins: Arc<dyn SignInHistoryRepository>,
    pub push: Arc<PushService>,
    pub feedback: Arc<FeedbackService>,
    pub app_errors: Arc<AppErrorsService>,
    pub clock: Arc<dyn Clock>,
}

/// One handler per declared job kind.
#[must_use]
pub fn handlers(deps: HandlerDeps) -> JobHandlers {
    JobHandlers::new()
        .with(
            CLEANUP.kind,
            Arc::new(CleanupJobs {
                repository: deps.jobs,
                clock: deps.clock.clone(),
            }),
        )
        .with(
            SESSIONS_CLEANUP.kind,
            Arc::new(CleanupSessions {
                sessions: deps.sessions,
                tokens: deps.tokens,
                clock: deps.clock.clone(),
            }),
        )
        .with(
            TOKENS_CLEANUP.kind,
            Arc::new(CleanupAppTokens {
                tokens: deps.app_tokens,
                codes: deps.app_codes,
                sign_ins: deps.sign_ins,
                clock: deps.clock,
            }),
        )
        .with(SEND_JOB.kind, Arc::new(SendPushJob(deps.push)))
        .with(
            FEEDBACK_CLEANUP.kind,
            Arc::new(CleanupFeedback(deps.feedback)),
        )
        .with(
            APP_ERRORS_SPIKES.kind,
            Arc::new(CheckSpikes(deps.app_errors.clone())),
        )
        .with(
            APP_ERRORS_SUMMARY.kind,
            Arc::new(SendSummary(deps.app_errors.clone())),
        )
        .with(
            APP_ERRORS_CLEANUP.kind,
            Arc::new(CleanupAppErrors(deps.app_errors)),
        )
}

/// The runner and scheduler on PostgreSQL, for `main`.
#[must_use]
pub fn postgres(
    pool: &app_infrastructure::db::Pool,
    push: Arc<PushService>,
    feedback: Arc<FeedbackService>,
    app_errors: Arc<AppErrorsService>,
) -> (Arc<JobRunner>, Arc<Scheduler>) {
    use app_infrastructure::postgres::{
        PgAppCodeRepository, PgAppTokenRepository, PgJobRepository, PgOneTimeTokenRepository,
        PgSessionRepository, PgSignInHistoryRepository,
    };

    let clock: Arc<dyn Clock> = Arc::new(app_core::clock::SystemClock);
    let jobs: Arc<dyn JobRepository> = Arc::new(PgJobRepository::new(pool.clone()));
    let handlers = handlers(HandlerDeps {
        jobs: jobs.clone(),
        sessions: Arc::new(PgSessionRepository::new(pool.clone())),
        tokens: Arc::new(PgOneTimeTokenRepository::new(pool.clone())),
        app_tokens: Arc::new(PgAppTokenRepository::new(pool.clone())),
        app_codes: Arc::new(PgAppCodeRepository::new(pool.clone())),
        sign_ins: Arc::new(PgSignInHistoryRepository::new(pool.clone())),
        push,
        feedback,
        app_errors,
        clock: clock.clone(),
    });
    (
        Arc::new(JobRunner::new(jobs.clone(), handlers, clock.clone())),
        Arc::new(Scheduler::new(
            jobs,
            Arc::new(app_domain::registry::job_catalog()),
            clock,
        )),
    )
}

/// Starts `workers` worker loops and the scheduler. Does nothing for 0.
pub fn spawn(runner: &Arc<JobRunner>, scheduler: Arc<Scheduler>, workers: u32) {
    if workers == 0 {
        tracing::info!("background jobs are off in this process (JOB_WORKERS=0)");
        return;
    }
    for worker in 0..workers {
        tokio::spawn(work(runner.clone(), worker));
    }
    tokio::spawn(schedule(scheduler));
    tracing::info!(workers, "background jobs started");
}

async fn work(runner: Arc<JobRunner>, worker: u32) {
    loop {
        let jobs = match runner.claim(CLAIM_BATCH).await {
            Ok(jobs) => jobs,
            Err(error) => {
                tracing::warn!(worker, %error, "could not claim jobs");
                tokio::time::sleep(ERROR_BACKOFF).await;
                continue;
            }
        };
        if jobs.is_empty() {
            tokio::time::sleep(POLL_INTERVAL).await;
            continue;
        }
        for job in jobs {
            let timeout = Duration::from_secs(JOB_TIMEOUT_SECONDS.unsigned_abs());
            let outcome = tokio::time::timeout(timeout, runner.run(&job))
                .await
                .unwrap_or_else(|_| {
                    Err(JobFailure::retry(format!(
                        "Stopped after {JOB_TIMEOUT_SECONDS} seconds."
                    )))
                });
            match &outcome {
                Ok(()) => tracing::info!(worker, kind = %job.kind, id = %job.id, "job succeeded"),
                Err(failure) => tracing::warn!(
                    worker,
                    kind = %job.kind,
                    id = %job.id,
                    attempt = job.attempts,
                    error = %failure.message,
                    "job failed"
                ),
            }
            if let Err(error) = runner.finish(&job, outcome).await {
                // The lease runs out and another worker retries the job.
                tracing::warn!(worker, id = %job.id, %error, "could not record a job's outcome");
            }
        }
    }
}

async fn schedule(scheduler: Arc<Scheduler>) {
    let mut interval = tokio::time::interval(SCHEDULER_INTERVAL);
    loop {
        interval.tick().await;
        match scheduler.tick().await {
            Ok(0) => {}
            Ok(queued) => tracing::info!(queued, "queued scheduled jobs"),
            Err(error) => tracing::warn!(%error, "scheduler tick failed"),
        }
    }
}

#[cfg(test)]
mod tests {
    use app_domain::{registry::job_catalog, testing::InMemory};

    use super::{HandlerDeps, handlers};

    #[test]
    fn every_declared_job_has_a_handler() {
        let fakes = InMemory::new();
        let handlers = handlers(HandlerDeps {
            jobs: fakes.jobs.clone(),
            sessions: fakes.sessions.clone(),
            tokens: fakes.tokens.clone(),
            app_tokens: fakes.app_tokens.clone(),
            app_codes: fakes.app_codes.clone(),
            sign_ins: fakes.sign_ins.clone(),
            push: std::sync::Arc::new(fakes.push_service()),
            feedback: std::sync::Arc::new(fakes.feedback_service()),
            app_errors: std::sync::Arc::new(
                fakes.app_errors_service(std::sync::Arc::new(fakes.settings_service())),
            ),
            clock: fakes.clock(),
        });

        for job in job_catalog().jobs {
            assert!(
                handlers.get(job.kind).is_some(),
                "no handler for `{}`",
                job.kind
            );
        }
    }
}
