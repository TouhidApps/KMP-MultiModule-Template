use std::sync::Arc;

use app_core::{
    clock::Clock,
    error::{AppError, AppResult},
    pagination::{Page, PageRequest},
};
use chrono::{DateTime, Duration, Utc};
use uuid::Uuid;

use super::{
    Job, JobCatalog, JobDef, JobFailure, JobFilter, JobHandlers, JobRepository, JobStatus,
    LEASE_SECONDS, MAX_ERROR_CHARS, ScheduleDef, ScheduleState, permissions::MANAGE, retry_delay,
};
use crate::{
    audit::{AuditAction, AuditService},
    shared::Actor,
};

/// Options for [`JobsService::enqueue`].
#[derive(Debug, Clone, Default)]
pub struct Enqueue {
    /// Run later instead of as soon as a worker is free.
    pub delay: Option<Duration>,
    /// Skip when a job with this key is already waiting or running
    /// (`push.send:<campaign id>`).
    pub unique_key: Option<String>,
}

fn new_job(
    def: &JobDef,
    payload: serde_json::Value,
    run_at: DateTime<Utc>,
    unique_key: Option<String>,
    now: DateTime<Utc>,
) -> Job {
    Job {
        id: Uuid::now_v7(),
        kind: def.kind.to_owned(),
        payload,
        status: JobStatus::Queued,
        attempts: 0,
        max_attempts: def.max_attempts,
        run_at,
        locked_until: None,
        last_error: None,
        unique_key,
        created_at: now,
        finished_at: None,
    }
}

/// A schedule with its stored state (`None` until the scheduler first runs).
#[derive(Debug, Clone)]
pub struct ScheduleView {
    pub def: ScheduleDef,
    pub label: &'static str,
    pub state: Option<ScheduleState>,
}

/// Queues jobs and lets admins see and steer them.
pub struct JobsService {
    repository: Arc<dyn JobRepository>,
    audit: Arc<AuditService>,
    catalog: Arc<JobCatalog>,
    clock: Arc<dyn Clock>,
}

impl JobsService {
    pub fn new(
        repository: Arc<dyn JobRepository>,
        audit: Arc<AuditService>,
        catalog: Arc<JobCatalog>,
        clock: Arc<dyn Clock>,
    ) -> Self {
        Self {
            repository,
            audit,
            catalog,
            clock,
        }
    }

    #[must_use]
    pub fn catalog(&self) -> &JobCatalog {
        &self.catalog
    }

    /// Queues a job of a declared kind. `Ok(None)` when `unique_key` is
    /// already waiting or running.
    pub async fn enqueue(
        &self,
        kind: &str,
        payload: serde_json::Value,
        options: Enqueue,
    ) -> AppResult<Option<Uuid>> {
        let def = self
            .catalog
            .job(kind)
            .ok_or_else(|| AppError::Internal(format!("job kind `{kind}` is not declared")))?;
        let now = self.clock.now();
        let job = new_job(
            def,
            payload,
            now + options.delay.unwrap_or_default(),
            options.unique_key,
            now,
        );
        Ok(self.repository.insert(&job).await?.then_some(job.id))
    }

    pub async fn list(&self, filter: &JobFilter, page: &PageRequest) -> AppResult<Page<Job>> {
        self.repository.list(filter, page).await
    }

    /// Jobs per status, every status present.
    pub async fn counts(&self) -> AppResult<Vec<(JobStatus, i64)>> {
        let stored = self.repository.counts().await?;
        Ok(JobStatus::ALL
            .into_iter()
            .map(|status| {
                let count = stored
                    .iter()
                    .find(|(found, _)| *found == status)
                    .map_or(0, |(_, count)| *count);
                (status, count)
            })
            .collect())
    }

    pub async fn schedules(&self) -> AppResult<Vec<ScheduleView>> {
        let states = self.repository.schedules().await?;
        Ok(self
            .catalog
            .schedules
            .iter()
            .map(|def| ScheduleView {
                def: *def,
                label: self.catalog.job(def.kind).map_or(def.kind, |job| job.label),
                state: states.iter().find(|state| state.kind == def.kind).cloned(),
            })
            .collect())
    }

