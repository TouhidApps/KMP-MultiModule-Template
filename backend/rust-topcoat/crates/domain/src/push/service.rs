use std::sync::Arc;

use app_core::{
    clock::Clock,
    error::{AppError, AppResult},
    locale::Locales,
    pagination::{Page, PageRequest},
};
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use serde_json::json;
use uuid::Uuid;

use super::{
    model::{
        Audience, MAX_EVENTS_PER_CALL, MAX_TEST_DEVICES, MAX_TEST_GROUP, OutgoingPush, Push,
        PushEvent, PushFilter, PushInput, PushStats, PushStatus, Recipient, SendResult, SenderMode,
        TestDeviceCounts, TestSendReport, TestTarget, ValidPush,
    },
    permissions::SEND,
    repository::{PushRepository, PushSender},
};
use crate::{
    audit::{AuditAction, AuditService},
    jobs::{Enqueue, Job, JobDef, JobFailure, JobHandler, JobsService},
    shared::Actor,
};

pub const SEND_JOB: JobDef = JobDef {
    kind: "push.send",
    label: "Send a push",
    // Retries cover FCM being down for a while (up to about 1 h 30 min).
    max_attempts: 8,
};
/// Recipients read and sent together.
pub const BATCH_SIZE: u32 = 500;
/// Recipients one job run sends before queuing the next run, so a run stays
/// well inside the job lease.
pub const MAX_PER_RUN: u32 = 5_000;

pub const EDITED_ELSEWHERE: &str =
    "Someone else saved this push while you were editing. Reload and try again.";
const NOT_EDITABLE: &str = "This push is already going out, so it can't change.";
const NOT_SET_UP: &str =
    "Push is not set up on this server (FCM_CREDENTIALS_FILE), so nothing can be sent.";

pub struct PushService {
    pub(super) repository: Arc<dyn PushRepository>,
    sender: Arc<dyn PushSender>,
    jobs: Arc<JobsService>,
    audit: Arc<AuditService>,
    clock: Arc<dyn Clock>,
    locales: Locales,
    /// Makes library images absolute: `https://abc.com`.
    base_url: String,
}

impl PushService {
    pub fn new(
        repository: Arc<dyn PushRepository>,
        sender: Arc<dyn PushSender>,
        jobs: Arc<JobsService>,
        audit: Arc<AuditService>,
        clock: Arc<dyn Clock>,
        locales: Locales,
        base_url: &str,
    ) -> Self {
        Self {
            repository,
            sender,
            jobs,
            audit,
            clock,
            locales,
            base_url: base_url.to_owned(),
        }
    }

    #[must_use]
    pub fn now(&self) -> DateTime<Utc> {
        self.clock.now()
    }

    #[must_use]
    pub fn sender_mode(&self) -> SenderMode {
        self.sender.mode()
    }

    pub async fn list(&self, filter: &PushFilter, page: &PageRequest) -> AppResult<Page<Push>> {
        self.repository.list(filter, page).await
    }

    pub async fn get(&self, id: Uuid) -> AppResult<Push> {
        self.repository.get(id).await?.ok_or(AppError::NotFound)
    }

    /// Devices the form's audience reaches now. Invalid input counts as 0.
    pub async fn audience_size(&self, input: PushInput) -> AppResult<Option<u64>> {
        let input = PushInput {
            scheduled_at: None,
            ..input
        };
        let Ok(valid) = input.validate(&self.locales, self.now()) else {
            return Ok(None);
        };
        match self.audience_of(&valid).await {
            Ok(audience) => Ok(Some(self.repository.count_audience(&audience).await?)),
            Err(AppError::Validation(_)) => Ok(None),
            Err(error) => Err(error),
        }
    }

    async fn audience_of(&self, push: &ValidPush) -> AppResult<Audience> {
        let user = match &push.user_email {
            None => None,
            Some(email) => Some(
                self.repository
                    .find_user(email)
                    .await?
                    .ok_or_else(|| AppError::field("user_email", "No app user has this email."))?,
            ),
        };
        Ok(Audience {
            platforms: push.platforms.clone(),
            locales: push.locales.clone(),
            user,
            signed_in_only: push.signed_in_only,
        })
    }

