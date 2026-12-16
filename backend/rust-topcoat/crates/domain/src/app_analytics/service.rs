use std::{collections::BTreeMap, sync::Arc};

use app_core::{
    clock::Clock,
    error::{AppError, AppResult},
};
use chrono::{DateTime, Days, Duration, NaiveDate, Utc};

use super::{
    model::{EventBatch, EventCount, EventInput, EventKind, EventSender, VersionCount},
    permissions::VIEW,
    repository::AppAnalyticsRepository,
    settings::{COLLECTING, KEEP_DAYS},
};
use crate::{
    app_status::Platform,
    auth::LoginThrottle,
    settings::SettingsService,
    shared::{Actor, Period},
};

/// Requests per hour from one install: one every 30 seconds.
const MAX_PER_INSTALL: usize = 120;
/// Requests per hour from one network address. Mobile networks put many
/// phones behind one.
const MAX_PER_ADDRESS: usize = 6_000;
/// Different screens, clicks and events per day, over all platforms.
const MAX_NAMES: u32 = 10_000;
/// Rows in each list of the report.
const TOP: u32 = 10;

/// The answer to the app.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EventsRecorded {
    pub accepted: usize,
    /// `false`: collecting is off, send nothing more until the next start.
    pub enabled: bool,
}

/// Everything the admin page shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AnalyticsReport {
    /// Different installs today, in the last 7 and in the last 30 days.
    pub active_today: u64,
    pub active_week: u64,
    pub active_month: u64,
    /// In the period, like everything below.
    pub screen_views: u64,
    /// Oldest first, days without any too.
    pub days: Vec<(NaiveDate, u64)>,
    pub screens: Vec<EventCount>,
    pub clicks: Vec<EventCount>,
    pub events: Vec<EventCount>,
    /// Installs, most first.
    pub platforms: Vec<(Platform, u64)>,
    pub versions: Vec<VersionCount>,
}

pub struct AppAnalyticsService {
    repository: Arc<dyn AppAnalyticsRepository>,
    settings: Arc<SettingsService>,
    clock: Arc<dyn Clock>,
    by_install: LoginThrottle,
    by_address: LoginThrottle,
}

impl AppAnalyticsService {
    #[must_use]
    pub fn new(
        repository: Arc<dyn AppAnalyticsRepository>,
        settings: Arc<SettingsService>,
        clock: Arc<dyn Clock>,
    ) -> Self {
        Self {
            repository,
            settings,
            clock,
            by_install: LoginThrottle::new(MAX_PER_INSTALL, Duration::hours(1)),
            by_address: LoginThrottle::new(MAX_PER_ADDRESS, Duration::hours(1)),
        }
    }

    /// Counts what the app sends on the day it arrives, as phone clocks can
    /// be wrong. Events with an unusable name are skipped.
    pub async fn record(
        &self,
        sender: &EventSender,
        platform: &str,
        app_version: &str,
        events: &[EventInput],
    ) -> AppResult<EventsRecorded> {
        let platform: Platform = platform.trim().parse()?;
        if !self.settings.snapshot().await?.bool(&COLLECTING) {
            return Ok(EventsRecorded {
                accepted: 0,
                enabled: false,
            });
        }
        let now = self.clock.now();
        self.count(sender, now)?;
        let batch = EventBatch::new(platform, app_version, sender.installation_id, events);
        if !batch.counts.is_empty() {
            self.repository
                .record(&batch, now.date_naive(), MAX_NAMES)
                .await?;
        }
        Ok(EventsRecorded {
            accepted: batch.events(),
            enabled: true,
        })
    }

    fn count(&self, sender: &EventSender, now: DateTime<Utc>) -> AppResult<()> {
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

    pub async fn report(
        &self,
        actor: &Actor,
        period: Period,
        platform: Option<Platform>,
    ) -> AppResult<AnalyticsReport> {
        actor.require(VIEW)?;
        let today = self.clock.now().date_naive();
        let since = period.first_day(today);
        let repository = &self.repository;

        let mut days: BTreeMap<NaiveDate, u64> = since
            .iter_days()
            .take_while(|day| *day <= today)
            .map(|day| (day, 0))
            .collect();
        days.extend(repository.active_per_day(since, platform).await?);

        let mut versions = repository.versions(since, platform).await?;
        let mut platforms: BTreeMap<Platform, u64> = BTreeMap::new();
        for version in &versions {
            *platforms.entry(version.platform).or_default() += version.installs;
        }
        let mut platforms: Vec<_> = platforms.into_iter().collect();
        platforms.sort_by_key(|(_, installs)| std::cmp::Reverse(*installs));
        versions.truncate(TOP as usize);

        let top = |kind| repository.top(kind, since, platform, TOP);
        let active = |period: Period| repository.active(period.first_day(today), platform);
        Ok(AnalyticsReport {
            active_today: days.get(&today).copied().unwrap_or(0),
            active_week: active(Period::Week).await?,
            active_month: active(Period::Month).await?,
            screen_views: repository
                .total(EventKind::ScreenView, since, platform)
                .await?,
            screens: top(EventKind::ScreenView).await?,
            clicks: top(EventKind::Click).await?,
            events: top(EventKind::Business).await?,
            days: days.into_iter().collect(),
            platforms,
            versions,
        })
    }

    /// Deletes what is older than the "Keep analytics for" setting.
    pub async fn delete_old(&self) -> AppResult<u64> {
        let keep = self.settings.snapshot().await?.int(&KEEP_DAYS);
        let today = self.clock.now().date_naive();
        self.repository
            .delete_before(today - Days::new(keep.unsigned_abs()))
            .await
    }
}

#[cfg(test)]
mod tests {
    use uuid::Uuid;