    /// Runs a failed or cancelled job again, with fresh attempts.
    pub async fn retry(&self, actor: &Actor, id: Uuid) -> AppResult<()> {
        actor.require(MANAGE)?;
        let job = self.repository.find(id).await?.ok_or(AppError::NotFound)?;
        if !self.repository.requeue(id, self.clock.now()).await? {
            return Err(AppError::Conflict(
                "Only failed or cancelled jobs can be retried.".into(),
            ));
        }
        self.audit
            .record(actor, AuditAction::JobRetried, Some(self.target(&job)))
            .await?;
        Ok(())
    }

    pub async fn cancel(&self, actor: &Actor, id: Uuid) -> AppResult<()> {
        actor.require(MANAGE)?;
        let job = self.repository.find(id).await?.ok_or(AppError::NotFound)?;
        if !self.repository.cancel(id, self.clock.now()).await? {
            return Err(AppError::Conflict(
                "Only jobs that have not started can be cancelled.".into(),
            ));
        }
        self.audit
            .record(actor, AuditAction::JobCancelled, Some(self.target(&job)))
            .await?;
        Ok(())
    }

    /// Queues a scheduled job now, outside its schedule.
    pub async fn run_now(&self, actor: &Actor, kind: &str) -> AppResult<()> {
        actor.require(MANAGE)?;
        let def = self.catalog.schedule(kind).ok_or(AppError::NotFound)?;
        let queued = self
            .enqueue(
                def.kind,
                serde_json::Value::Null,
                Enqueue {
                    delay: None,
                    unique_key: Some(schedule_key(def.kind)),
                },
            )
            .await?;
        if queued.is_none() {
            return Err(AppError::Conflict(
                "This job is already waiting or running.".into(),
            ));
        }
        self.audit
            .record(
                actor,
                AuditAction::JobRunNow,
                Some(self.catalog.label(kind).to_owned()),
            )
            .await?;
        Ok(())
    }

    /// Turns a schedule on or off. Turning it on plans the next run from now,
    /// so missed runs are not caught up.
    pub async fn set_schedule_enabled(
        &self,
        actor: &Actor,
        kind: &str,
        enabled: bool,
    ) -> AppResult<()> {
        actor.require(MANAGE)?;
        let def = self.catalog.schedule(kind).ok_or(AppError::NotFound)?;
        let now = self.clock.now();
        let next = def.next_after(now).unwrap_or(now);
        self.repository
            .set_schedule_enabled(kind, enabled, next)
            .await?;
        let action = if enabled {
            AuditAction::ScheduleEnabled
        } else {
            AuditAction::ScheduleDisabled
        };
        self.audit
            .record(actor, action, Some(self.catalog.label(kind).to_owned()))
            .await?;
        Ok(())
    }

    fn target(&self, job: &Job) -> String {
        format!("{} ({})", self.catalog.label(&job.kind), job.id)
    }
}

/// The unique key of scheduled runs: one waiting or running at a time.
fn schedule_key(kind: &str) -> String {
    format!("schedule:{kind}")
}

/// Claims due jobs and records how they ended. The web crate's worker loop
/// calls [`Self::claim`], runs each handler with a timeout, then
/// [`Self::finish`]; tests use [`Self::run_once`].
pub struct JobRunner {
    repository: Arc<dyn JobRepository>,
    handlers: JobHandlers,
    clock: Arc<dyn Clock>,
}

impl JobRunner {
    pub fn new(
        repository: Arc<dyn JobRepository>,
        handlers: JobHandlers,
        clock: Arc<dyn Clock>,
    ) -> Self {
        Self {
            repository,
            handlers,
            clock,
        }
    }

    #[must_use]
    pub fn handlers(&self) -> &JobHandlers {
        &self.handlers
    }

    pub async fn claim(&self, limit: i64) -> AppResult<Vec<Job>> {
        let now = self.clock.now();
        self.repository
            .claim(now, now + Duration::seconds(LEASE_SECONDS), limit)
            .await
    }