    /// A new draft.
    pub async fn create(&self, actor: &Actor, input: PushInput) -> AppResult<Push> {
        actor.require(SEND)?;
        let now = self.now();
        let valid = input.validate(&self.locales, now)?;
        let audience = self.audience_of(&valid).await?;
        let push = Push {
            id: Uuid::now_v7(),
            title: valid.title,
            body: valid.body,
            image_url: valid.image_url,
            action: valid.action,
            audience,
            status: PushStatus::Draft,
            scheduled_at: valid.scheduled_at,
            sent_at: None,
            finished_at: None,
            last_error: None,
            stats: PushStats::default(),
            revision: 1,
            created_at: now,
            created_by: Some(actor.admin_id),
            updated_at: now,
            updated_by: Some(actor.admin_id),
        };
        self.repository.insert(&push).await?;
        self.record(actor, AuditAction::PushCreated, &push).await?;
        Ok(push)
    }

    /// Saves a draft or a scheduled push. A scheduled push that loses its
    /// time goes back to a draft; a new time queues a run for it.
    pub async fn update(
        &self,
        actor: &Actor,
        id: Uuid,
        revision: u32,
        input: PushInput,
    ) -> AppResult<Push> {
        actor.require(SEND)?;
        let current = self.get(id).await?;
        if !current.status.is_editable() {
            return Err(AppError::Conflict(NOT_EDITABLE.into()));
        }
        if current.revision != revision {
            return Err(AppError::Conflict(EDITED_ELSEWHERE.into()));
        }
        let now = self.now();
        let valid = input.validate(&self.locales, now)?;
        let audience = self.audience_of(&valid).await?;
        let status = match (current.status, valid.scheduled_at) {
            (PushStatus::Scheduled, None) => PushStatus::Draft,
            (status, _) => status,
        };
        let push = Push {
            title: valid.title,
            body: valid.body,
            image_url: valid.image_url,
            action: valid.action,
            audience,
            status,
            scheduled_at: valid.scheduled_at,
            revision: revision + 1,
            updated_at: now,
            updated_by: Some(actor.admin_id),
            ..current.clone()
        };
        if !self.repository.update(&push).await? {
            return Err(AppError::Conflict(EDITED_ELSEWHERE.into()));
        }
        if push.status == PushStatus::Scheduled && push.scheduled_at != current.scheduled_at {
            self.queue_send(&push, now).await?;
        }
        self.record(actor, AuditAction::PushUpdated, &push).await?;
        Ok(push)
    }

    /// Sends a draft now, or schedules it for its time.
    pub async fn send(&self, actor: &Actor, id: Uuid, revision: u32) -> AppResult<Push> {
        actor.require(SEND)?;
        if self.sender.mode() == SenderMode::Off {
            return Err(AppError::Conflict(NOT_SET_UP.into()));
        }
        let push = self.get(id).await?;
        if push.status != PushStatus::Draft {
            return Err(AppError::Conflict(
                "Only a draft can be sent. Reload to see where it is.".into(),
            ));
        }
        if push.revision != revision {
            return Err(AppError::Conflict(EDITED_ELSEWHERE.into()));
        }
        let now = self.now();
        if self.repository.count_audience(&push.audience).await? == 0 {
            return Err(AppError::Conflict(
                "No device matches this audience yet, so nobody would get it.".into(),
            ));
        }
        let (status, action) = match push.scheduled_at {
            Some(at) if at <= now => {
                return Err(AppError::Conflict(
                    "Its send time has passed. Pick a new time, or clear it to send at once."
                        .into(),
                ));
            }
            Some(_) => (PushStatus::Scheduled, AuditAction::PushScheduled),
            None => (PushStatus::Sending, AuditAction::PushSent),
        };
        if !self
            .repository
            .set_status(id, &[PushStatus::Draft], status, now)
            .await?
        {
            return Err(AppError::Conflict(EDITED_ELSEWHERE.into()));
        }
        let push = self.get(id).await?;
        self.queue_send(&push, now).await?;
        self.record(actor, action, &push).await?;
        Ok(push)
    }

