use app_core::error::AppResult;
use async_trait::async_trait;
use chrono::NaiveDate;

use super::model::{EventBatch, EventCount, EventKind, VersionCount};
use crate::app_status::Platform;

/// Days are UTC. `platform: None` means all of them.
#[async_trait]
pub trait AppAnalyticsRepository: Send + Sync {
    /// Adds the batch to the day and marks its install as active.
    ///
    /// Once the day has `max_names` different things, only those are counted
    /// further: made-up names must not fill the database.
    async fn record(&self, batch: &EventBatch, day: NaiveDate, max_names: u32) -> AppResult<()>;

    /// Different installs since that day.
    async fn active(&self, since: NaiveDate, platform: Option<Platform>) -> AppResult<u64>;

    /// Different installs on each day, oldest first. Days without any are
    /// left out.
    async fn active_per_day(
        &self,
        since: NaiveDate,
        platform: Option<Platform>,
    ) -> AppResult<Vec<(NaiveDate, u64)>>;

    /// Each install once, with what it ran last. Most installs first.
    async fn versions(
        &self,
        since: NaiveDate,
        platform: Option<Platform>,
    ) -> AppResult<Vec<VersionCount>>;

    /// All events of this kind.
    async fn total(
        &self,
        kind: EventKind,
        since: NaiveDate,
        platform: Option<Platform>,
    ) -> AppResult<u64>;

    /// Most frequent first.
    async fn top(
        &self,
        kind: EventKind,
        since: NaiveDate,
        platform: Option<Platform>,
        limit: u32,
    ) -> AppResult<Vec<EventCount>>;

    /// Deletes days before this one. Returns how many rows.
    async fn delete_before(&self, day: NaiveDate) -> AppResult<u64>;
}
