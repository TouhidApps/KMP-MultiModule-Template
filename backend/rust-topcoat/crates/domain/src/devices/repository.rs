use app_core::{
    error::AppResult,
    pagination::{Page, PageRequest},
};
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use uuid::Uuid;

use super::model::{Device, DeviceCheckIn, DeviceFilter, DeviceStats};

#[async_trait]
pub trait DeviceRepository: Send + Sync {
    /// Creates or updates the device with this installation id and sets its
    /// user (or clears it). A push token moves here from any other device
    /// that had it: tokens are unique to an install.
    async fn check_in(
        &self,
        check_in: &DeviceCheckIn,
        user_id: Option<Uuid>,
        now: DateTime<Utc>,
    ) -> AppResult<Device>;
    /// Newest first, `(created_at DESC, id DESC)`.
    async fn list(&self, filter: &DeviceFilter, page: &PageRequest) -> AppResult<Page<Device>>;
    /// Sets or clears the admin's test mark; `None` when there is no such
    /// device.
    async fn set_test_marked(&self, id: Uuid, marked: bool) -> AppResult<Option<Device>>;
    /// `active_since` decides [`DeviceStats::active`].
    async fn stats(&self, active_since: DateTime<Utc>) -> AppResult<DeviceStats>;
}
