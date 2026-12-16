use std::{
    collections::BTreeMap,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
};

use app_core::{clock::Clock, error::AppResult};
use chrono::{Days, NaiveDate};

use super::{
    model::{Client, PageView, WebCounts, WebKind},
    permissions::VIEW,
    repository::WebAnalyticsRepository,
    settings::{COLLECTING, KEEP_DAYS},
};
use crate::{
    app_status::Platform,
    settings::SettingsService,
    shared::{Actor, Period},
};

/// Different names per day and kind.
const MAX_NAMES: u32 = 2_000;
/// Rows in each list of the report.
const TOP: u32 = 10;

/// Everything the admin page shows, for one period unless noted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WebReport {
    pub visits_today: u64,
    pub visits: u64,
    pub views: u64,
    pub clicks: u64,
    /// Visits, oldest first, days without any too.
    pub days: Vec<(NaiveDate, u64)>,
    /// By views.
    pub pages: Vec<(String, u64)>,
    /// The pages visits start on.
    pub entries: Vec<(String, u64)>,
    pub sources: Vec<(String, u64)>,
    pub campaigns: Vec<(String, u64)>,
    /// Clicks per platform.
    pub stores: Vec<(String, u64)>,
}

pub struct WebAnalyticsService {
    waiting: Mutex<WebCounts>,
    repository: Arc<dyn WebAnalyticsRepository>,
    settings: Arc<SettingsService>,
    clock: Arc<dyn Clock>,
}

impl WebAnalyticsService {
    #[must_use]
    pub fn new(
        repository: Arc<dyn WebAnalyticsRepository>,
        settings: Arc<SettingsService>,
        clock: Arc<dyn Clock>,
    ) -> Self {
        Self {
            waiting: Mutex::default(),
            repository,
            settings,
            clock,
        }
    }

    /// Counts a page that was sent. Never waits and never fails.
    pub fn page_viewed(&self, client: &Client<'_>, view: &PageView<'_>) {
        if !client.counts() {
            return;
        }
        let today = self.today();
        let mut waiting = self.lock();
        for (kind, name) in view.counted() {
            waiting.add(today, kind, name, 1);
        }
    }

    /// Counts a click on a store button. Never waits and never fails.
    pub fn store_clicked(&self, client: &Client<'_>, platform: Platform) {
        if client.counts() {
            let (today, name) = (self.today(), platform.as_str().to_owned());
            self.lock().add(today, WebKind::StoreClick, name, 1);
        }
    }

    /// Saves what was counted since the last time, or drops it while
    /// collecting is off. When that fails it waits for the next try.
    pub async fn save_counted(&self) -> AppResult<()> {
        let counts = std::mem::take(&mut *self.lock());
        if counts.0.is_empty() {
            return Ok(());
        }
        let saved = self.save(&counts).await;
        if saved.is_err() {
            let mut waiting = self.lock();
            for ((day, kind, name), count) in counts.0 {
                waiting.add(day, kind, name, count);
            }
        }
        saved
    }

    async fn save(&self, counts: &WebCounts) -> AppResult<()> {
        if self.settings.snapshot().await?.bool(&COLLECTING) {
            self.repository.save(counts, MAX_NAMES).await?;
        }
        Ok(())
    }

    fn lock(&self) -> MutexGuard<'_, WebCounts> {
        self.waiting.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn today(&self) -> NaiveDate {
        self.clock.now().date_naive()
    }

    pub async fn report(&self, actor: &Actor, period: Period) -> AppResult<WebReport> {
        actor.require(VIEW)?;
        let today = self.today();
        let since = period.first_day(today);
        let mut days: BTreeMap<NaiveDate, u64> = since
            .iter_days()
            .take_while(|day| *day <= today)
            .map(|day| (day, 0))
            .collect();
        days.extend(self.repository.per_day(WebKind::Visit, since).await?);
        let top = |kind| self.repository.top(kind, since, TOP);
        let stores = top(WebKind::StoreClick).await?;
        Ok(WebReport {
            visits_today: days.get(&today).copied().unwrap_or(0),
            visits: days.values().sum(),
            views: self
                .repository
                .per_day(WebKind::View, since)
                .await?
                .iter()
                .map(|(_, views)| views)
                .sum(),
            clicks: stores.iter().map(|(_, clicks)| clicks).sum(),
            days: days.into_iter().collect(),
            pages: top(WebKind::View).await?,
            entries: top(WebKind::Visit).await?,
            sources: top(WebKind::Source).await?,
            campaigns: top(WebKind::Campaign).await?,
            stores,
        })
    }

