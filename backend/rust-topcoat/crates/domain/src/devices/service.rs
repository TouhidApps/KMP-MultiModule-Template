use std::sync::Arc;

use app_core::{
    clock::Clock,
    error::{AppError, AppResult},
    pagination::{Page, PageRequest},
};
use chrono::Duration;
use uuid::Uuid;

use super::{
    model::{Device, DeviceCheckIn, DeviceFilter, DeviceStats},
    permissions::MANAGE,
    repository::DeviceRepository,
};
use crate::{
    audit::{AuditAction, AuditService},
    shared::Actor,
};

/// A device counts as active when seen within this many days.
pub const ACTIVE_DAYS: i64 = 30;

pub struct DevicesService {
    devices: Arc<dyn DeviceRepository>,
    audit: Arc<AuditService>,
    clock: Arc<dyn Clock>,
}

impl DevicesService {
    pub fn new(
        devices: Arc<dyn DeviceRepository>,
        audit: Arc<AuditService>,
        clock: Arc<dyn Clock>,
    ) -> Self {
        Self {
            devices,
            audit,
            clock,
        }
    }

    /// Marks a device as a test device, or clears the mark. A test build
    /// stays a test device whatever the mark says.
    pub async fn set_test_marked(
        &self,
        actor: &Actor,
        id: Uuid,
        marked: bool,
    ) -> AppResult<Device> {
        actor.require(MANAGE)?;
        let device = self
            .devices
            .set_test_marked(id, marked)
            .await?
            .ok_or(AppError::NotFound)?;
        let action = if marked {
            AuditAction::DeviceTestMarked
        } else {
            AuditAction::DeviceTestUnmarked
        };
        let target = format!(
            "device:\"{}\" ({})",
            device.model.as_deref().unwrap_or("Unknown model"),
            device.summary()
        );
        self.audit.record(actor, action, Some(target)).await?;
        Ok(device)
    }

    /// Records a check-in from the app. `user_id` is the signed-in user, from
    /// the request's access token; `None` signs the device out.
    pub async fn check_in(
        &self,
        check_in: DeviceCheckIn,
        user_id: Option<Uuid>,
    ) -> AppResult<Device> {
        let check_in = check_in.validate()?;
        self.devices
            .check_in(&check_in, user_id, self.clock.now())
            .await
    }

    pub async fn list(&self, filter: &DeviceFilter, page: &PageRequest) -> AppResult<Page<Device>> {
        self.devices.list(filter, page).await
    }

    pub async fn for_user(&self, user_id: Uuid) -> AppResult<Vec<Device>> {
        let filter = DeviceFilter {
            user_id: Some(user_id),
            ..DeviceFilter::default()
        };
        Ok(self
            .devices
            .list(&filter, &PageRequest::first(50))
            .await?
            .items)
    }

