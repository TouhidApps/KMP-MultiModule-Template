use std::{collections::BTreeMap, fmt::Write as _, sync::Arc};

use app_core::{
    clock::Clock,
    error::{AppError, AppResult},
    pagination::{Page, PageRequest},
};
use chrono::{DateTime, Days, Duration, NaiveDate, Utc};
use uuid::Uuid;

use super::{
    emails,
    model::{
        ErrorFilter, ErrorGroup, ErrorInput, ErrorSample, ErrorSender, ErrorStatus, ErrorTotals,
        MAX_PER_REQUEST, hour_of,
    },
    permissions::{MANAGE, VIEW},
    repository::{AppErrorRepository, SpikeQuery},
    settings::{ALERT_EMAIL, DAILY_SUMMARY, KEEP_DAYS, REPORTING, SPIKE_THRESHOLD},
};
use crate::{
    app_status::Platform,
    audit::{AuditAction, AuditService},
    auth::LoginThrottle,
    emails::{EmailDef, EmailService},
    settings::SettingsService,
    shared::Actor,
};

/// Requests per hour from one install.
const MAX_PER_INSTALL: usize = 60;
/// Requests per hour from one network address. Mobile networks put many
/// phones behind one.
const MAX_PER_ADDRESS: usize = 600;
/// More different errors than this are not stored: made-up reports must not
/// fill the database.
const MAX_GROUPS: u32 = 5_000;
/// Days in the chart of one error.
pub const CHART_DAYS: u64 = 14;
/// A spike is this many times the average hour of the 7 days before.
const SPIKE_FACTOR: u32 = 3;
/// Errors listed in one email.
const EMAIL_ERRORS: u32 = 10;

/// The answer to the app.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Recorded {
    pub accepted: usize,
    /// `false`: reporting is off, send nothing more until the next start.
    pub enabled: bool,
}

/// One error with everything its admin page shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ErrorDetails {
    pub group: ErrorGroup,
    pub samples: Vec<ErrorSample>,
    /// The last [`CHART_DAYS`] days, oldest first, days without errors too.
    pub days: Vec<(NaiveDate, u64)>,
    /// In those days, most frequent first.
    pub platforms: Vec<(Platform, u64)>,
    /// In those days, per platform and version, most frequent first.
    pub versions: Vec<(Platform, String, u64)>,
}

pub struct AppErrorsService {
    repository: Arc<dyn AppErrorRepository>,
    settings: Arc<SettingsService>,
    emails: Arc<EmailService>,
    audit: Arc<AuditService>,
    clock: Arc<dyn Clock>,
    /// Of the admin pages, for links in emails.
    base_url: String,
    by_install: LoginThrottle,
    by_address: LoginThrottle,
}

impl AppErrorsService {
    #[must_use]
    pub fn new(
        repository: Arc<dyn AppErrorRepository>,
        settings: Arc<SettingsService>,
        emails: Arc<EmailService>,
        audit: Arc<AuditService>,
        clock: Arc<dyn Clock>,
        base_url: &str,
    ) -> Self {
        Self {
            repository,
            settings,
            emails,
            audit,
            clock,
            base_url: base_url.trim_end_matches('/').to_owned(),
            by_install: LoginThrottle::new(MAX_PER_INSTALL, Duration::hours(1)),
            by_address: LoginThrottle::new(MAX_PER_ADDRESS, Duration::hours(1)),
        }
    }

    /// Stores what the app reports, at most [`MAX_PER_REQUEST`] at a time.
    /// Reports with nothing to show are skipped.
    pub async fn record(
        &self,
        sender: &ErrorSender,
        errors: Vec<ErrorInput>,
    ) -> AppResult<Recorded> {
        if !self.settings.snapshot().await?.bool(&REPORTING) {
            return Ok(Recorded {
                accepted: 0,
                enabled: false,
            });
        }
        let now = self.clock.now();
        self.count(sender, now)?;
        let mut accepted = 0;
        for input in errors.into_iter().take(MAX_PER_REQUEST) {
            let Some(report) = input.clean(now) else {
                continue;
            };
            if self.repository.record(&report, now, MAX_GROUPS).await? {
                accepted += 1;
            } else {
                tracing::warn!(
                    MAX_GROUPS,
                    "too many different app errors; a new one was dropped"
                );
            }
        }
        Ok(Recorded {
            accepted,
            enabled: true,
        })
    }