    /// Deletes what is older than the "Keep website counts for" setting.
    pub async fn delete_old(&self) -> AppResult<u64> {
        let keep = self.settings.snapshot().await?.int(&KEEP_DAYS);
        self.repository
            .delete_before(self.today() - Days::new(keep.unsigned_abs()))
            .await
    }
}

#[cfg(test)]
mod tests {
    use app_core::error::AppError;
    use chrono::Duration;

    use super::*;
    use crate::{access::BuiltinRole, shared::PermissionSet, testing::InMemory};

    const BROWSER: Client<'static> = Client {
        user_agent: Some("Mozilla/5.0"),
        opted_out: false,
    };

    struct Setup {
        fakes: InMemory,
        settings: Arc<SettingsService>,
        service: WebAnalyticsService,
        owner: Actor,
    }

    async fn setup() -> Setup {
        let fakes = InMemory::new();
        let settings = Arc::new(fakes.settings_service());
        let service = fakes.web_analytics_service(settings.clone());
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
        fn view(&self, path: &str, referrer: Option<&str>) {
            let view = PageView {
                path,
                referrer,
                own_hosts: vec!["kmp.bd"],
                ..PageView::default()
            };
            self.service.page_viewed(&BROWSER, &view);
        }

        async fn report(&self, period: Period) -> WebReport {
            self.service.save_counted().await.unwrap();
            self.service.report(&self.owner, period).await.unwrap()
        }
    }

    #[tokio::test]
    async fn the_report_adds_up_the_period() {
        let app = setup().await;
        app.view("/", None);
        app.fakes.clock.advance(Duration::days(8));
        app.view("/", Some("https://google.com/"));
        app.view("/faq", Some("https://kmp.bd/"));
        app.service.store_clicked(&BROWSER, Platform::Android);
        app.service.store_clicked(&Client::default(), Platform::Ios);

        let week = app.report(Period::Week).await;
        assert_eq!((week.visits_today, week.visits, week.views), (1, 1, 2));
        assert_eq!(week.sources, [("google.com".to_owned(), 1)]);
        assert_eq!(week.entries, [("/".to_owned(), 1)]);
        assert_eq!(week.stores, [("android".to_owned(), 1)]);
        assert_eq!((week.days.len(), week.clicks), (7, 1));

        let month = app.report(Period::Month).await;
        assert_eq!((month.visits, month.views), (2, 3));
        assert_eq!(month.pages[0], ("/".to_owned(), 2));
    }

    #[tokio::test]
    async fn counts_wait_while_the_database_is_away() {
        let app = setup().await;
        app.view("/", None);
        app.fakes.web_analytics.go_away(true);
        assert!(app.service.save_counted().await.is_err());
        app.view("/", None);
        app.fakes.web_analytics.go_away(false);

        assert_eq!(app.report(Period::Week).await.views, 2);
    }

    #[tokio::test]
    async fn nothing_is_stored_while_collecting_is_off() {
        let app = setup().await;
        app.view("/", None);
        let off = [("web_analytics.keep_days".to_owned(), "90".to_owned())];
        app.settings
            .update(&app.owner, "web_analytics", &off)
            .await
            .unwrap();

        assert_eq!(app.report(Period::Week).await.views, 0);
    }

    #[tokio::test]
    async fn old_days_are_deleted() {
        let app = setup().await;
        app.view("/", None);
        app.service.save_counted().await.unwrap();
        app.fakes.clock.advance(Duration::days(365));
        assert_eq!(app.service.delete_old().await.unwrap(), 0);
        app.fakes.clock.advance(Duration::days(1));
        // The view, the visit and its source.
        assert_eq!(app.service.delete_old().await.unwrap(), 3);
    }

    #[tokio::test]
    async fn the_report_needs_the_permission() {
        let app = setup().await;
        let nobody = Actor {
            permissions: PermissionSet::none(),
            ..app.owner.clone()
        };
        let refused = app.service.report(&nobody, Period::Week).await;
        assert!(matches!(refused, Err(AppError::Forbidden)));
    }
}