    /// One job per send time: changing the time queues another, and the
    /// job for the old time finds nothing to do.
    async fn queue_send(&self, push: &Push, now: DateTime<Utc>) -> AppResult<()> {
        let (delay, key) = match push
            .scheduled_at
            .filter(|_| push.status == PushStatus::Scheduled)
        {
            Some(at) => (
                Some(at - now),
                format!("push.send:{}:{}", push.id, at.timestamp()),
            ),
            None => (None, format!("push.send:{}:now", push.id)),
        };
        self.jobs
            .enqueue(
                SEND_JOB.kind,
                json!({ "push": push.id }),
                Enqueue {
                    delay,
                    unique_key: Some(key),
                },
            )
            .await?;
        Ok(())
    }

    /// Takes a scheduled push back to a draft.
    pub async fn unschedule(&self, actor: &Actor, id: Uuid) -> AppResult<Push> {
        actor.require(SEND)?;
        self.move_status(
            actor,
            id,
            PushStatus::Scheduled,
            PushStatus::Draft,
            AuditAction::PushUnscheduled,
        )
        .await
    }

    /// Stops a push that is going out; devices not reached yet never get it.
    pub async fn stop(&self, actor: &Actor, id: Uuid) -> AppResult<Push> {
        actor.require(SEND)?;
        self.move_status(
            actor,
            id,
            PushStatus::Sending,
            PushStatus::Stopped,
            AuditAction::PushStopped,
        )
        .await
    }

    async fn move_status(
        &self,
        actor: &Actor,
        id: Uuid,
        from: PushStatus,
        to: PushStatus,
        action: AuditAction,
    ) -> AppResult<Push> {
        self.get(id).await?;
        if !self
            .repository
            .set_status(id, &[from], to, self.now())
            .await?
        {
            return Err(AppError::Conflict(format!(
                "This push is no longer {}. Reload to see where it is.",
                from.label().to_lowercase()
            )));
        }
        let push = self.get(id).await?;
        self.record(actor, action, &push).await?;
        Ok(push)
    }

    /// Drafts only: a sent push stays for its stats.
    pub async fn delete(&self, actor: &Actor, id: Uuid) -> AppResult<()> {
        actor.require(SEND)?;
        let push = self.get(id).await?;
        if !self.repository.delete_draft(id).await? {
            return Err(AppError::Conflict(
                "Only drafts can be deleted; a sent push stays for its stats.".into(),
            ));
        }
        self.record(actor, AuditAction::PushDeleted, &push).await
    }

    /// A new draft with the same content and audience, to send again.
    pub async fn duplicate(&self, actor: &Actor, id: Uuid) -> AppResult<Push> {
        let push = self.get(id).await?;
        let input = PushInput {
            scheduled_at: None,
            ..PushInput::from(&push)
        };
        self.create(actor, input).await
    }

    /// Test devices that can get a push now, for the test send form.
    pub async fn test_device_counts(&self) -> AppResult<TestDeviceCounts> {
        self.repository.test_device_counts().await
    }

    /// Sends the push now to test devices or to one user's devices, whatever
    /// its status and audience. Nothing about the push changes, it is not
    /// counted in the stats, and taps on it are ignored.
    pub async fn test_send(
        &self,
        actor: &Actor,
        id: Uuid,
        target: &TestTarget,
    ) -> AppResult<TestSendReport> {
        actor.require(SEND)?;
        if self.sender.mode() == SenderMode::Off {
            return Err(AppError::Conflict(NOT_SET_UP.into()));
        }
        let push = self.get(id).await?;
        let devices = self.test_recipients(target).await?;
        let mut report = TestSendReport {
            devices: devices.len(),
            ..TestSendReport::default()
        };
        let mut results = Vec::with_capacity(devices.len());
        for device in devices {
            let message = OutgoingPush::build(&push, &device, &self.locales, &self.base_url);
            let result = self.sender.send(&message).await;
            match &result {
                SendResult::Sent => report.sent += 1,
                SendResult::InvalidToken => report.failures.push(format!(
                    "{}: the app's token is no longer valid",
                    device.platform.label()
                )),
                SendResult::Rejected(reason) | SendResult::Unavailable(reason) => report
                    .failures
                    .push(format!("{}: {reason}", device.platform.label())),
            }
            results.push((device, result));
        }
        // Clears tokens FCM no longer knows; no stats rows for a test.
        self.repository.record_results(&results, self.now()).await?;
        let title = push.title.get(self.locales.default_locale(), &self.locales);
        self.audit
            .record(
                actor,
                AuditAction::PushTested,
                Some(format!("push:\"{title}\" to {}", target.summary())),
            )
            .await?;
        Ok(report)
    }

