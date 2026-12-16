use std::{collections::BTreeMap, net::IpAddr, sync::Arc};

use app_core::{
    clock::Clock,
    error::AppResult,
    pagination::{Page, PageRequest},
};
use chrono::{Days, Duration, NaiveTime};
use uuid::Uuid;

use super::{
    limiter::RateLimiter,
    model::{BlockedCall, CallTally, Caller, CallerKind, Report},
    permissions::VIEW,
    repository::RateLimitRepository,
    settings::{BLOCKING, KEEP_DAYS, PER_ADDRESS, PER_INSTALL, PER_USER},
};
use crate::{
    settings::{SettingDef, SettingsService},
    shared::{Actor, Period, hour_of},
};

/// Callers shown on the page.
const TOP_CALLERS: u32 = 10;

/// A call that has to wait.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OverLimit {
    pub retry_after_seconds: u64,
}

pub struct RateLimitsService {
    limiter: RateLimiter,
    repository: Arc<dyn RateLimitRepository>,
    settings: Arc<SettingsService>,
    clock: Arc<dyn Clock>,
}

impl RateLimitsService {
    #[must_use]
    pub fn new(
        repository: Arc<dyn RateLimitRepository>,
        settings: Arc<SettingsService>,
        clock: Arc<dyn Clock>,
    ) -> Self {
        Self {
            limiter: RateLimiter::default(),
            repository,
            settings,
            clock,
        }
    }

    /// Counts an API call, once, and checks where it comes from. `route` is
    /// the pattern, never the address with its ids.
    pub async fn check(
        &self,
        address: Option<IpAddr>,
        installation_id: Option<Uuid>,
        route: &str,
    ) -> Result<(), OverLimit> {
        self.limiter.count_call(self.clock.now());
        if let Some(ip) = address {
            let caller = Caller::address(ip);
            self.check_caller(&caller, &PER_ADDRESS, route).await?;
        }
        if let Some(id) = installation_id {
            let caller = Caller::install(id);
            self.check_caller(&caller, &PER_INSTALL, route).await?;
        }
        Ok(())
    }

    /// The same call, once it is known who is signed in.
    pub async fn check_user(&self, user_id: Uuid, route: &str) -> Result<(), OverLimit> {
        self.check_caller(&Caller::user(user_id), &PER_USER, route)
            .await
    }

    async fn check_caller(
        &self,
        caller: &Caller,
        limit: &SettingDef,
        route: &str,
    ) -> Result<(), OverLimit> {
        // Without the settings nobody is refused: this must not add to the
        // trouble when the database is away.
        let limit = match self.settings.snapshot().await {
            Ok(settings) if settings.bool(&BLOCKING) && !caller.is_private_address() => {
                u32::try_from(settings.int(limit)).ok()
            }
            _ => None,
        };
        self.limiter
            .check(caller, limit, route, self.clock.now())
            .map_err(|retry_after_seconds| OverLimit {
                retry_after_seconds,
            })
    }

    /// Saves what was counted since the last time. When that fails it waits
    /// for the next try.
    pub async fn save_counted(&self) -> AppResult<()> {
        let counts = self.limiter.take_counts(self.clock.now());
        if counts.is_empty() {
            return Ok(());
        }
        let saved = self.repository.save(&counts).await;
        if saved.is_err() {
            self.limiter.put_back(counts);
        }
        saved
    }

    pub async fn report(
        &self,
        actor: &Actor,
        kind: CallerKind,
        period: Period,
    ) -> AppResult<Report> {
        actor.require(VIEW)?;
        let first = period.first_day(self.clock.now().date_naive());
        let since = first.and_time(NaiveTime::MIN).and_utc();
        let mut counted: BTreeMap<_, _> = self.repository.days(since).await?.into_iter().collect();
        let mut total = CallTally::default();
        let days = (0..period.days())
            .map(|number| {
                let day = first + Days::new(number);
                let tally = counted.remove(&day).unwrap_or_default();
                total.add(tally);
                (day, tally)
            })
            .collect();
        let callers = self
            .repository
            .top_callers(kind, since, TOP_CALLERS)
            .await?;
        Ok(Report {
            total,
            days,
            callers,
        })
    }