    use super::*;
    use crate::{access::BuiltinRole, testing::InMemory};

    struct Setup {
        fakes: InMemory,
        settings: Arc<SettingsService>,
        service: AppAnalyticsService,
        owner: Actor,
    }

    async fn setup() -> Setup {
        let fakes = InMemory::new();
        let settings = Arc::new(fakes.settings_service());
        let service = fakes.app_analytics_service(settings.clone());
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
        async fn send(&self, install: Uuid, platform: &str, version: &str, events: &[EventInput]) {
            let sender = EventSender {
                installation_id: Some(install),
                address: None,
            };
            let sent = self
                .service
                .record(&sender, platform, version, events)
                .await
                .unwrap();
            assert_eq!(sent.accepted, events.len());
        }

        async fn report(&self, period: Period, platform: Option<Platform>) -> AnalyticsReport {
            self.service
                .report(&self.owner, period, platform)
                .await
                .unwrap()
        }
    }

    fn view(screen: &str) -> EventInput {
        EventInput {
            name: "screen_view".into(),
            screen: Some(screen.into()),
            element: None,
        }
    }

    fn click(screen: &str, element: &str) -> EventInput {
        EventInput {
            name: "ui_click".into(),
            screen: Some(screen.into()),
            element: Some(element.into()),
        }
    }

    fn event(name: &str) -> EventInput {
        EventInput {
            name: name.into(),
            ..EventInput::default()
        }
    }

    #[tokio::test]
    async fn the_report_counts_installs_once_and_events_every_time() {
        let app = setup().await;
        let (ada, bob) = (Uuid::now_v7(), Uuid::now_v7());
        app.send(ada, "android", "1.0", &[view("home"), view("home")])
            .await;
        app.fakes.clock.advance(Duration::days(10));
        app.send(
            ada,
            "android",
            "1.1",
            &[view("home"), click("home", "save")],
        )
        .await;
        app.send(
            bob,
            "ios",
            "1.1",
            &[view("profile"), event("profile_saved")],
        )
        .await;
        app.fakes.clock.advance(Duration::days(1));
        app.send(ada, "android", "1.1", &[view("home")]).await;

        let all = app.report(Period::Month, None).await;
        assert_eq!(
            (all.active_today, all.active_week, all.active_month),
            (1, 2, 2)
        );
        assert_eq!(all.days.len(), 30);
        assert_eq!(all.days[29].1, 1);
        assert_eq!(all.days[28].1, 2);
        assert_eq!(all.days[18].1, 1);
        assert_eq!(all.screen_views, 5);
        assert_eq!(all.screens[0].key.screen, "home");
        assert_eq!(all.screens[0].count, 4);
        assert_eq!(all.clicks[0].key.element, "save");
        assert_eq!(all.events[0].key.name, "profile_saved");
        // Ada's old version is not counted: she updated.
        assert_eq!(all.versions.len(), 2);
        assert!(all.versions.iter().all(|row| row.app_version == "1.1"));

        let week = app.report(Period::Week, Some(Platform::Ios)).await;
        assert_eq!((week.active_today, week.active_month), (0, 1));
        assert_eq!(week.platforms, [(Platform::Ios, 1)]);
        assert_eq!((week.screen_views, week.clicks.len()), (1, 0));
    }

    #[tokio::test]
    async fn the_kill_switch_stores_nothing_and_tells_the_app() {
        let app = setup().await;
        let off = [("app_analytics.keep_days".to_owned(), "90".to_owned())];
        app.settings
            .update(&app.owner, "app_analytics", &off)
            .await
            .unwrap();

        let sent = app
            .service
            .record(&EventSender::default(), "web", "1.0", &[view("home")])
            .await
            .unwrap();

        assert_eq!((sent.accepted, sent.enabled), (0, false));
        assert_eq!(app.report(Period::Week, None).await.screen_views, 0);
    }

    #[tokio::test]
    async fn one_install_is_limited_and_an_unknown_platform_refused() {
        let app = setup().await;
        let install = Uuid::now_v7();
        for _ in 0..MAX_PER_INSTALL {
            app.send(install, "android", "1.0", &[view("home")]).await;
        }
        let sender = EventSender {
            installation_id: Some(install),
            address: None,
        };
        let refused = app.service.record(&sender, "android", "1.0", &[]).await;
        assert!(matches!(refused, Err(AppError::RateLimited)));
        app.send(Uuid::now_v7(), "android", "1.0", &[view("home")])
            .await;

        let fridge = app
            .service
            .record(&EventSender::default(), "fridge", "1.0", &[view("home")])
            .await;
        assert!(fridge.is_err());
    }

    #[tokio::test]
    async fn old_days_are_deleted_but_the_longest_period_stays_whole() {
        let app = setup().await;
        app.send(Uuid::now_v7(), "android", "1.0", &[view("home")])
            .await;
        app.fakes.clock.advance(Duration::days(89));
        assert_eq!(app.service.delete_old().await.unwrap(), 0);
        assert_eq!(app.report(Period::Quarter, None).await.screen_views, 1);

        app.fakes.clock.advance(Duration::days(2));
        assert_eq!(app.service.delete_old().await.unwrap(), 2);
    }

    #[tokio::test]
    async fn the_report_needs_the_permission() {
        let app = setup().await;
        let nobody = Actor {
            permissions: crate::shared::PermissionSet::none(),
            ..app.owner.clone()
        };
        let refused = app.service.report(&nobody, Period::Week, None).await;
        assert!(matches!(refused, Err(AppError::Forbidden)));
    }
}