    /// The devices a test send goes to; a field error on `test_target` or
    /// `test_email` when there are none.
    async fn test_recipients(&self, target: &TestTarget) -> AppResult<Vec<Recipient>> {
        match target {
            TestTarget::TestDevices(platform) => {
                let devices = self
                    .repository
                    .test_devices(*platform, MAX_TEST_GROUP)
                    .await?;
                if devices.is_empty() {
                    return Err(AppError::field(
                        "test_target",
                        "No test device here can get notifications. Install a UAT build, or mark a phone as a test device in Devices.",
                    ));
                }
                Ok(devices)
            }
            TestTarget::User(email) => {
                let email = email.trim().to_lowercase();
                if email.is_empty() {
                    return Err(AppError::field(
                        "test_email",
                        "Enter the email of an app user.",
                    ));
                }
                let user =
                    self.repository.find_user(&email).await?.ok_or_else(|| {
                        AppError::field("test_email", "No app user has this email.")
                    })?;
                let devices = self
                    .repository
                    .devices_of(user.id, MAX_TEST_DEVICES)
                    .await?;
                if devices.is_empty() {
                    return Err(AppError::field(
                        "test_email",
                        "This user has no Android or iOS device that allows notifications.",
                    ));
                }
                Ok(devices)
            }
        }
    }

    /// Events from the app; returns how many counted.
    pub async fn record_events(
        &self,
        installation_id: Uuid,
        events: &[PushEvent],
    ) -> AppResult<usize> {
        if events.len() > MAX_EVENTS_PER_CALL {
            return Err(AppError::field(
                "events",
                &format!("Send at most {MAX_EVENTS_PER_CALL} events at once."),
            ));
        }
        let now = self.now();
        let mut counted = 0;
        for event in events {
            // The device's clock may be wrong: keep times in the last month.
            let event = PushEvent {
                at: event.at.clamp(now - chrono::Duration::days(30), now),
                ..event.clone()
            };
            if self
                .repository
                .record_event(installation_id, &event)
                .await?
            {
                counted += 1;
            }
        }
        Ok(counted)
    }

    /// The `push.send` job: starts a due scheduled push, chooses its
    /// recipients once, and sends up to [`MAX_PER_RUN`] of them; a later run
    /// sends the rest. Safe to run twice: only untried recipients are sent.
    pub async fn run_send(&self, id: Uuid) -> Result<(), JobFailure> {
        let Some(push) = self.repository.get(id).await? else {
            return Ok(()); // a deleted draft
        };
        let now = self.now();
        match push.status {
            PushStatus::Scheduled if push.scheduled_at.is_none_or(|at| at <= now) => {
                if !self
                    .repository
                    .set_status(id, &[PushStatus::Scheduled], PushStatus::Sending, now)
                    .await?
                {
                    return Ok(());
                }
            }
            PushStatus::Sending => {}
            // Not due yet (its time moved), back to a draft, or done.
            _ => return Ok(()),
        }
        let Some(push) = self.repository.get(id).await? else {
            return Ok(());
        };
        self.repository.choose_recipients(&push, now).await?;
        let mut tried = 0;
        loop {
            if tried >= MAX_PER_RUN {
                self.jobs
                    .enqueue(SEND_JOB.kind, json!({ "push": id }), Enqueue::default())
                    .await?;
                return Ok(());
            }
            let still_sending = self
                .repository
                .get(id)
                .await?
                .is_some_and(|push| push.status == PushStatus::Sending);
            if !still_sending {
                return Ok(()); // stopped
            }
            let pending = self.repository.pending_recipients(id, BATCH_SIZE).await?;
            if pending.is_empty() {
                self.repository
                    .set_status(id, &[PushStatus::Sending], PushStatus::Sent, self.now())
                    .await?;
                self.repository.set_error(id, None).await?;
                return Ok(());
            }
            tried += u32::try_from(pending.len()).unwrap_or(BATCH_SIZE);
            self.send_batch(&push, pending).await?;
        }
    }

