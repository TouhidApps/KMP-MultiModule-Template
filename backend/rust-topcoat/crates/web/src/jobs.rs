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
    app_analytics::{APP_ANALYTICS_CLEANUP, AppAnalyticsService, CleanupAppAnalytics},
    app_errors::{
        APP_ERRORS_CLEANUP, APP_ERRORS_SPIKES, APP_ERRORS_SUMMARY, AppErrorsService, CheckSpikes,
        CleanupAppErrors, SendSummary,
    },
    auth::{OneTimeTokenRepository, SessionRepository},
    backups::{BACKUPS_CREATE, BackupsService, CreateBackup},
    feedback::{CleanupFeedback, FEEDBACK_CLEANUP, FeedbackService},
    jobs::{
        JOB_TIMEOUT_SECONDS, Job, JobFailure, JobHandlers, JobRepository, JobRunner, Scheduler,
        builtin::{CLEANUP, CleanupJobs, CleanupSessions, SESSIONS_CLEANUP},
    },
    login_analytics::{CleanupLoginAnalytics, LOGIN_ANALYTICS_CLEANUP, LoginAnalyticsService},
    outgoing_calls::{CleanupOutgoingCalls, OUTGOING_CALLS_CLEANUP, OutgoingCallsService},
    push::{PushService, SEND_JOB, SendPushJob},
    rate_limits::{CleanupRateLimits, RATE_LIMITS_CLEANUP, RateLimitsService},
    server_errors::{CleanupServerErrors, SERVER_ERRORS_CLEANUP, ServerErrorsService},
    users::account::{
        AppCodeRepository, AppTokenRepository, CleanupAppTokens, SignInHistoryRepository,
        TOKENS_CLEANUP,
    },
    web_analytics::{CleanupWebAnalytics, WEB_ANALYTICS_CLEANUP, WebAnalyticsService},
};
use app_infrastructure::telemetry::job_span;
use tracing::Instrument;

use crate::AppState;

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
    pub app_analytics: Arc<AppAnalyticsService>,
    pub web_analytics: Arc<WebAnalyticsService>,
    pub login_analytics: Arc<LoginAnalyticsService>,
    pub app_errors: Arc<AppErrorsService>,
    pub server_errors: Arc<ServerErrorsService>,
    pub outgoing_calls: Arc<OutgoingCallsService>,
    pub rate_limits: Arc<RateLimitsService>,
    pub backups: Arc<BackupsService>,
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
            APP_ANALYTICS_CLEANUP.kind,
            Arc::new(CleanupAppAnalytics(deps.app_analytics)),
        )
        .with(
            WEB_ANALYTICS_CLEANUP.kind,
            Arc::new(CleanupWebAnalytics(deps.web_analytics)),
        )
        .with(
            LOGIN_ANALYTICS_CLEANUP.kind,
            Arc::new(CleanupLoginAnalytics(deps.login_analytics)),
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
        .with(
            SERVER_ERRORS_CLEANUP.kind,
            Arc::new(CleanupServerErrors(deps.server_errors)),
        )
        .with(
            OUTGOING_CALLS_CLEANUP.kind,
            Arc::new(CleanupOutgoingCalls(deps.outgoing_calls)),
        )
        .with(
            RATE_LIMITS_CLEANUP.kind,
            Arc::new(CleanupRateLimits(deps.rate_limits)),
        )
        .with(BACKUPS_CREATE.kind, Arc::new(CreateBackup(deps.backups)))
}

/// The runner and scheduler on PostgreSQL, for `main`.
#[must_use]
pub fn postgres(
    pool: &app_infrastructure::db::Pool,
    state: &AppState,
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
        push: state.push.clone(),
        feedback: state.feedback.clone(),
        app_analytics: state.app_analytics.clone(),
        web_analytics: state.web_analytics.clone(),
        login_analytics: state.login_analytics.clone(),
        app_errors: state.app_errors.clone(),
        server_errors: state.server_errors.clone(),
        outgoing_calls: state.outgoing_calls.clone(),
        rate_limits: state.rate_limits.clone(),
        backups: state.backups.clone(),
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
            let span = job_span(job.id, &job.kind);
            run(&runner, worker, job).instrument(span).await;
        }
    }
}

/// Runs one job and records how it ended. Only the last failed attempt is an
/// error: the ones before are tried again.
async fn run(runner: &Arc<JobRunner>, worker: u32, job: Job) {
    let outcome = attempt(runner, &job).await;
    match &outcome {
        Ok(()) => tracing::info!(worker, "job succeeded"),
        Err(failure) if failure.retry && job.attempts < job.max_attempts => {
            tracing::warn!(worker, attempt = job.attempts, error = %failure.message, "job failed; it will run again");
        }
        Err(failure) => {
            tracing::error!(worker, attempt = job.attempts, error = %failure.message, "job failed");
        }
    }
    if let Err(error) = runner.finish(&job, outcome).await {
        // The lease runs out and another worker retries the job.
        tracing::warn!(worker, %error, "could not record a job's outcome");
    }
}

