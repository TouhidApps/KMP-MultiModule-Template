use app_core::error::AppResult;
use async_trait::async_trait;
use chrono::NaiveDate;

use super::model::{WebCounts, WebKind};

/// Days are UTC.
#[async_trait]
pub trait WebAnalyticsRepository: Send + Sync {
    /// Adds the counts, all or none.
    ///
    /// Once a day has `max_names` names of one kind, only those are counted
    /// further: made-up sources must not fill the database.
    async fn save(&self, counts: &WebCounts, max_names: u32) -> AppResult<()>;

    /// All names of a kind, oldest day first. Days without any are left out.
    async fn per_day(&self, kind: WebKind, since: NaiveDate) -> AppResult<Vec<(NaiveDate, u64)>>;

    /// Most frequent first.
    async fn top(
        &self,
        kind: WebKind,
        since: NaiveDate,
        limit: u32,
    ) -> AppResult<Vec<(String, u64)>>;

    /// Deletes days before this one. Returns how many rows.
    async fn delete_before(&self, day: NaiveDate) -> AppResult<u64>;
}
