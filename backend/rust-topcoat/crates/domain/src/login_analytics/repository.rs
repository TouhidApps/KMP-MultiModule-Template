use app_core::{
    error::AppResult,
    pagination::{Page, PageRequest},
};
use async_trait::async_trait;
use chrono::{DateTime, NaiveDate, Utc};

use super::model::{Attempt, AttemptFilter, AttemptTally, Audience, Funnel};
use crate::shared::Email;

#[async_trait]
pub trait LoginAnalyticsRepository: Send + Sync {
    /// Stores a try. For the app, `email` finds the user it belongs to; the
    /// address itself is not stored. `attempt.user_id` is ignored.
    async fn insert(&self, attempt: &Attempt, email: Option<&Email>) -> AppResult<()>;

    /// Latest first.
    async fn list(&self, filter: &AttemptFilter, page: &PageRequest) -> AppResult<Page<Attempt>>;

    /// Finished sign-ins per UTC day; days without any are left out.
    async fn sign_ins_per_day(
        &self,
        audience: Audience,
        since: DateTime<Utc>,
    ) -> AppResult<Vec<(NaiveDate, u64)>>;

    /// Counts per method, outcome and device.
    async fn tallies(
        &self,
        audience: Audience,
        since: DateTime<Utc>,
    ) -> AppResult<Vec<AttemptTally>>;

    /// The addresses with the most failed tries, most first.
    async fn failing_addresses(
        &self,
        audience: Audience,
        since: DateTime<Utc>,
        limit: u32,
    ) -> AppResult<Vec<(String, u64)>>;

    /// See [`Funnel`].
    async fn funnel(&self, since: DateTime<Utc>) -> AppResult<Funnel>;

    /// Deletes the app's tries with this email fingerprint.
    async fn delete_app_email(&self, fingerprint: &[u8; 32]) -> AppResult<()>;

    async fn delete_before(&self, cutoff: DateTime<Utc>) -> AppResult<u64>;
}