    async fn send_batch(
        &self,
        push: &Push,
        pending: Vec<super::model::Recipient>,
    ) -> Result<(), JobFailure> {
        let mut results = Vec::with_capacity(pending.len());
        for recipient in pending {
            let message = OutgoingPush::build(push, &recipient, &self.locales, &self.base_url);
            match self.sender.send(&message).await {
                SendResult::Unavailable(reason) => {
                    // Keep what went out; the rest waits for the retry.
                    self.repository.record_results(&results, self.now()).await?;
                    self.repository.set_error(push.id, Some(&reason)).await?;
                    return Err(JobFailure::retry(reason));
                }
                result => results.push((recipient, result)),
            }
        }
        self.repository.record_results(&results, self.now()).await?;
        if push.last_error.is_some() {
            self.repository.set_error(push.id, None).await?;
        }
        Ok(())
    }

    async fn record(&self, actor: &Actor, action: AuditAction, push: &Push) -> AppResult<()> {
        let title = push.title.get(self.locales.default_locale(), &self.locales);
        self.audit
            .record(actor, action, Some(format!("push:\"{title}\"")))
            .await?;
        Ok(())
    }
}

/// Runs [`SEND_JOB`]: payload `{"push": "<id>"}`.
pub struct SendPushJob(pub Arc<PushService>);

#[async_trait]
impl JobHandler for SendPushJob {
    async fn run(&self, job: &Job) -> Result<(), JobFailure> {
        let id = job
            .payload
            .get("push")
            .and_then(serde_json::Value::as_str)
            .and_then(|id| Uuid::parse_str(id).ok())
            .ok_or_else(|| JobFailure::permanent("payload has no push id"))?;
        self.0.run_send(id).await
    }
}

#[cfg(test)]
mod tests {
    use app_core::locale::Localized;
    use chrono::Duration;

    use super::*;
    use crate::{
        access::BuiltinRole,
        app_status::Platform,
        auth::AdminStatus,
        devices::DeviceCheckIn,
        push::{PushEventKind, PushFilter},
        testing::InMemory,
    };

    async fn owner(fakes: &InMemory) -> Actor {
        fakes
            .add_admin("owner@example.com", AdminStatus::Active)
            .await
            .actor()
    }

    /// A device with a push token; returns its installation id.
    async fn device(
        fakes: &InMemory,
        platform: Platform,
        locale: &str,
        token: &str,
        user: Option<Uuid>,
    ) -> Uuid {
        let installation_id = Uuid::now_v7();
        fakes
            .devices_service()
            .check_in(
                DeviceCheckIn {
                    installation_id,
                    platform,
                    app_version: "1.0.0".into(),
                    build: 1,
                    os_version: None,
                    model: None,
                    locale: Some(locale.into()),
                    push_token: Some(token.into()),
                    test_build: false,
                },
                user,
            )
            .await
            .unwrap();
        installation_id
    }

    fn input() -> PushInput {
        PushInput {
            title: Localized::new()
                .with("en", "Eid offer")
                .with("bn", "ঈদ অফার"),
            body: Localized::new().with("en", "Half price on Pro."),
            ..PushInput::default()
        }
    }