    /// Runs the handler, without a timeout.
    pub async fn run(&self, job: &Job) -> Result<(), JobFailure> {
        match self.handlers.get(&job.kind) {
            Some(handler) => handler.run(job).await,
            None => Err(JobFailure::permanent(format!(
                "No handler is registered for `{}`.",
                job.kind
            ))),
        }
    }

    /// Records the outcome: done, retry later, or dead.
    pub async fn finish(&self, job: &Job, outcome: Result<(), JobFailure>) -> AppResult<()> {
        let now = self.clock.now();
        match outcome {
            Ok(()) => self.repository.succeed(job.id, now).await,
            Err(failure) => {
                let retry_at = (failure.retry && job.attempts < job.max_attempts)
                    .then(|| now + retry_delay(job.attempts));
                let message: String = failure.message.chars().take(MAX_ERROR_CHARS).collect();
                self.repository.fail(job.id, now, &message, retry_at).await
            }
        }
    }

    /// Claims and runs up to `limit` due jobs, one after another. Returns how
    /// many ran.
    pub async fn run_once(&self, limit: i64) -> AppResult<usize> {
        let jobs = self.claim(limit).await?;
        for job in &jobs {
            let outcome = self.run(job).await;
            self.finish(job, outcome).await?;
        }
        Ok(jobs.len())
    }
}

/// Queues scheduled jobs when they are due. Safe to run on every server.
pub struct Scheduler {
    repository: Arc<dyn JobRepository>,
    catalog: Arc<JobCatalog>,
    clock: Arc<dyn Clock>,
}

impl Scheduler {
    pub fn new(
        repository: Arc<dyn JobRepository>,
        catalog: Arc<JobCatalog>,
        clock: Arc<dyn Clock>,
    ) -> Self {
        Self {
            repository,
            catalog,
            clock,
        }
    }