/// In its own task, so a panic fails the job and not the worker.
async fn attempt(runner: &Arc<JobRunner>, job: &Job) -> Result<(), JobFailure> {
    let task = {
        let (runner, job) = (runner.clone(), job.clone());
        tokio::spawn(async move { runner.run(&job).await }.in_current_span())
    };
    let stop = task.abort_handle();
    let timeout = Duration::from_secs(JOB_TIMEOUT_SECONDS.unsigned_abs());
    match tokio::time::timeout(timeout, task).await {
        Ok(Ok(outcome)) => outcome,
        Ok(Err(_)) => Err(JobFailure::retry("The job panicked.".to_owned())),
        Err(_) => {
            stop.abort();
            Err(JobFailure::retry(format!(
                "Stopped after {JOB_TIMEOUT_SECONDS} seconds."
            )))
        }
    }
}

/// Between two saves of the website's counts.
const SAVE_WEB_COUNTS_EVERY: Duration = Duration::from_secs(5);
/// After a failed save, so a database that is away is not asked all the time.
const SAVE_WEB_COUNTS_PAUSE: Duration = Duration::from_secs(30);

/// Saves what the website counted, for as long as the server runs. Every
/// server does this, also one without job workers: the counts are in its
/// memory.
pub async fn save_web_counts(service: Arc<WebAnalyticsService>) {
    loop {
        tokio::time::sleep(SAVE_WEB_COUNTS_EVERY).await;
        if let Err(error) = service.save_counted().await {
            tracing::warn!(%error, "could not store website counts; trying again");
            tokio::time::sleep(SAVE_WEB_COUNTS_PAUSE).await;
        }
    }
}

/// Between two saves of the API's callers.
const SAVE_API_CALLS_EVERY: Duration = Duration::from_secs(10);

/// Saves who called the API, like [`save_web_counts`].
pub async fn save_api_calls(service: Arc<RateLimitsService>) {
    loop {
        tokio::time::sleep(SAVE_API_CALLS_EVERY).await;
        if let Err(error) = service.save_counted().await {
            tracing::warn!(%error, "could not store API calls; trying again");
            tokio::time::sleep(SAVE_WEB_COUNTS_PAUSE).await;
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
    use std::sync::Arc;

    use app_domain::{
        jobs::{Enqueue, Job, JobFailure, JobHandler, JobHandlers, JobRunner, builtin::CLEANUP},
        registry::job_catalog,
        testing::InMemory,
    };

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
            app_analytics: Arc::new(
                fakes.app_analytics_service(Arc::new(fakes.settings_service())),
            ),
            web_analytics: Arc::new(
                fakes.web_analytics_service(Arc::new(fakes.settings_service())),
            ),
            login_analytics: Arc::new(
                fakes.login_analytics_service(Arc::new(fakes.settings_service())),
            ),
            app_errors: std::sync::Arc::new(
                fakes.app_errors_service(std::sync::Arc::new(fakes.settings_service())),
            ),
            server_errors: std::sync::Arc::new(
                fakes.server_errors_service(std::sync::Arc::new(fakes.settings_service())),
            ),
            outgoing_calls: Arc::new(
                fakes.outgoing_calls_service(Arc::new(fakes.settings_service())),
            ),
            backups: Arc::new(fakes.backups_service(Arc::new(fakes.settings_service()))),
            rate_limits: Arc::new(fakes.rate_limits_service(Arc::new(fakes.settings_service()))),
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

    struct Panics;

    #[async_trait::async_trait]
    impl JobHandler for Panics {
        async fn run(&self, _job: &Job) -> Result<(), JobFailure> {
            panic!("a bug")
        }
    }

    #[tokio::test]
    async fn a_panicking_job_fails_and_the_worker_goes_on() {
        let fakes = InMemory::new();
        let handlers = JobHandlers::default().with(CLEANUP.kind, Arc::new(Panics));
        let runner = Arc::new(JobRunner::new(fakes.jobs.clone(), handlers, fakes.clock()));
        fakes
            .jobs_service()
            .enqueue(CLEANUP.kind, serde_json::Value::Null, Enqueue::default())
            .await
            .unwrap();
        let job = runner.claim(1).await.unwrap().remove(0);

        let outcome = super::attempt(&runner, &job).await;

        assert_eq!(outcome.unwrap_err().message, "The job panicked.");
    }
}