    #[tokio::test]
    async fn a_draft_is_sent_to_its_audience_in_each_language() {
        let fakes = InMemory::new();
        let service = fakes.push_service();
        let owner = owner(&fakes).await;
        let bangla = device(&fakes, Platform::Android, "bn-BD", "t-bn", None).await;
        device(&fakes, Platform::Ios, "en", "t-en", None).await;
        device(&fakes, Platform::Web, "en", "t-web", None).await;
        let push = service.create(&owner, input()).await.unwrap();

        let sending = service.send(&owner, push.id, push.revision).await.unwrap();
        service.run_send(push.id).await.unwrap();
        service.run_send(push.id).await.unwrap(); // a repeated job sends nothing more

        assert_eq!(sending.status, PushStatus::Sending);
        let mut sent: Vec<(String, String)> = fakes
            .push_sender
            .sent()
            .into_iter()
            .map(|message| (message.token, message.title))
            .collect();
        sent.sort();
        assert_eq!(
            sent,
            [
                ("t-bn".to_owned(), "ঈদ অফার".to_owned()),
                ("t-en".to_owned(), "Eid offer".to_owned())
            ],
            "web devices get no push"
        );
        let done = service.get(push.id).await.unwrap();
        assert_eq!(done.status, PushStatus::Sent);
        assert_eq!((done.stats.total.targeted, done.stats.total.sent), (2, 2));
        assert!(done.finished_at.is_some());

        let counted = service
            .record_events(
                bangla,
                &[
                    PushEvent {
                        push_id: push.id,
                        kind: PushEventKind::Received,
                        at: service.now(),
                    },
                    PushEvent {
                        push_id: push.id,
                        kind: PushEventKind::Opened,
                        at: service.now(),
                    },
                    PushEvent {
                        push_id: Uuid::now_v7(),
                        kind: PushEventKind::Opened,
                        at: service.now(),
                    },
                ],
            )
            .await
            .unwrap();
        let stats = service.get(push.id).await.unwrap().stats;
        assert_eq!(counted, 2, "an unknown push doesn't count");
        assert_eq!((stats.total.received, stats.total.opened), (1, 1));
        assert_eq!(stats.total.open_rate(), Some(50));
        assert_eq!(stats.by_platform.len(), 2);
    }

    #[tokio::test]
    async fn expired_tokens_fail_and_leave_their_device() {
        let fakes = InMemory::new();
        let service = fakes.push_service();
        let owner = owner(&fakes).await;
        device(&fakes, Platform::Android, "en", "fresh", None).await;
        device(&fakes, Platform::Android, "en", "expired", None).await;
        fakes.push_sender.expire_token("expired");
        let push = service.create(&owner, input()).await.unwrap();

        service.send(&owner, push.id, 1).await.unwrap();
        service.run_send(push.id).await.unwrap();

        let stats = service.get(push.id).await.unwrap().stats.total;
        assert_eq!((stats.sent, stats.failed), (1, 1));
        let tokens: Vec<Option<String>> = fakes
            .devices
            .all()
            .into_iter()
            .map(|d| d.push_token)
            .collect();
        assert!(
            tokens.contains(&None),
            "the expired token is removed: {tokens:?}"
        );
    }

    #[tokio::test]
    async fn fcm_outages_are_retried_and_admins_can_stop_a_push() {
        let fakes = InMemory::new();
        let service = fakes.push_service();
        let owner = owner(&fakes).await;
        device(&fakes, Platform::Android, "en", "a", None).await;
        let push = service.create(&owner, input()).await.unwrap();
        service.send(&owner, push.id, 1).await.unwrap();
        fakes.push_sender.set_down(Some("FCM answered 503"));

        let failure = service.run_send(push.id).await.unwrap_err();
        let waiting = service.get(push.id).await.unwrap();
        fakes.push_sender.set_down(None);
        let stopped = service.stop(&owner, push.id).await.unwrap();
        service.run_send(push.id).await.unwrap();

        assert!(failure.retry);
        assert_eq!(waiting.last_error.as_deref(), Some("FCM answered 503"));
        assert_eq!(waiting.stats.total.pending(), 1);
        assert_eq!(stopped.status, PushStatus::Stopped);
        assert_eq!(fakes.push_sender.sent(), [], "a stopped push sends nothing");
    }