    /// Checks every schedule once. Returns how many jobs it queued.
    pub async fn tick(&self) -> AppResult<usize> {
        let now = self.clock.now();
        let states = self.repository.schedules().await?;
        let mut queued = 0;
        for def in &self.catalog.schedules {
            let Some(next) = def.next_after(now) else {
                continue;
            };
            let Some(state) = states.iter().find(|state| state.kind == def.kind) else {
                self.repository.ensure_schedule(def.kind, next).await?;
                continue;
            };
            if !state.enabled || state.next_run_at > now {
                continue;
            }
            // Only the server that moves the schedule forward queues the run.
            if !self
                .repository
                .advance_schedule(def.kind, state.next_run_at, next)
                .await?
            {
                continue;
            }
            let Some(job_def) = self.catalog.job(def.kind) else {
                continue;
            };
            let job = new_job(
                job_def,
                serde_json::Value::Null,
                now,
                Some(schedule_key(def.kind)),
                now,
            );
            if self.repository.insert(&job).await? {
                queued += 1;
            }
        }
        Ok(queued)
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use async_trait::async_trait;
    use serde_json::json;

    use super::*;
    use crate::{
        access::BuiltinRole,
        audit::AuditFilter,
        auth::AdminStatus,
        jobs::{JobHandler, builtin::CLEANUP},
        testing::InMemory,
    };

    const SEND: JobDef = JobDef {
        kind: "test.send",
        label: "Send",
        max_attempts: 3,
    };
    const NIGHTLY: ScheduleDef = ScheduleDef {
        kind: "test.send",
        cron: "0 2 * * *",
    };

    /// Fails `failures` times, then succeeds; records the payloads it saw.
    struct Flaky {
        failures: Mutex<u32>,
        permanent: bool,
        seen: Mutex<Vec<serde_json::Value>>,
    }

    impl Flaky {
        fn new(failures: u32, permanent: bool) -> Arc<Self> {
            Arc::new(Self {
                failures: Mutex::new(failures),
                permanent,
                seen: Mutex::new(Vec::new()),
            })
        }
    }

    #[async_trait]
    impl JobHandler for Flaky {
        async fn run(&self, job: &Job) -> Result<(), JobFailure> {
            self.seen.lock().unwrap().push(job.payload.clone());
            let mut failures = self.failures.lock().unwrap();
            if *failures == 0 {
                return Ok(());
            }
            *failures -= 1;
            if self.permanent {
                Err(JobFailure::permanent("bad payload"))
            } else {
                Err(JobFailure::retry("provider timed out"))
            }
        }
    }

    fn catalog() -> Arc<JobCatalog> {
        Arc::new(JobCatalog {
            jobs: vec![SEND, CLEANUP],
            schedules: vec![NIGHTLY],
        })
    }

    fn setup(handler: Arc<Flaky>) -> (InMemory, JobsService, JobRunner) {
        let fakes = InMemory::new();
        let jobs = fakes.jobs_service_with(catalog());
        let runner = fakes.job_runner(JobHandlers::new().with(SEND.kind, handler));
        (fakes, jobs, runner)
    }

    #[tokio::test]
    async fn queued_jobs_run_once_and_succeed() {
        let handler = Flaky::new(0, false);
        let (fakes, jobs, runner) = setup(handler.clone());

        let id = jobs
            .enqueue("test.send", json!({"to": "all"}), Enqueue::default())
            .await
            .unwrap()
            .unwrap();
        let ran = runner.run_once(10).await.unwrap();
        let again = runner.run_once(10).await.unwrap();

        assert_eq!((ran, again), (1, 0));
        assert_eq!(handler.seen.lock().unwrap()[0], json!({"to": "all"}));
        let job = fakes.jobs.find(id).await.unwrap().unwrap();
        assert_eq!(job.status, JobStatus::Succeeded);
        assert_eq!(job.attempts, 1);
        assert!(job.finished_at.is_some());
    }

    #[tokio::test]
    async fn failures_retry_with_back_off_then_die() {
        let (fakes, jobs, runner) = setup(Flaky::new(10, false));
        let id = jobs
            .enqueue("test.send", json!(null), Enqueue::default())
            .await
            .unwrap()
            .unwrap();

        runner.run_once(10).await.unwrap();
        let after_first = fakes.jobs.find(id).await.unwrap().unwrap();
        let too_early = runner.run_once(10).await.unwrap();
        fakes.clock.advance(retry_delay(1));
        runner.run_once(10).await.unwrap();
        fakes.clock.advance(retry_delay(2));
        runner.run_once(10).await.unwrap();
        let dead = fakes.jobs.find(id).await.unwrap().unwrap();

        assert_eq!(after_first.status, JobStatus::Queued);
        assert_eq!(
            after_first.last_error.as_deref(),
            Some("provider timed out")
        );
        assert_eq!(too_early, 0, "waits for the back-off");
        assert_eq!(dead.status, JobStatus::Dead);
        assert_eq!(dead.attempts, 3);
    }

    #[tokio::test]
    async fn permanent_failures_and_unknown_kinds_die_at_once() {
        let (fakes, jobs, runner) = setup(Flaky::new(1, true));
        let bad = jobs
            .enqueue("test.send", json!(null), Enqueue::default())
            .await
            .unwrap()
            .unwrap();
        let orphan = jobs
            .enqueue(CLEANUP.kind, json!(null), Enqueue::default())
            .await
            .unwrap()
            .unwrap();

        runner.run_once(10).await.unwrap();

        assert_eq!(
            fakes.jobs.find(bad).await.unwrap().unwrap().status,
            JobStatus::Dead
        );
        let orphan = fakes.jobs.find(orphan).await.unwrap().unwrap();
        assert_eq!(orphan.status, JobStatus::Dead);
        assert!(orphan.last_error.unwrap().contains("No handler"));
    }

    #[tokio::test]
    async fn unique_keys_and_delays_are_respected() {
        let (fakes, jobs, runner) = setup(Flaky::new(0, false));
        let later = Enqueue {
            delay: Some(Duration::minutes(5)),
            unique_key: Some("campaign:1".into()),
        };

        let first = jobs
            .enqueue("test.send", json!(1), later.clone())
            .await
            .unwrap();
        let duplicate = jobs.enqueue("test.send", json!(2), later).await.unwrap();
        let unknown = jobs.enqueue("nope", json!(null), Enqueue::default()).await;
        let early = runner.run_once(10).await.unwrap();
        fakes.clock.advance(Duration::minutes(5));
        let on_time = runner.run_once(10).await.unwrap();

        assert!(first.is_some());
        assert!(duplicate.is_none());
        assert!(unknown.is_err());
        assert_eq!((early, on_time), (0, 1));
    }

    #[tokio::test]
    async fn a_crashed_workers_job_is_taken_over_after_the_lease() {
        let (fakes, jobs, runner) = setup(Flaky::new(0, false));
        jobs.enqueue("test.send", json!(null), Enqueue::default())
            .await
            .unwrap();

        let claimed = runner.claim(10).await.unwrap();
        let while_leased = runner.claim(10).await.unwrap();
        fakes.clock.advance(Duration::seconds(LEASE_SECONDS));
        let taken_over = runner.claim(10).await.unwrap();

        assert_eq!(claimed.len(), 1);
        assert_eq!(while_leased.len(), 0);
        assert_eq!(taken_over[0].attempts, 2);
    }

    #[tokio::test]
    async fn the_scheduler_queues_each_due_run_once() {
        let (fakes, jobs, runner) = setup(Flaky::new(0, false));
        let scheduler = fakes.scheduler(catalog());

        let first_tick = scheduler.tick().await.unwrap();
        let planned = jobs.schedules().await.unwrap()[0].state.clone().unwrap();
        fakes.clock.set(planned.next_run_at);
        let due = scheduler.tick().await.unwrap();
        let same_minute = scheduler.tick().await.unwrap();
        runner.run_once(10).await.unwrap();
        let state = jobs.schedules().await.unwrap()[0].state.clone().unwrap();

        assert_eq!(first_tick, 0, "the first tick only plans");
        assert_eq!((due, same_minute), (1, 0));
        assert_eq!(state.next_run_at, planned.next_run_at + Duration::days(1));
        assert_eq!(state.last_run_at, Some(planned.next_run_at));
    }

    #[tokio::test]
    async fn admins_retry_cancel_run_now_and_pause_schedules() {
        let (fakes, jobs, runner) = setup(Flaky::new(1, true));
        let owner = fakes
            .add_admin("owner@example.com", AdminStatus::Active)
            .await
            .actor();
        let viewer = fakes
            .add_admin_with_role("viewer@example.com", BuiltinRole::Viewer)
            .await
            .actor();
        let failed = jobs
            .enqueue("test.send", json!(null), Enqueue::default())
            .await
            .unwrap()
            .unwrap();
        runner.run_once(10).await.unwrap();
        let waiting = jobs
            .enqueue(
                "test.send",
                json!(null),
                Enqueue {
                    delay: Some(Duration::hours(1)),
                    unique_key: None,
                },
            )
            .await
            .unwrap()
            .unwrap();

        assert_eq!(
            jobs.retry(&viewer, failed).await.unwrap_err().code(),
            "forbidden"
        );
        jobs.retry(&owner, failed).await.unwrap();
        assert_eq!(
            jobs.retry(&owner, failed).await.unwrap_err().code(),
            "conflict"
        );
        jobs.cancel(&owner, waiting).await.unwrap();
        jobs.run_now(&owner, "test.send").await.unwrap();
        jobs.set_schedule_enabled(&owner, "test.send", false)
            .await
            .unwrap();
        runner.run_once(10).await.unwrap();

        let counts = jobs.counts().await.unwrap();
        let count = |status| counts.iter().find(|(s, _)| *s == status).unwrap().1;
        assert_eq!(
            count(JobStatus::Succeeded),
            2,
            "the retry and the manual run"
        );
        assert_eq!(count(JobStatus::Cancelled), 1);
        assert!(
            !jobs.schedules().await.unwrap()[0]
                .state
                .as_ref()
                .unwrap()
                .enabled
        );
        let log = fakes
            .audit_service()
            .list(&AuditFilter::default(), &PageRequest::default())
            .await
            .unwrap();
        let actions: Vec<AuditAction> = log.items.iter().map(|entry| entry.action).collect();
        for action in [
            AuditAction::JobRetried,
            AuditAction::JobCancelled,
            AuditAction::JobRunNow,
            AuditAction::ScheduleDisabled,
        ] {
            assert!(actions.contains(&action), "{action:?}");
        }
    }
}