    fn count(&self, sender: &ErrorSender, now: DateTime<Utc>) -> AppResult<()> {
        let address = sender.address.as_deref().unwrap_or("unknown");
        let install = sender.installation_id.map(|id| id.to_string());
        if self.by_address.is_locked(address, now)
            || install
                .as_deref()
                .is_some_and(|install| self.by_install.is_locked(install, now))
        {
            return Err(AppError::RateLimited);
        }
        self.by_address.record_failure(address, now);
        if let Some(install) = install {
            self.by_install.record_failure(&install, now);
        }
        Ok(())
    }

    /// Full hours, so it covers 24 to 25 hours.
    fn day_ago(&self) -> DateTime<Utc> {
        hour_of(self.clock.now() - Duration::hours(24))
    }

    pub async fn list(
        &self,
        actor: &Actor,
        filter: &ErrorFilter,
        page: &PageRequest,
    ) -> AppResult<Page<ErrorGroup>> {
        actor.require(VIEW)?;
        self.repository.list(filter, page, self.day_ago()).await
    }

    /// The last 24 hours, and how many errors have each status.
    pub async fn totals(&self, actor: &Actor) -> AppResult<ErrorTotals> {
        actor.require(VIEW)?;
        self.repository.totals(self.day_ago()).await
    }

    pub async fn details(&self, actor: &Actor, id: Uuid) -> AppResult<ErrorDetails> {
        actor.require(VIEW)?;
        let group = self.find(id).await?;
        let today = self.clock.now().date_naive();
        let first = today - Days::new(CHART_DAYS - 1);
        let since = first.and_time(chrono::NaiveTime::MIN).and_utc();

        let mut days: BTreeMap<NaiveDate, u64> = first
            .iter_days()
            .take_while(|day| *day <= today)
            .map(|day| (day, 0))
            .collect();
        let mut platforms: BTreeMap<&str, (Platform, u64)> = BTreeMap::new();
        let mut versions: BTreeMap<(&str, String), (Platform, u64)> = BTreeMap::new();
        for row in self.repository.counts(id, since).await? {
            *days.entry(row.day).or_default() += row.count;
            let key = row.platform.as_str();
            platforms.entry(key).or_insert((row.platform, 0)).1 += row.count;
            versions
                .entry((key, row.app_version))
                .or_insert((row.platform, 0))
                .1 += row.count;
        }
        let mut platforms: Vec<_> = platforms.into_values().collect();
        platforms.sort_by_key(|(_, count)| std::cmp::Reverse(*count));
        let mut versions: Vec<_> = versions
            .into_iter()
            .map(|((_, version), (platform, count))| (platform, version, count))
            .collect();
        versions.sort_by_key(|(_, _, count)| std::cmp::Reverse(*count));
        Ok(ErrorDetails {
            samples: self.repository.samples(id).await?,
            days: days.into_iter().collect(),
            platforms,
            versions,
            group,
        })
    }

    async fn find(&self, id: Uuid) -> AppResult<ErrorGroup> {
        self.repository
            .get(id, self.day_ago())
            .await?
            .ok_or(AppError::NotFound)
    }

    pub async fn set_status(&self, actor: &Actor, id: Uuid, status: ErrorStatus) -> AppResult<()> {
        actor.require(MANAGE)?;
        let before = self.find(id).await?;
        if before.status == status {
            return Ok(());
        }
        let now = self.clock.now();
        if !self
            .repository
            .set_status(id, status, now, &actor.email)
            .await?
        {
            return Err(AppError::NotFound);
        }
        let target = format!(
            "app_error:{id} {} ({} → {})",
            before.title(),
            before.status.label(),
            status.label()
        );
        self.audit
            .record(actor, AuditAction::AppErrorStatusChanged, Some(target))
            .await?;
        Ok(())
    }