    #[tokio::test]
    async fn scheduled_pushes_wait_for_their_time_and_can_move() {
        let fakes = InMemory::new();
        let service = fakes.push_service();
        let owner = owner(&fakes).await;
        device(&fakes, Platform::Ios, "en", "a", None).await;
        let at = service.now() + Duration::hours(2);
        let push = service
            .create(
                &owner,
                PushInput {
                    scheduled_at: Some(at),
                    ..input()
                },
            )
            .await
            .unwrap();

        let scheduled = service.send(&owner, push.id, 1).await.unwrap();
        service.run_send(push.id).await.unwrap();
        let early = fakes.push_sender.sent().len();
        let later = at + Duration::hours(1);
        let moved = service
            .update(
                &owner,
                push.id,
                scheduled.revision,
                PushInput {
                    scheduled_at: Some(later),
                    ..input()
                },
            )
            .await
            .unwrap();
        fakes.clock.advance(Duration::hours(2));
        service.run_send(push.id).await.unwrap();
        let at_old_time = fakes.push_sender.sent().len();
        fakes.clock.advance(Duration::hours(1));
        service.run_send(push.id).await.unwrap();

        assert_eq!(scheduled.status, PushStatus::Scheduled);
        assert_eq!(early, 0, "not before its time");
        assert_eq!(moved.status, PushStatus::Scheduled);
        assert_eq!(at_old_time, 0, "the old time does nothing");
        assert_eq!(fakes.push_sender.sent().len(), 1);
        let keys: Vec<String> = fakes
            .jobs
            .all()
            .into_iter()
            .filter_map(|job| job.unique_key)
            .collect();
        assert_eq!(keys.len(), 2, "one job per send time: {keys:?}");
        let unscheduled = service
            .create(
                &owner,
                PushInput {
                    scheduled_at: Some(service.now() + Duration::hours(1)),
                    ..input()
                },
            )
            .await
            .unwrap();
        service.send(&owner, unscheduled.id, 1).await.unwrap();
        let draft = service.unschedule(&owner, unscheduled.id).await.unwrap();
        assert_eq!(draft.status, PushStatus::Draft);
    }

    #[tokio::test]
    async fn test_sends_reach_one_user_and_skip_the_stats() {
        let fakes = InMemory::new();
        let service = fakes.push_service();
        let owner = owner(&fakes).await;
        let tester = fakes.add_user("tester@example.com", None);
        device(&fakes, Platform::Android, "en", "mine", Some(tester.id)).await;
        device(&fakes, Platform::Android, "en", "someone-else", None).await;
        let push = service.create(&owner, input()).await.unwrap();

        let report = service
            .test_send(
                &owner,
                push.id,
                &TestTarget::User(" Tester@Example.com ".into()),
            )
            .await
            .unwrap();
        let unknown = service
            .test_send(
                &owner,
                push.id,
                &TestTarget::User("nobody@example.com".into()),
            )
            .await;

        assert_eq!((report.devices, report.sent), (1, 1));
        assert_eq!(fakes.push_sender.sent()[0].token, "mine");
        assert!(matches!(unknown, Err(AppError::Validation(f)) if f.contains_key("test_email")));
        let push = service.get(push.id).await.unwrap();
        assert_eq!(
            (push.status, push.stats.total.targeted),
            (PushStatus::Draft, 0)
        );
    }

    #[tokio::test]
    async fn test_devices_get_test_sends_by_platform() {
        let fakes = InMemory::new();
        let service = fakes.push_service();
        let owner = owner(&fakes).await;
        let push = service.create(&owner, input()).await.unwrap();
        let none_yet = service
            .test_send(&owner, push.id, &TestTarget::TestDevices(None))
            .await;
        let uat_android = device(&fakes, Platform::Android, "en", "uat-android", None).await;
        let qa_iphone = device(&fakes, Platform::Ios, "en", "qa-iphone", None).await;
        device(&fakes, Platform::Android, "en", "customer", None).await;
        let devices = fakes.devices.all();
        let id_of = |installation| {
            devices
                .iter()
                .find(|d| d.installation_id == installation)
                .unwrap()
                .id
        };
        fakes
            .devices_service()
            .check_in(
                DeviceCheckIn {
                    installation_id: uat_android,
                    platform: Platform::Android,
                    app_version: "1.0.0".into(),
                    build: 1,
                    os_version: None,
                    model: None,
                    locale: Some("en".into()),
                    push_token: Some("uat-android".into()),
                    test_build: true,
                },
                None,
            )
            .await
            .unwrap();
        fakes
            .devices_service()
            .set_test_marked(&owner, id_of(qa_iphone), true)
            .await
            .unwrap();

        let counts = service.test_device_counts().await.unwrap();
        let ios = service
            .test_send(
                &owner,
                push.id,
                &TestTarget::TestDevices(Some(Platform::Ios)),
            )
            .await
            .unwrap();
        let all = service
            .test_send(&owner, push.id, &TestTarget::TestDevices(None))
            .await
            .unwrap();

        assert!(matches!(none_yet, Err(AppError::Validation(f)) if f.contains_key("test_target")));
        assert_eq!((counts.android, counts.ios), (1, 1));
        assert_eq!((ios.devices, all.devices), (1, 2));
        let tokens: Vec<String> = fakes
            .push_sender
            .sent()
            .into_iter()
            .map(|m| m.token)
            .collect();
        assert!(!tokens.contains(&"customer".to_owned()), "{tokens:?}");
        let push = service.get(push.id).await.unwrap();
        assert_eq!(
            (push.status, push.stats.total.targeted),
            (PushStatus::Draft, 0)
        );
    }

