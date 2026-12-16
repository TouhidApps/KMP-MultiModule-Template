use app_core::{
    error::AppResult,
    pagination::{Page, PageRequest},
};
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use uuid::Uuid;

use super::model::{ErrorCount, ErrorFilter, ErrorGroup, ErrorReport, ErrorSample, ErrorTotals};
use crate::shared::ErrorStatus;

/// Which open errors are spiking.
#[derive(Debug, Clone, Copy)]
pub struct SpikeQuery {
    /// Only hours from here on are looked at.
    pub since: DateTime<Utc>,
    /// The usual rate is the average hour between this and `since`.
    pub usual_since: DateTime<Utc>,
    /// At least this many in one hour.
    pub threshold: u32,
    /// And at least this many times the usual rate.
    pub factor: u32,
    /// Errors alerted after this stay quiet.
    pub alerted_before: DateTime<Utc>,
    pub limit: u32,
}

#[async_trait]
pub trait AppErrorRepository: Send + Sync {
    /// Counts the report in its group's current hour and keeps it as a
    /// sample. A new error makes a group, unless there are `max_groups`
    /// already: then nothing is stored and the answer is `false`.
    ///
    /// A resolved group opens again when the error comes from a platform and
    /// version that did not have it before it was resolved. Old installs
    /// keep the bug, so their reports only count.
    async fn record(
        &self,
        report: &ErrorReport,
        at: DateTime<Utc>,
        max_groups: u32,
    ) -> AppResult<bool>;

    /// Latest seen first. `recent_since` is the start of
    /// [`ErrorGroup::recent`], here and below.
    async fn list(
        &self,
        filter: &ErrorFilter,
        page: &PageRequest,
        recent_since: DateTime<Utc>,
    ) -> AppResult<Page<ErrorGroup>>;

    async fn totals(&self, since: DateTime<Utc>) -> AppResult<ErrorTotals>;

    async fn get(&self, id: Uuid, recent_since: DateTime<Utc>) -> AppResult<Option<ErrorGroup>>;

    /// Per UTC day, platform and version.
    async fn counts(&self, id: Uuid, since: DateTime<Utc>) -> AppResult<Vec<ErrorCount>>;

    /// Newest first.
    async fn samples(&self, id: Uuid) -> AppResult<Vec<ErrorSample>>;

    /// `false` when it is gone.
    async fn set_status(
        &self,
        id: Uuid,
        status: ErrorStatus,
        at: DateTime<Utc>,
        by: &str,
    ) -> AppResult<bool>;

    async fn delete(&self, id: Uuid) -> AppResult<bool>;

    /// Each with its count in the worst hour, worst first.
    async fn spiking(&self, query: &SpikeQuery) -> AppResult<Vec<(ErrorGroup, u64)>>;

    async fn mark_alerted(&self, ids: &[Uuid], at: DateTime<Utc>) -> AppResult<()>;

    /// The most frequent since then, without the ignored ones.
    async fn top(&self, since: DateTime<Utc>, limit: u32) -> AppResult<Vec<ErrorGroup>>;

    /// Deletes counts older than this and groups not seen since.
    /// Returns how many groups.
    async fn delete_before(&self, cutoff: DateTime<Utc>) -> AppResult<u64>;
}
