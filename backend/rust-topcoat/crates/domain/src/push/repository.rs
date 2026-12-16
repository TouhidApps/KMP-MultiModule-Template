use app_core::{
    error::AppResult,
    pagination::{Page, PageRequest},
};
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use uuid::Uuid;

use super::inbox::{InboxItem, InboxReader};
use super::model::{
    Audience, AudienceUser, OutgoingPush, Push, PushEvent, PushFilter, PushStatus, Recipient,
    SendResult, SenderMode, TestDeviceCounts,
};
use crate::app_status::Platform;

/// Pushes, their recipients and events. Stats are counted from the
/// recipients whenever a push is read.
#[async_trait]
pub trait PushRepository: Send + Sync {
    /// Newest first, `(created_at DESC, id DESC)`.
    async fn list(&self, filter: &PushFilter, page: &PageRequest) -> AppResult<Page<Push>>;
    async fn get(&self, id: Uuid) -> AppResult<Option<Push>>;
    async fn insert(&self, push: &Push) -> AppResult<()>;
    /// Saves `push` over the row at `push.revision - 1`; `false` when the
    /// row moved on (another save, or the push started sending).
    async fn update(&self, push: &Push) -> AppResult<bool>;
    /// Drafts only; `false` otherwise.
    async fn delete_draft(&self, id: Uuid) -> AppResult<bool>;
    /// Moves the push from one of `from` to `to`, setting the given times;
    /// `false` when it was in none of `from`.
    async fn set_status(
        &self,
        id: Uuid,
        from: &[PushStatus],
        to: PushStatus,
        at: DateTime<Utc>,
    ) -> AppResult<bool>;
    async fn set_error(&self, id: Uuid, error: Option<&str>) -> AppResult<()>;

    /// The app user with this email, for an audience or a test send.
    async fn find_user(&self, email: &str) -> AppResult<Option<AudienceUser>>;
    /// Devices in the audience now (for the form's estimate).
    async fn count_audience(&self, audience: &Audience) -> AppResult<u64>;
    /// Chooses the recipients once: the devices in the audience with a push
    /// token. Later calls change nothing. Returns how many were chosen.
    async fn choose_recipients(&self, push: &Push, now: DateTime<Utc>) -> AppResult<u64>;
    /// Recipients not tried yet, oldest first.
    async fn pending_recipients(&self, push_id: Uuid, limit: u32) -> AppResult<Vec<Recipient>>;
    /// Records what FCM said. An invalid token is also removed from its
    /// device (if the device still has it).
    async fn record_results(
        &self,
        results: &[(Recipient, SendResult)],
        now: DateTime<Utc>,
    ) -> AppResult<()>;
    /// A user's devices that can get a push (for a test send).
    async fn devices_of(&self, user_id: Uuid, limit: usize) -> AppResult<Vec<Recipient>>;
    /// Test devices with a push token on Android and/or iOS, most recently
    /// seen first.
    async fn test_devices(
        &self,
        platform: Option<Platform>,
        limit: usize,
    ) -> AppResult<Vec<Recipient>>;
    async fn test_device_counts(&self) -> AppResult<TestDeviceCounts>;
    /// Records an app event for the push's recipient on this install; the
    /// first one of each kind counts. `false` when the install was not sent
    /// this push.
    async fn record_event(&self, installation_id: Uuid, event: &PushEvent) -> AppResult<bool>;
    /// Pushes FCM accepted for the reader's devices (see [`InboxReader`]),
    /// one item per push, newest first.
    async fn inbox(&self, reader: &InboxReader, limit: usize) -> AppResult<Vec<InboxItem>>;
    /// Marks the reader's notifications read: these, or all with `None`.
    /// Keeps earlier read times.
    async fn mark_read(
        &self,
        reader: &InboxReader,
        push_ids: Option<&[Uuid]>,
        at: DateTime<Utc>,
    ) -> AppResult<()>;
}

/// Delivers one message (FCM in production).
#[async_trait]
pub trait PushSender: crate::shared::ServiceCheck {
    fn mode(&self) -> SenderMode;
    async fn send(&self, message: &OutgoingPush) -> SendResult;
}