    #[tokio::test]
    async fn one_user_audiences_and_empty_audiences() {
        let fakes = InMemory::new();
        let service = fakes.push_service();
        let owner = owner(&fakes).await;
        let user = fakes.add_user("a@example.com", None);
        device(&fakes, Platform::Ios, "en", "a", Some(user.id)).await;

        let unknown = service
            .create(
                &owner,
                PushInput {
                    user_email: "b@example.com".into(),
                    ..input()
                },
            )
            .await;
        let for_user = service
            .create(
                &owner,
                PushInput {
                    user_email: "A@example.com".into(),
                    ..input()
                },
            )
            .await
            .unwrap();
        let android_only = service
            .create(
                &owner,
                PushInput {
                    platforms: vec![Platform::Android],
                    ..input()
                },
            )
            .await
            .unwrap();
        let nobody = service.send(&owner, android_only.id, 1).await;

        assert!(matches!(unknown, Err(AppError::Validation(f)) if f.contains_key("user_email")));
        assert_eq!(for_user.audience.user.map(|u| u.id), Some(user.id));
        assert!(matches!(nobody, Err(AppError::Conflict(m)) if m.contains("No device")));
        assert_eq!(service.audience_size(input()).await.unwrap(), Some(1));
    }

    #[tokio::test]
    async fn sent_pushes_are_kept_and_copies_start_as_drafts() {
        let fakes = InMemory::new();
        let service = fakes.push_service();
        let owner = owner(&fakes).await;
        device(&fakes, Platform::Android, "en", "a", None).await;
        let push = service.create(&owner, input()).await.unwrap();
        service.send(&owner, push.id, 1).await.unwrap();

        let edit = service.update(&owner, push.id, 2, input()).await;
        let delete = service.delete(&owner, push.id).await;
        let copy = service.duplicate(&owner, push.id).await.unwrap();
        service.delete(&owner, copy.id).await.unwrap();

        assert!(matches!(edit, Err(AppError::Conflict(_))));
        assert!(matches!(delete, Err(AppError::Conflict(m)) if m.contains("Only drafts")));
        assert_eq!(copy.status, PushStatus::Draft);
        let left = service
            .list(&PushFilter::default(), &PageRequest::default())
            .await
            .unwrap();
        assert_eq!(left.items.len(), 1);
    }

    #[tokio::test]
    async fn without_fcm_nothing_is_sent_and_viewers_cannot_send() {
        let fakes = InMemory::new();
        let service = fakes.push_service();
        let owner = owner(&fakes).await;
        let viewer = fakes
            .add_admin_with_role("viewer@example.com", BuiltinRole::Viewer)
            .await
            .actor();
        device(&fakes, Platform::Android, "en", "a", None).await;
        let push = service.create(&owner, input()).await.unwrap();
        fakes.push_sender.set_mode(SenderMode::Off);

        let off = service.send(&owner, push.id, 1).await;
        let viewer_create = service.create(&viewer, input()).await;

        assert!(matches!(off, Err(AppError::Conflict(m)) if m.contains("not set up")));
        assert!(matches!(viewer_create, Err(AppError::Forbidden)));
    }

    #[tokio::test]
    async fn the_app_sends_at_most_fifty_events_at_once() {
        let fakes = InMemory::new();
        let service = fakes.push_service();
        let event = PushEvent {
            push_id: Uuid::now_v7(),
            kind: PushEventKind::Opened,
            at: service.now(),
        };

        let many = service
            .record_events(Uuid::now_v7(), &vec![event; 51])
            .await;

        assert!(matches!(many, Err(AppError::Validation(f)) if f.contains_key("events")));
    }
}
