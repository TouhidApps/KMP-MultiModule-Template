use std::sync::Arc;

use app_core::{clock::Clock, error::AppResult};

use super::permissions::MANAGE;
use super::{
    model::{
        AppStatus, Maintenance, MaintenanceInput, Platform, ReleasePolicy, ReleasePolicyInput,
    },
    repository::AppStatusRepository,
    rules::resolve_update,
};
use crate::{
    audit::{AuditAction, AuditService},
    shared::Actor,
};

pub struct AppStatusService {
    repository: Arc<dyn AppStatusRepository>,
    audit: Arc<AuditService>,
    clock: Arc<dyn Clock>,
}

impl AppStatusService {
    pub fn new(
        repository: Arc<dyn AppStatusRepository>,
        audit: Arc<AuditService>,
        clock: Arc<dyn Clock>,
    ) -> Self {
        Self {
            repository,
            audit,
            clock,
        }
    }

    /// The status for one install. Public: the app calls it before sign-in.
    pub async fn status_for(&self, platform: Platform, build: u32) -> AppResult<AppStatus> {
        let policy = self.repository.release_policy(platform).await?;
        let maintenance = self.repository.maintenance().await?;
        Ok(AppStatus {
            update_type: resolve_update(policy.as_ref(), build),
            policy,
            maintenance: maintenance.enabled.then_some(maintenance),
            server_time: self.clock.now(),
        })
    }

    pub async fn release_policies(&self) -> AppResult<Vec<ReleasePolicy>> {
        self.repository.release_policies().await
    }

    pub async fn maintenance(&self) -> AppResult<Maintenance> {
        self.repository.maintenance().await
    }

    pub async fn update_release_policy(
        &self,
        actor: &Actor,
        platform: Platform,
        input: ReleasePolicyInput,
    ) -> AppResult<ReleasePolicy> {
        actor.require(MANAGE)?;
        input.validate()?;
        let policy = ReleasePolicy {
            platform,
            latest_version: input.latest_version.trim().to_owned(),
            latest_build: input.latest_build,
            min_supported_build: input.min_supported_build,
            store_url: input.store_url.trim().to_owned(),
            soft_update_enabled: input.soft_update_enabled,
            remind_after_hours: input.remind_after_hours,
            message: non_empty(input.message),
            updated_at: self.clock.now(),
        };
        self.repository.save_release_policy(&policy).await?;
        self.audit
            .record(
                actor,
                AuditAction::ReleasePolicyUpdated,
                Some(format!("platform:{platform}")),
            )
            .await?;
        Ok(policy)
    }

    pub async fn update_maintenance(
        &self,
        actor: &Actor,
        input: MaintenanceInput,
    ) -> AppResult<Maintenance> {
        actor.require(MANAGE)?;
        input.validate()?;
        let current = self.repository.maintenance().await?;
        let started_at = match (current.enabled, input.enabled) {
            (false, true) => Some(self.clock.now()),
            (true, true) => current.started_at,
            (_, false) => None,
        };
        let maintenance = Maintenance {
            enabled: input.enabled,
            message: non_empty(input.message),
            started_at,
        };
        self.repository.save_maintenance(&maintenance).await?;
        self.audit
            .record(actor, AuditAction::MaintenanceUpdated, None)
            .await?;
        Ok(maintenance)
    }
}

fn non_empty(text: Option<String>) -> Option<String> {
    text.map(|value| value.trim().to_owned())
        .filter(|value| !value.is_empty())
}

#[cfg(test)]
mod tests {
    use chrono::Duration;
    use uuid::Uuid;

    use super::*;
    use crate::{app_status::UpdateType, shared::PermissionSet, testing::InMemory};

    fn admin() -> Actor {
        Actor {
            admin_id: Uuid::now_v7(),
            email: "owner@example.com".into(),
            role_name: "Owner".into(),
            permissions: PermissionSet::All,
        }
    }

    fn input() -> ReleasePolicyInput {
        ReleasePolicyInput {
            latest_version: " 1.2.0 ".into(),
            latest_build: 15,
            min_supported_build: 10,
            store_url: "https://example.com/app".into(),
            soft_update_enabled: true,
            remind_after_hours: 24,
            message: Some("   ".into()),
        }
    }

    #[tokio::test]
    async fn no_policy_and_no_maintenance_by_default() {
        let fakes = InMemory::new();
        let status = fakes
            .app_status_service()
            .status_for(Platform::Ios, 1)
            .await
            .unwrap();

        assert_eq!(status.update_type, UpdateType::None);
        assert_eq!(status.policy, None);
        assert_eq!(status.maintenance, None);
    }

    #[tokio::test]
    async fn saved_policy_drives_the_update_type_per_platform() {
        let fakes = InMemory::new();
        let service = fakes.app_status_service();
        let saved = service
            .update_release_policy(&admin(), Platform::Android, input())
            .await
            .unwrap();

        assert_eq!(saved.latest_version, "1.2.0");
        assert_eq!(saved.message, None);
        let android = service.status_for(Platform::Android, 9).await.unwrap();
        let ios = service.status_for(Platform::Ios, 9).await.unwrap();
        assert_eq!(android.update_type, UpdateType::Force);
        assert_eq!(ios.update_type, UpdateType::None);
    }

    #[tokio::test]
    async fn maintenance_keeps_its_start_time_until_switched_off() {
        let fakes = InMemory::new();
        let service = fakes.app_status_service();
        let on = MaintenanceInput {
            enabled: true,
            message: Some("Upgrading the database".into()),
        };

        let first = service
            .update_maintenance(&admin(), on.clone())
            .await
            .unwrap();
        fakes.clock.advance(Duration::minutes(5));
        let second = service.update_maintenance(&admin(), on).await.unwrap();
        assert_eq!(first.started_at, second.started_at);

        let status = service.status_for(Platform::Web, 1).await.unwrap();
        assert!(status.maintenance.is_some());

        let off = MaintenanceInput {
            enabled: false,
            message: None,
        };
        let stopped = service.update_maintenance(&admin(), off).await.unwrap();
        assert_eq!(stopped.started_at, None);
    }

    #[tokio::test]
    async fn viewers_cannot_change_app_status() {
        let fakes = InMemory::new();
        let viewer = Actor {
            permissions: PermissionSet::from_keys(["app_status.view"]),
            ..admin()
        };
        let error = fakes
            .app_status_service()
            .update_release_policy(&viewer, Platform::Android, input())
            .await
            .unwrap_err();
        assert_eq!(error.code(), "forbidden");
    }
}