    pub async fn stats(&self) -> AppResult<DeviceStats> {
        self.devices
            .stats(self.clock.now() - Duration::days(ACTIVE_DAYS))
            .await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{app_status::Platform, testing::InMemory};

    fn check_in(installation: Uuid, token: Option<&str>) -> DeviceCheckIn {
        DeviceCheckIn {
            installation_id: installation,
            platform: Platform::Android,
            app_version: " 1.2.0 ".into(),
            build: 12,
            os_version: Some("15".into()),
            model: Some("Pixel 9".into()),
            locale: Some("bn-BD".into()),
            push_token: token.map(str::to_owned),
            test_build: false,
        }
    }

    #[tokio::test]
    async fn a_check_in_creates_then_updates_one_device() {
        let fakes = InMemory::new();
        let service = fakes.devices_service();
        let installation = Uuid::now_v7();
        let user = fakes.add_user("ada@example.com", None);

        let first = service
            .check_in(check_in(installation, None), None)
            .await
            .unwrap();
        fakes.clock.advance(Duration::hours(2));
        let second = service
            .check_in(check_in(installation, Some("fcm-1")), Some(user.id))
            .await
            .unwrap();
        let signed_out = service
            .check_in(check_in(installation, Some("fcm-1")), None)
            .await
            .unwrap();

        assert_eq!(first.id, second.id, "same install, same device");
        assert_eq!(first.app_version, "1.2.0");
        assert_eq!(second.user_id, Some(user.id));
        assert_eq!(second.user_email.as_deref(), Some("ada@example.com"));
        assert_eq!(second.push_token.as_deref(), Some("fcm-1"));
        assert_eq!(second.last_seen_at - first.last_seen_at, Duration::hours(2));
        assert_eq!(second.created_at, first.created_at);
        assert_eq!(signed_out.user_id, None);
        assert_eq!(service.stats().await.unwrap().total, 1);
    }

    #[tokio::test]
    async fn a_push_token_belongs_to_one_install() {
        let fakes = InMemory::new();
        let service = fakes.devices_service();
        let old = Uuid::now_v7();
        let new = Uuid::now_v7();

        service
            .check_in(check_in(old, Some("fcm-1")), None)
            .await
            .unwrap();
        service
            .check_in(check_in(new, Some("fcm-1")), None)
            .await
            .unwrap();
        let page = service
            .list(&DeviceFilter::default(), &PageRequest::first(10))
            .await
            .unwrap();
        let stats = service.stats().await.unwrap();

        let tokens: Vec<_> = page
            .items
            .iter()
            .map(|device| (device.installation_id, device.push_token.clone()))
            .collect();
        assert!(tokens.contains(&(new, Some("fcm-1".into()))));
        assert!(tokens.contains(&(old, None)));
        assert_eq!(stats.with_push, 1);
        assert_eq!(stats.by_platform, vec![(Platform::Android, 2)]);
    }

    #[tokio::test]
    async fn check_ins_are_validated() {
        let fakes = InMemory::new();
        let service = fakes.devices_service();
        let mut bad = check_in(Uuid::now_v7(), None);
        bad.app_version = " ".into();
        bad.locale = Some("bn BD<script>".into());

        let error = service.check_in(bad, None).await.unwrap_err();

        let app_core::error::AppError::Validation(fields) = error else {
            panic!("expected a validation error");
        };
        assert!(fields.contains_key("appVersion"));
        assert!(fields.contains_key("locale"));
    }

    #[tokio::test]
    async fn devices_are_found_by_user_and_search() {
        let fakes = InMemory::new();
        let service = fakes.devices_service();
        let ada = fakes.add_user("ada@example.com", None);
        service
            .check_in(check_in(Uuid::now_v7(), None), Some(ada.id))
            .await
            .unwrap();
        let mut iphone = check_in(Uuid::now_v7(), None);
        iphone.platform = Platform::Ios;
        iphone.model = Some("iPhone 17".into());
        service.check_in(iphone, None).await.unwrap();

        let ada_devices = service.for_user(ada.id).await.unwrap();
        let search = service
            .list(
                &DeviceFilter::new(Some("iphone"), None),
                &PageRequest::first(10),
            )
            .await
            .unwrap();
        let ios = service
            .list(
                &DeviceFilter::new(None, Some(Platform::Ios)),
                &PageRequest::first(10),
            )
            .await
            .unwrap();

        assert_eq!(ada_devices.len(), 1);
        assert_eq!(search.items.len(), 1);
        assert_eq!(ios.items[0].model.as_deref(), Some("iPhone 17"));
    }

    #[tokio::test]
    async fn test_builds_and_marked_phones_are_test_devices() {
        let fakes = InMemory::new();
        let service = fakes.devices_service();
        let owner = fakes
            .add_admin("owner@example.com", crate::auth::AdminStatus::Active)
            .await
            .actor();
        let viewer = fakes
            .add_admin_with_role("viewer@example.com", crate::access::BuiltinRole::Viewer)
            .await
            .actor();
        let uat = service
            .check_in(
                DeviceCheckIn {
                    test_build: true,
                    ..check_in(Uuid::now_v7(), None)
                },
                None,
            )
            .await
            .unwrap();
        let qa_phone = service
            .check_in(check_in(Uuid::now_v7(), None), None)
            .await
            .unwrap();
        service
            .check_in(check_in(Uuid::now_v7(), None), None)
            .await
            .unwrap();

        let refused = service.set_test_marked(&viewer, qa_phone.id, true).await;
        let marked = service
            .set_test_marked(&owner, qa_phone.id, true)
            .await
            .unwrap();
        // A later check-in keeps the admin's mark.
        let again = service
            .check_in(check_in(qa_phone.installation_id, None), None)
            .await
            .unwrap();
        let tests = service
            .list(
                &DeviceFilter {
                    test_only: true,
                    ..DeviceFilter::default()
                },
                &PageRequest::first(10),
            )
            .await
            .unwrap();
        let missing = service.set_test_marked(&owner, Uuid::now_v7(), true).await;

        assert!(uat.is_test());
        assert!(matches!(refused, Err(app_core::error::AppError::Forbidden)));
        assert!(marked.is_test() && !marked.test_build);
        assert!(again.test_marked, "{again:?}");
        assert_eq!(tests.items.len(), 2);
        assert_eq!(service.stats().await.unwrap().test, 2);
        assert!(matches!(missing, Err(app_core::error::AppError::NotFound)));
    }
}
