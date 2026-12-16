use app_core::{
    error::AppResult,
    pagination::{Page, PageRequest},
};
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use uuid::Uuid;

use super::model::{Feedback, FeedbackFilter, FeedbackNote, FeedbackStatus};

#[async_trait]
pub trait FeedbackRepository: Send + Sync {
    async fn insert(&self, feedback: &Feedback) -> AppResult<()>;
    /// Newest first.
    async fn list(&self, filter: &FeedbackFilter, page: &PageRequest) -> AppResult<Page<Feedback>>;
    /// How many have each status; a status without any may be missing.
    async fn counts(&self) -> AppResult<Vec<(FeedbackStatus, u64)>>;
    async fn get(&self, id: Uuid) -> AppResult<Option<Feedback>>;
    /// `false` when it is gone.
    async fn set_status(
        &self,
        id: Uuid,
        status: FeedbackStatus,
        at: DateTime<Utc>,
        by: &str,
    ) -> AppResult<bool>;
    /// `false` when the feedback is gone.
    async fn add_note(&self, feedback_id: Uuid, note: &FeedbackNote) -> AppResult<bool>;
    /// Oldest first.
    async fn notes(&self, feedback_id: Uuid) -> AppResult<Vec<FeedbackNote>>;
    /// Deletes it with its notes; `false` when it was already gone.
    async fn delete(&self, id: Uuid) -> AppResult<bool>;
    /// Feedback sent by a signed-in user whose account no longer exists.
    async fn orphans(&self, limit: u32) -> AppResult<Vec<Feedback>>;
}
