use app_core::{
    error::AppResult,
    pagination::{Page, PageRequest},
};
use async_trait::async_trait;
use chrono::{DateTime, NaiveDate, Utc};

use super::model::{BlockedCall, CallCounts, CallTally, Caller, CallerKind};

#[async_trait]
pub trait RateLimitRepository: Send + Sync {
    /// Adds to the counts of the same hour: all of it, or nothing when it
    /// fails.
    async fn save(&self, counts: &CallCounts) -> AppResult<()>;

    /// Per UTC day, only days with calls, oldest first.
    async fn days(&self, since: DateTime<Utc>) -> AppResult<Vec<(NaiveDate, CallTally)>>;

    /// Most calls first.
    async fn top_callers(
        &self,
        kind: CallerKind,
        since: DateTime<Utc>,
        limit: u32,
    ) -> AppResult<Vec<(Caller, CallTally)>>;

    /// Refused calls, latest first. `None`: of every kind of caller.
    async fn blocked(
        &self,
        kind: Option<CallerKind>,
        page: &PageRequest,
    ) -> AppResult<Page<BlockedCall>>;

    async fn forget(&self, caller: &Caller) -> AppResult<()>;

    /// Returns how many rows of callers were deleted.
    async fn delete_before(&self, cutoff: DateTime<Utc>) -> AppResult<u64>;
}