    /// Deletes the error with its counts and samples. When it happens again
    /// it comes back as a new one.
    pub async fn delete(&self, actor: &Actor, id: Uuid) -> AppResult<()> {
        actor.require(MANAGE)?;
        let group = self.find(id).await?;
        if !self.repository.delete(id).await? {
            return Err(AppError::NotFound);
        }
        self.audit
            .record(
                actor,
                AuditAction::AppErrorDeleted,
                Some(format!("app_error:{id} {}", group.title())),
            )
            .await?;
        Ok(())
    }

    /// Emails the open errors that suddenly happen often. Returns how many.
    /// They are marked after sending, so a failed email is tried again.
    pub async fn alert_spikes(&self) -> AppResult<usize> {
        let settings = self.settings.snapshot().await?;
        let to = settings.text(&ALERT_EMAIL);
        if to.is_empty() {
            return Ok(0);
        }
        let now = self.clock.now();
        // The hour before too: at 10:05, the last minutes are mostly in it.
        let since = hour_of(now) - Duration::hours(1);
        let spiking = self
            .repository
            .spiking(&SpikeQuery {
                since,
                usual_since: since - Duration::days(7),
                threshold: u32::try_from(settings.int(&SPIKE_THRESHOLD)).unwrap_or(u32::MAX),
                factor: SPIKE_FACTOR,
                alerted_before: now - Duration::hours(6),
                limit: EMAIL_ERRORS,
            })
            .await?;
        if spiking.is_empty() {
            return Ok(0);
        }
        let lines = lines(spiking.iter().map(|(group, count)| (group, *count)));
        self.send(&emails::SPIKE, to, &[("errors", &lines)]).await?;
        let ids: Vec<Uuid> = spiking.iter().map(|(group, _)| group.id).collect();
        self.repository.mark_alerted(&ids, now).await?;
        Ok(ids.len())
    }

    /// Returns whether an email was sent: not when it is off or nothing
    /// happened.
    pub async fn send_daily_summary(&self) -> AppResult<bool> {
        let settings = self.settings.snapshot().await?;
        let to = settings.text(&ALERT_EMAIL);
        if to.is_empty() || !settings.bool(&DAILY_SUMMARY) {
            return Ok(false);
        }
        let since = self.day_ago();
        let top = self.repository.top(since, EMAIL_ERRORS).await?;
        if top.is_empty() {
            return Ok(false);
        }
        let totals = self.repository.totals(since).await?;
        let lines = lines(top.iter().map(|group| (group, group.recent)));
        self.send(
            &emails::DAILY_SUMMARY,
            to,
            &[
                ("total", &totals.errors.to_string()),
                ("new", &totals.new_groups.to_string()),
                ("errors", &lines),
            ],
        )
        .await?;
        Ok(true)
    }

    async fn send(
        &self,
        def: &'static EmailDef,
        to: &str,
        values: &[(&str, &str)],
    ) -> AppResult<()> {
        let link = format!("{}/admin/app-errors", self.base_url);
        let mut values = values.to_vec();
        values.push(("link", &link));
        self.emails.send(def, to, "", &values).await
    }

    /// Deletes what is older than the "Keep errors for" setting.
    pub async fn delete_old(&self) -> AppResult<u64> {
        let days = self.settings.snapshot().await?.int(&KEEP_DAYS);
        let cutoff = hour_of(self.clock.now() - Duration::days(days));
        self.repository.delete_before(cutoff).await
    }
}

