use app_core::{
    error::AppResult,
    pagination::{Page, PageRequest},
};
use async_trait::async_trait;
use chrono::{DateTime, NaiveDate, Utc};
use uuid::Uuid;

use super::model::{
    ServerErrorFilter, ServerErrorGroup, ServerErrorReport, ServerErrorSample, ServerErrorTotals,
};
use crate::shared::ErrorStatus;

#[async_trait]
pub trait ServerErrorRepository: Send + Sync {
    /// Adds reports of one error (the same fingerprint, oldest first, never
    /// empty) to its group: all are counted, the newest kept as samples. A new error makes a
    /// group, unless there are `max_groups` already: then nothing is stored
    /// and the answer is `false`.
    ///
    /// A resolved group opens again when one of the reports happened after it
    /// was resolved.
    async fn record(&self, reports: &[ServerErrorReport], max_groups: u32) -> AppResult<bool>;

    /// Latest seen first. `recent_since` is the start of
    /// [`ServerErrorGroup::recent`], here and below.
    async fn list(
        &self,
        filter: &ServerErrorFilter,
        page: &PageRequest,
        recent_since: DateTime<Utc>,
    ) -> AppResult<Page<ServerErrorGroup>>;

    async fn totals(&self, since: DateTime<Utc>) -> AppResult<ServerErrorTotals>;

    async fn get(
        &self,
        id: Uuid,
        recent_since: DateTime<Utc>,
    ) -> AppResult<Option<ServerErrorGroup>>;

    /// Per UTC day, oldest first, only days with errors.
    async fn days(&self, id: Uuid, since: DateTime<Utc>) -> AppResult<Vec<(NaiveDate, u64)>>;

    /// Newest first.
    async fn samples(&self, id: Uuid) -> AppResult<Vec<ServerErrorSample>>;

    /// `false` when it is gone.
    async fn set_status(
        &self,
        id: Uuid,
        status: ErrorStatus,
        at: DateTime<Utc>,
        by: &str,
    ) -> AppResult<bool>;

    async fn delete(&self, id: Uuid) -> AppResult<bool>;

    /// Deletes counts older than this and groups not seen since.
    /// Returns how many groups.
    async fn delete_before(&self, cutoff: DateTime<Utc>) -> AppResult<u64>;
}