    pub async fn blocked(
        &self,
        actor: &Actor,
        kind: Option<CallerKind>,
        page: &PageRequest,
    ) -> AppResult<Page<BlockedCall>> {
        actor.require(VIEW)?;
        self.repository.blocked(kind, page).await
    }

    /// When an app user deletes their account. A failure must not stop that:
    /// it is logged, and the rows go when they are old.
    pub async fn forget_user(&self, user_id: Uuid) {
        let caller = Caller::user(user_id);
        self.limiter.forget(&caller);
        if let Err(error) = self.repository.forget(&caller).await {
            tracing::warn!(%error, "the API calls of a deleted account were not deleted");
        }
    }

    /// Deletes what is older than the "Keep callers for" setting.
    pub async fn delete_old(&self) -> AppResult<u64> {
        let days = self.settings.snapshot().await?.int(&KEEP_DAYS);
        let cutoff = hour_of(self.clock.now() - Duration::days(days));
        self.repository.delete_before(cutoff).await
    }
}

#[cfg(test)]
mod tests {
    use app_core::error::AppError;

    use super::*;
    use crate::{access::BuiltinRole, shared::PermissionSet, testing::InMemory};

    const ROUTE: &str = "GET /api/v1/faqs";
    const PUBLIC: &str = "203.0.113.7";

    struct Setup {
        fakes: InMemory,
        settings: Arc<SettingsService>,
        service: RateLimitsService,
        viewer: Actor,
        owner: Actor,
    }

    async fn setup() -> Setup {
        let fakes = InMemory::new();
        let settings = Arc::new(fakes.settings_service());
        let service = fakes.rate_limits_service(settings.clone());
        let add = |email, role| fakes.add_admin_with_role(email, role);
        let viewer = add("viewer@example.com", BuiltinRole::Viewer).await.actor();
        let owner = add("owner@example.com", BuiltinRole::Owner).await.actor();
        Setup {
            fakes,
            settings,
            service,
            viewer,
            owner,
        }
    }

    impl Setup {
        async fn set(&self, blocking: bool, key: &str, value: &str) {
            let mut form = vec![(key.to_owned(), value.to_owned())];
            if blocking {
                form.push((BLOCKING.key.to_owned(), "true".to_owned()));
            }
            let saved = self.settings.update(&self.owner, "rate_limits", &form);
            saved.await.unwrap();
        }

        /// How many of `calls` from `address` and `install` are refused.
        async fn refused(&self, calls: u32, address: &str, install: Option<u128>) -> u32 {
            let mut refused = 0;
            for _ in 0..calls {
                let (ip, id) = (address.parse().ok(), install.map(Uuid::from_u128));
                refused += u32::from(self.service.check(ip, id, ROUTE).await.is_err());
            }
            refused
        }

        async fn report(&self, kind: CallerKind) -> Report {
            let report = self.service.report(&self.viewer, kind, Period::Week);
            report.await.unwrap()
        }

        async fn blocked(&self) -> Vec<BlockedCall> {
            let page = PageRequest::default();
            let found = self.service.blocked(&self.viewer, None, &page).await;
            found.unwrap().items
        }
    }

    #[tokio::test]
    async fn addresses_installs_and_users_have_their_own_limits() {
        let setup = setup().await;
        assert_eq!(setup.refused(125, PUBLIC, Some(1)).await, 5, "the install");
        assert_eq!(setup.refused(480, PUBLIC, None).await, 5, "the address");
        assert_eq!(setup.refused(1, "203.0.113.8", Some(2)).await, 0);

        let user = Uuid::from_u128(9);
        for _ in 0..240 {
            setup.service.check_user(user, ROUTE).await.unwrap();
        }
        let refused = setup.service.check_user(user, ROUTE).await.unwrap_err();
        assert!(refused.retry_after_seconds > 0);
    }