fn lines<'a>(errors: impl Iterator<Item = (&'a ErrorGroup, u64)>) -> String {
    let mut text = String::new();
    for (group, count) in errors {
        let _ = writeln!(text, "{}", group.email_line(count));
    }
    text.trim_end().to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{access::BuiltinRole, testing::InMemory};

    struct Setup {
        fakes: InMemory,
        settings: Arc<SettingsService>,
        service: AppErrorsService,
        owner: Actor,
    }

    async fn setup() -> Setup {
        let fakes = InMemory::new();
        let settings = Arc::new(fakes.settings_service());
        let service = fakes.app_errors_service(settings.clone());
        let owner = fakes
            .add_admin_with_role("owner@example.com", BuiltinRole::Owner)
            .await
            .actor();
        Setup {
            fakes,
            settings,
            service,
            owner,
        }
    }

    impl Setup {
        /// Saves the module's settings form; toggles left out are off.
        async fn save(&self, form: &[(&str, &str)]) {
            let form: Vec<(String, String)> = [
                ("app_errors.spike_threshold", "10"),
                ("app_errors.keep_days", "30"),
            ]
            .iter()
            .chain(form)
            .map(|(key, value)| ((*key).to_owned(), (*value).to_owned()))
            .collect();
            self.settings
                .update(&self.owner, "app_errors", &form)
                .await
                .unwrap();
        }

        async fn report(&self, times: usize, message: &str, version: &str) {
            for _ in 0..times {
                let sent = self
                    .service
                    .record(&ErrorSender::default(), vec![error(message, version)])
                    .await
                    .unwrap();
                assert_eq!(sent.accepted, 1);
            }
        }

        async fn groups(&self) -> Vec<ErrorGroup> {
            let page = PageRequest::from_query(None, None).unwrap();
            self.service
                .list(&self.owner, &ErrorFilter::default(), &page)
                .await
                .unwrap()
                .items
        }
    }

    fn error(message: &str, version: &str) -> ErrorInput {
        ErrorInput {
            platform: "android".into(),
            app_version: version.into(),
            tag: Some("profile".into()),
            message: message.into(),
            ..ErrorInput::default()
        }
    }

    const ON: (&str, &str) = ("app_errors.reporting", "true");
    const TO: (&str, &str) = ("app_errors.alert_email", "dev@example.com");

    #[tokio::test]
    async fn the_same_error_is_one_group_with_counts_per_day_and_version() {
        let app = setup().await;
        app.report(2, "save 1 failed", "1.0").await;
        app.fakes.clock.advance(Duration::days(2));
        app.report(1, "save 2 failed", "1.1").await;
        app.report(1, "load failed", "1.1").await;

        let groups = app.groups().await;
        let save = groups.iter().find(|group| group.total == 3).unwrap();
        let details = app.service.details(&app.owner, save.id).await.unwrap();

        assert_eq!(groups.len(), 2);
        assert_eq!((save.recent, save.message.as_str()), (1, "save 2 failed"));
        assert_eq!(details.samples.len(), 3);
        assert_eq!(details.platforms, [(Platform::Android, 3)]);
        assert_eq!(details.versions[0], (Platform::Android, "1.0".into(), 2));
        let days: Vec<u64> = details.days.iter().map(|(_, count)| *count).collect();
        assert_eq!(days, [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 2, 0, 1]);
    }

    #[tokio::test]
    async fn one_request_and_one_install_are_limited_and_empty_reports_skipped() {
        let app = setup().await;
        let many = (0..30).map(|_| error("x", "1.0")).collect();
        let sender = ErrorSender {
            installation_id: Some(Uuid::now_v7()),
            address: None,
        };

        let sent = app.service.record(&sender, many).await.unwrap();
        assert_eq!(sent.accepted, MAX_PER_REQUEST);
        for _ in 1..MAX_PER_INSTALL {
            let empty = app.service.record(&sender, vec![error(" ", "1")]).await;
            assert_eq!(empty.unwrap().accepted, 0);
        }
        let refused = app.service.record(&sender, vec![]).await;
        assert!(matches!(refused, Err(AppError::RateLimited)));
        app.report(1, "another install", "1.0").await;
    }

    #[tokio::test]
    async fn the_kill_switch_stores_nothing_and_tells_the_app() {
        let app = setup().await;
        app.save(&[]).await;

        let sent = app
            .service
            .record(&ErrorSender::default(), vec![error("x", "1.0")])
            .await
            .unwrap();

        assert_eq!((sent.accepted, sent.enabled), (0, false));
        assert_eq!(app.groups().await, []);
    }

    #[tokio::test]
    async fn a_resolved_error_opens_again_only_in_a_new_version() {
        let app = setup().await;
        app.report(1, "save failed", "1.0").await;
        let id = app.groups().await[0].id;
        app.service
            .set_status(&app.owner, id, ErrorStatus::Resolved)
            .await
            .unwrap();

        app.fakes.clock.advance(Duration::hours(2));
        app.report(1, "save failed", "1.0").await;
        let old_version = app.groups().await.remove(0);
        app.report(1, "save failed", "1.1").await;
        let new_version = app.groups().await.remove(0);

        assert_eq!(old_version.status, ErrorStatus::Resolved);
        assert_eq!(new_version.status, ErrorStatus::Open);
        assert_eq!(new_version.status_changed_by, None);
        assert_eq!(new_version.total, 3);
    }

    #[tokio::test]
    async fn a_spike_is_emailed_once_and_not_for_errors_that_are_always_frequent() {
        let app = setup().await;
        assert_eq!(app.service.alert_spikes().await.unwrap(), 0);
        app.save(&[ON, TO]).await;
        // 10 an hour, all week long.
        for _ in 0..(7 * 24) {
            app.report(10, "noisy", "1.0").await;
            app.fakes.clock.advance(Duration::hours(1));
        }
        app.report(10, "noisy", "1.0").await;
        app.report(9, "rare", "1.0").await;
        assert_eq!(app.service.alert_spikes().await.unwrap(), 0);

        app.report(1, "rare", "1.0").await;
        assert_eq!(app.service.alert_spikes().await.unwrap(), 1);
        assert_eq!(app.service.alert_spikes().await.unwrap(), 0);

        let sent = app.fakes.mailer.sent();
        assert_eq!(sent.len(), 1);
        assert_eq!(sent[0].to, "dev@example.com");
        assert!(
            sent[0].body.contains("- profile: 10 times"),
            "{}",
            sent[0].body
        );
        assert!(!sent[0].body.contains("rare"), "no text from strangers");
        assert!(sent[0].body.contains("/admin/app-errors"));
    }

    #[tokio::test]
    async fn the_daily_summary_needs_errors_and_an_address() {
        let app = setup().await;
        app.save(&[ON, TO, ("app_errors.daily_summary", "true")])
            .await;
        assert!(!app.service.send_daily_summary().await.unwrap());

        app.report(3, "save failed", "1.0").await;
        assert!(app.service.send_daily_summary().await.unwrap());
        app.save(&[ON, TO]).await;
        assert!(!app.service.send_daily_summary().await.unwrap());

        let sent = app.fakes.mailer.sent();
        assert_eq!(sent.len(), 1);
        assert!(
            sent[0].subject.contains("3 app errors"),
            "{}",
            sent[0].subject
        );
        assert!(sent[0].body.contains("first time: 1"), "{}", sent[0].body);
    }

    #[tokio::test]
    async fn errors_that_stopped_are_deleted_after_the_set_days() {
        let app = setup().await;
        app.report(1, "stopped", "1.0").await;
        app.report(1, "still here", "1.0").await;
        app.fakes.clock.advance(Duration::days(31));
        app.report(1, "still here", "1.0").await;

        assert_eq!(app.service.delete_old().await.unwrap(), 1);
        assert_eq!(app.groups().await.len(), 1);
    }

    #[tokio::test]
    async fn only_managers_change_errors_and_changes_are_audited() {
        let app = setup().await;
        app.report(1, "save failed", "1.0").await;
        let id = app.groups().await[0].id;
        let viewer = app
            .fakes
            .add_admin_with_role("viewer@example.com", BuiltinRole::Viewer)
            .await
            .actor();

        let refused = app
            .service
            .set_status(&viewer, id, ErrorStatus::Ignored)
            .await;
        assert!(matches!(refused, Err(AppError::Forbidden)));
        assert!(matches!(
            app.service.delete(&viewer, id).await,
            Err(AppError::Forbidden)
        ));
        app.service
            .set_status(&app.owner, id, ErrorStatus::Ignored)
            .await
            .unwrap();
        app.service.delete(&app.owner, id).await.unwrap();

        let recent = app.fakes.audit_service().recent(5).await.unwrap();
        let actions: Vec<_> = recent.iter().map(|entry| entry.action).collect();
        assert!(actions.contains(&AuditAction::AppErrorStatusChanged));
        assert!(actions.contains(&AuditAction::AppErrorDeleted));
        assert!(matches!(
            app.service.details(&app.owner, id).await,
            Err(AppError::NotFound)
        ));
    }
}
