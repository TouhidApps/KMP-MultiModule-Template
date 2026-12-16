use app_core::{
    error::AppResult,
    pagination::{Page, PageRequest},
};
use async_trait::async_trait;
use chrono::{DateTime, Utc};

use super::model::{CallBatch, CallFilter, CallStats, OutgoingCall};

#[async_trait]
pub trait OutgoingCallRepository: Send + Sync {
    /// Adds the counts to those of the same hour and stores the calls: all
    /// of it, or nothing when it fails.
    async fn save(&self, batch: &CallBatch) -> AppResult<()>;

    /// Latest first.
    async fn list(&self, filter: &CallFilter, page: &PageRequest) -> AppResult<Page<OutgoingCall>>;

    /// Per operation, only those that were called.
    async fn stats(&self, since: DateTime<Utc>) -> AppResult<Vec<CallStats>>;

    /// Deletes older calls and counts. Returns how many calls.
    async fn delete_before(&self, cutoff: DateTime<Utc>) -> AppResult<u64>;
}