    #[tokio::test]
    async fn settings_change_the_limits_and_can_turn_them_off() {
        let setup = setup().await;
        setup.set(true, PER_INSTALL.key, "10").await;
        assert_eq!(setup.refused(12, PUBLIC, Some(1)).await, 2);
        setup.set(false, PER_INSTALL.key, "10").await;
        assert_eq!(setup.refused(50, PUBLIC, Some(1)).await, 0);

        setup.service.save_counted().await.unwrap();
        let calls = setup.report(CallerKind::Install).await.total;
        assert_eq!((calls.calls, calls.blocked), (62, 2), "still counted");
    }

    #[tokio::test]
    async fn a_proxy_nobody_listed_does_not_lock_everyone_out() {
        let setup = setup().await;
        assert_eq!(setup.refused(1_000, "172.18.0.1", None).await, 0);
        setup.service.save_counted().await.unwrap();
        let callers = setup.report(CallerKind::Address).await.callers;
        assert_eq!(callers[0].1.calls, 1_000, "but the page shows it");
    }

    #[tokio::test]
    async fn admins_see_the_busiest_callers_and_what_was_refused() {
        let setup = setup().await;
        setup.refused(125, PUBLIC, Some(1)).await;
        setup.refused(70, "203.0.113.8", None).await;
        setup.refused(5, "203.0.113.9", None).await;
        setup.service.save_counted().await.unwrap();

        let report = setup.report(CallerKind::Address).await;
        assert_eq!(report.days.len(), 7);
        assert_eq!(report.days[6].1.calls, 200);
        let callers: Vec<_> = report
            .callers
            .iter()
            .map(|(caller, tally)| (caller.id.as_str(), tally.calls))
            .collect();
        assert_eq!(callers, [(PUBLIC, 125), ("203.0.113.8", 70)]);
        let blocked = setup.blocked().await;
        assert_eq!(blocked.len(), 1);
        assert_eq!(blocked[0].caller, Caller::install(Uuid::from_u128(1)));
        assert_eq!((blocked[0].route.as_str(), blocked[0].times), (ROUTE, 5));
    }

    #[tokio::test]
    async fn nothing_is_lost_or_counted_twice_while_the_database_is_away() {
        let setup = setup().await;
        setup.refused(125, PUBLIC, Some(1)).await;
        setup.fakes.rate_limits.go_away(true);
        assert!(setup.service.save_counted().await.is_err());
        setup.refused(5, PUBLIC, None).await;
        assert!(setup.service.save_counted().await.is_err());
        setup.fakes.rate_limits.go_away(false);
        setup.service.save_counted().await.unwrap();
        setup.service.save_counted().await.unwrap();

        let report = setup.report(CallerKind::Address).await;
        assert_eq!(report.total.calls, 130);
        assert_eq!(report.callers[0].1.calls, 130);
        assert_eq!(setup.blocked().await[0].times, 5);
    }

    #[tokio::test]
    async fn deleted_accounts_and_old_rows_go() {
        let setup = setup().await;
        let user = Uuid::from_u128(9);
        for _ in 0..70 {
            setup.service.check_user(user, ROUTE).await.unwrap();
        }
        setup.service.save_counted().await.unwrap();
        setup.service.check_user(user, ROUTE).await.unwrap();
        setup.service.forget_user(user).await;
        setup.service.save_counted().await.unwrap();
        assert_eq!(setup.report(CallerKind::User).await.callers, []);

        setup.refused(125, PUBLIC, Some(1)).await;
        setup.service.save_counted().await.unwrap();
        setup.fakes.clock.advance(Duration::days(32));
        assert!(setup.service.delete_old().await.unwrap() > 0);
        assert_eq!(setup.blocked().await, []);
    }

    #[tokio::test]
    async fn the_permission_is_needed() {
        let setup = setup().await;
        let nobody = Actor {
            permissions: PermissionSet::from_keys(["users.view"]),
            ..setup.viewer.clone()
        };
        let report = setup
            .service
            .report(&nobody, CallerKind::User, Period::Week);
        assert!(matches!(report.await, Err(AppError::Forbidden)));
        let page = PageRequest::default();
        let blocked = setup.service.blocked(&nobody, None, &page).await;
        assert!(matches!(blocked, Err(AppError::Forbidden)));
    }
}
