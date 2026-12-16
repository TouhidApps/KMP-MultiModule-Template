use std::{collections::BTreeMap, sync::Arc};

use app_core::{
    clock::Clock,
    error::AppResult,
    pagination::{Page, PageRequest},
};
use chrono::{Duration, NaiveDate, NaiveTime};
use uuid::Uuid;

use super::{
    model::{
        Attempt, AttemptFilter, AttemptTally, Audience, Device, Funnel, NewAttempt, Outcome,
        email_fingerprint, email_hint,
    },
    permissions::VIEW,
    repository::LoginAnalyticsRepository,
    settings::KEEP_DAYS,
};
use crate::{
    auth::LoginThrottle,
    settings::SettingsService,
    shared::{Actor, Email, Period},
};

/// Tries stored per minute and server, so a flood can't fill the database.
const MAX_PER_MINUTE: usize = 600;
const MAX_USER_AGENT_CHARS: usize = 300;
const TOP_ADDRESSES: u32 = 5;

/// Everything the admin page shows above the list, for one period.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoginReport {
    pub signed_in: u64,
    pub failed: u64,
    pub new_accounts: u64,
    /// Finished sign-ins, oldest first, days without any too.
    pub days: Vec<(NaiveDate, u64)>,
    /// Finished sign-ins per method.
    pub methods: Vec<(&'static str, u64)>,
    /// Failed tries per reason.
    pub reasons: Vec<(&'static str, u64)>,
    /// Finished sign-ins per device.
    pub devices: Vec<(&'static str, u64)>,
    /// Failed tries per IP address.
    pub addresses: Vec<(String, u64)>,
    /// Only for the app.
    pub funnel: Option<Funnel>,
}

impl LoginReport {
    /// Of the finished tries, how many signed in. `None` without any.
    #[must_use]
    pub fn success_percent(&self) -> Option<u64> {
        (self.signed_in * 100).checked_div(self.signed_in + self.failed)
    }
}

pub struct LoginAnalyticsService {
    repository: Arc<dyn LoginAnalyticsRepository>,
    settings: Arc<SettingsService>,
    clock: Arc<dyn Clock>,
    stored: LoginThrottle,
}

impl LoginAnalyticsService {
    #[must_use]
    pub fn new(
        repository: Arc<dyn LoginAnalyticsRepository>,
        settings: Arc<SettingsService>,
        clock: Arc<dyn Clock>,
    ) -> Self {
        Self {
            repository,
            settings,
            clock,
            stored: LoginThrottle::new(MAX_PER_MINUTE, Duration::minutes(1)),
        }
    }

    /// Stores a try. A problem is only logged: it must never stop a sign-in.
    pub async fn record(&self, attempt: NewAttempt<'_>) {
        let now = self.clock.now();
        if self.stored.is_locked("", now) {
            tracing::warn!("too many sign-in tries this minute; this one is not recorded");
            return;
        }
        self.stored.record_failure("", now);
        let email = attempt.email.and_then(|email| Email::parse(email).ok());
        let user_agent = attempt
            .user_agent
            .map(str::trim)
            .filter(|agent| !agent.is_empty());
        let row = Attempt {
            id: Uuid::now_v7(),
            at: now,
            audience: attempt.audience,
            method: attempt.method,
            outcome: attempt.outcome,
            email_hash: email.as_ref().map(email_fingerprint),
            email_hint: email.as_ref().map(email_hint),
            user_id: None,
            ip: attempt.ip.filter(|ip| !ip.is_empty()),
            user_agent: user_agent.map(|agent| agent.chars().take(MAX_USER_AGENT_CHARS).collect()),
            device: Device::of(user_agent.unwrap_or_default()),
        };
        if let Err(error) = self.repository.insert(&row, email.as_ref()).await {
            tracing::warn!(%error, "a sign-in try was not recorded");
        }
    }

    /// Deletes the tries of an app user who deleted their account. A problem
    /// is only logged: the account is gone, and the tries go when they are
    /// old.
    pub async fn forget_app_user(&self, email: &str) {
        let Ok(email) = Email::parse(email) else {
            return;
        };
        let fingerprint = email_fingerprint(&email);
        if let Err(error) = self.repository.delete_app_email(&fingerprint).await {
            tracing::warn!(%error, "the sign-in tries of a deleted account were not deleted");
        }
    }

    pub async fn list(
        &self,
        actor: &Actor,
        filter: &AttemptFilter,
        page: &PageRequest,
    ) -> AppResult<Page<Attempt>> {
        actor.require(VIEW)?;
        self.repository.list(filter, page).await
    }

    pub async fn report(
        &self,
        actor: &Actor,
        audience: Audience,
        period: Period,
    ) -> AppResult<LoginReport> {
        actor.require(VIEW)?;
        let today = self.clock.now().date_naive();
        let first_day = period.first_day(today);
        let since = first_day.and_time(NaiveTime::MIN).and_utc();

        let mut days: BTreeMap<NaiveDate, u64> = first_day
            .iter_days()
            .take_while(|day| *day <= today)
            .map(|day| (day, 0))
            .collect();
        days.extend(self.repository.sign_ins_per_day(audience, since).await?);
        let tallies = self.repository.tallies(audience, since).await?;
        let success = |tally: &AttemptTally| tally.outcome.is_success();
        let failure = |tally: &AttemptTally| tally.outcome.is_failure();
        let created = |tally: &AttemptTally| tally.outcome == Outcome::AccountCreated;
        Ok(LoginReport {
            signed_in: total(&tallies, success),
            failed: total(&tallies, failure),
            new_accounts: total(&tallies, created),
            days: days.into_iter().collect(),
            methods: shares(&tallies, success, |tally| tally.method.label()),
            reasons: shares(&tallies, failure, |tally| tally.outcome.label()),
            devices: shares(&tallies, success, |tally| tally.device.label()),
            addresses: self
                .repository
                .failing_addresses(audience, since, TOP_ADDRESSES)
                .await?,
            funnel: match audience {
                Audience::App => Some(self.repository.funnel(since).await?),
                Audience::Admin => None,
            },
        })
    }

    /// Deletes what is older than the "Keep sign-in tries for" setting.
    pub async fn delete_old(&self) -> AppResult<u64> {
        let days = self.settings.snapshot().await?.int(&KEEP_DAYS);
        self.repository
            .delete_before(self.clock.now() - Duration::days(days))
            .await
    }
}

fn total(tallies: &[AttemptTally], counts: impl Fn(&AttemptTally) -> bool) -> u64 {
    tallies
        .iter()
        .filter(|tally| counts(tally))
        .map(|tally| tally.count)
        .sum()
}

/// Added up per name, most first.
fn shares(
    tallies: &[AttemptTally],
    counts: impl Fn(&AttemptTally) -> bool,
    name: impl Fn(&AttemptTally) -> &'static str,
) -> Vec<(&'static str, u64)> {
    let mut names = BTreeMap::<&'static str, u64>::new();
    for tally in tallies.iter().filter(|tally| counts(tally)) {
        *names.entry(name(tally)).or_default() += tally.count;
    }
    let mut names: Vec<_> = names.into_iter().collect();
    names.sort_by_key(|(_, count)| std::cmp::Reverse(*count));
    names
}

#[cfg(test)]
mod tests {
    use app_core::error::AppError;

    use super::*;
    use crate::{
        access::BuiltinRole,
        login_analytics::{Method, ResultFilter},
        shared::PermissionSet,
        testing::InMemory,
    };

    const PHONE: &str = "KMP/1.2.0 (Android 15; Pixel 9)";

    struct Setup {
        fakes: InMemory,
        service: LoginAnalyticsService,
        viewer: Actor,
    }

    async fn setup() -> Setup {
        let fakes = InMemory::new();
        let service = fakes.login_analytics_service(Arc::new(fakes.settings_service()));
        let viewer = fakes
            .add_admin_with_role("viewer@example.com", BuiltinRole::Viewer)
            .await
            .actor();
        Setup {
            fakes,
            service,
            viewer,
        }
    }

    impl Setup {
        async fn app(&self, method: Method, outcome: Outcome, email: &str) {
            self.attempt(Audience::App, method, outcome, email).await;
        }

        async fn attempt(&self, audience: Audience, method: Method, outcome: Outcome, email: &str) {
            let attempt = NewAttempt {
                audience,
                method,
                outcome,
                email: Some(email),
                ip: Some("203.0.113.7".into()),
                user_agent: Some(PHONE),
            };
            self.service.record(attempt).await;
        }

        async fn find(&self, filter: AttemptFilter) -> Vec<Attempt> {
            let page = PageRequest::default();
            let found = self.service.list(&self.viewer, &filter, &page).await;
            found.unwrap().items
        }

        async fn report(&self, audience: Audience) -> LoginReport {
            let report = self.service.report(&self.viewer, audience, Period::Week);
            report.await.unwrap()
        }
    }

    #[tokio::test]
    async fn a_try_keeps_who_where_and_what_but_not_the_address() {
        let setup = setup().await;
        let ada = setup.fakes.add_user("ada@example.com", None);
        setup
            .app(Method::Password, Outcome::WrongDetails, " Ada@Example.com")
            .await;
        // People type their password in the wrong field.
        setup
            .app(Method::Password, Outcome::WrongDetails, "hunter2")
            .await;

        let rows = setup.find(AttemptFilter::default()).await;
        assert_eq!(rows.len(), 2);
        let (typo, try_) = match &rows[..] {
            [a, b] if a.email_hint.is_none() => (a, b),
            [a, b] => (b, a),
            _ => unreachable!(),
        };
        assert_eq!((typo.email_hash, &typo.email_hint), (None, &None));
        assert_eq!(try_.email_hint.as_deref(), Some("a***@example.com"));
        assert_eq!(try_.user_id, Some(ada.id));
        assert_eq!(try_.ip.as_deref(), Some("203.0.113.7"));
        assert_eq!(try_.device, Device::Android);
        assert!(!format!("{rows:?}").contains("hunter2"));
    }

    #[tokio::test]
    async fn tries_are_found_by_whole_email_address_and_result() {
        let setup = setup().await;
        setup
            .app(Method::Password, Outcome::SignedIn, "ada@example.com")
            .await;
        setup
            .app(Method::Password, Outcome::Blocked, "bob@example.com")
            .await;
        setup
            .app(Method::EmailCode, Outcome::CodeSent, "bob@example.com")
            .await;
        let admin = "owner@example.com";
        setup
            .attempt(Audience::Admin, Method::TwoStep, Outcome::SignedIn, admin)
            .await;

        let all = AttemptFilter::default;
        let of = |result| AttemptFilter { result, ..all() };
        let admins = AttemptFilter {
            audience: Audience::Admin,
            ..all()
        };
        for (filter, count) in [
            (all(), 3),
            (admins, 1),
            (of(ResultFilter::SignedIn), 1),
            (of(ResultFilter::Failed), 1),
            (all().searching("BOB@example.com "), 2),
            (all().searching("bob"), 0),
            (all().searching("203.0.113.7"), 3),
            (all().searching("203.0.113.70"), 0),
            (all().searching(" "), 3),
        ] {
            let found = setup.find(filter.clone()).await;
            assert_eq!(found.len(), count, "{filter:?}");
        }
    }

    #[tokio::test]
    async fn the_report_counts_sign_ins_failures_and_reasons() {
        let setup = setup().await;
        let ada = "ada@example.com";
        setup
            .app(Method::Google, Outcome::AccountCreated, ada)
            .await;
        setup.fakes.clock.advance(Duration::days(8));
        setup
            .app(Method::Register, Outcome::AccountCreated, ada)
            .await;
        setup.fakes.clock.advance(Duration::days(1));
        for outcome in [
            Outcome::SignedIn,
            Outcome::SignedIn,
            Outcome::WrongDetails,
            Outcome::NeedsTwoStep,
        ] {
            setup.app(Method::Password, outcome, ada).await;
        }

        let report = setup.report(Audience::App).await;
        assert_eq!((report.signed_in, report.failed), (3, 1));
        assert_eq!(report.new_accounts, 1, "the first is too old");
        assert_eq!(report.success_percent(), Some(75));
        let counts: Vec<u64> = report.days.iter().map(|(_, count)| *count).collect();
        assert_eq!(counts, [0, 0, 0, 0, 0, 1, 2]);
        assert_eq!(
            report.methods,
            [("Password", 2), ("Sign-up with password", 1)]
        );
        assert_eq!(report.reasons, [("Wrong details", 1)]);
        assert_eq!(report.devices, [("Android", 3)]);
        assert_eq!(report.addresses, [("203.0.113.7".to_owned(), 1)]);

        let admins = setup.report(Audience::Admin).await;
        assert_eq!((admins.signed_in, admins.funnel), (0, None));
        assert_eq!(admins.success_percent(), None);
    }

    #[tokio::test]
    async fn the_funnel_counts_people_without_an_account_once_per_step() {
        let setup = setup().await;
        setup.fakes.add_user("old@example.com", None);
        for (method, outcome, email) in [
            // Asked twice, never entered the code.
            (Method::EmailCode, Outcome::CodeSent, "gone@example.com"),
            (Method::EmailCode, Outcome::CodeSent, "gone@example.com"),
            // Got the code wrong.
            (Method::EmailCode, Outcome::CodeSent, "typo@example.com"),
            (Method::EmailCode, Outcome::WrongDetails, "typo@example.com"),
            // Made it, three ways.
            (Method::EmailCode, Outcome::CodeSent, "code@example.com"),
            (
                Method::EmailCode,
                Outcome::AccountCreated,
                "code@example.com",
            ),
            (Method::Register, Outcome::NotAccepted, "form@example.com"),
            (
                Method::Register,
                Outcome::AccountCreated,
                "form@example.com",
            ),
            (Method::Google, Outcome::AccountCreated, "g@example.com"),
            // Not signing up: has an account, or uses the sign-in form.
            (Method::EmailCode, Outcome::CodeSent, "old@example.com"),
            (Method::Register, Outcome::NotAccepted, "old@example.com"),
            (Method::Password, Outcome::WrongDetails, "who@example.com"),
        ] {
            setup.app(method, outcome, email).await;
        }

        let funnel = setup.report(Audience::App).await.funnel;
        let expected = Funnel {
            started: 5,
            entered: 4,
            created: 3,
        };
        assert_eq!(funnel, Some(expected));
    }

    #[tokio::test]
    async fn a_flood_does_not_fill_the_database() {
        let setup = setup().await;
        for _ in 0..MAX_PER_MINUTE + 5 {
            setup
                .app(Method::Password, Outcome::TooManyTries, "a@example.com")
                .await;
        }
        assert_eq!(
            setup.report(Audience::App).await.failed,
            MAX_PER_MINUTE as u64
        );

        setup.fakes.clock.advance(Duration::minutes(2));
        setup
            .app(Method::Password, Outcome::SignedIn, "a@example.com")
            .await;
        assert_eq!(setup.report(Audience::App).await.signed_in, 1);
    }

    #[tokio::test]
    async fn old_tries_and_those_of_deleted_accounts_go() {
        let setup = setup().await;
        setup
            .app(Method::Password, Outcome::SignedIn, "ada@example.com")
            .await;
        setup.fakes.clock.advance(Duration::days(91));
        let bob = "bob@example.com";
        setup.app(Method::EmailCode, Outcome::CodeSent, bob).await;
        setup
            .attempt(Audience::Admin, Method::Password, Outcome::SignedIn, bob)
            .await;

        assert_eq!(setup.service.delete_old().await.unwrap(), 1);
        setup.service.forget_app_user(bob).await;
        assert_eq!(setup.find(AttemptFilter::default()).await, []);
        let admin = setup.report(Audience::Admin).await;
        assert_eq!(admin.signed_in, 1, "an admin with the same email stays");
    }

    #[tokio::test]
    async fn the_permission_is_needed() {
        let setup = setup().await;
        let nobody = Actor {
            permissions: PermissionSet::from_keys(["users.view"]),
            ..setup.viewer.clone()
        };
        let page = PageRequest::default();
        let filter = AttemptFilter::default();
        let list = setup.service.list(&nobody, &filter, &page).await;
        assert!(matches!(list, Err(AppError::Forbidden)));
        let report = setup
            .service
            .report(&nobody, Audience::App, Period::Week)
            .await;
        assert!(matches!(report, Err(AppError::Forbidden)));
    }
}
