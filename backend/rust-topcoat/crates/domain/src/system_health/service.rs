use std::sync::Arc;

use app_core::{clock::Clock, error::AppResult};

use super::{
    model::{CheckedServices, ServerInfo, SystemReport},
    permissions::VIEW,
    repository::{ServiceChecks, SystemHealthRepository},
};
use crate::shared::Actor;

pub struct SystemHealthService {
    server: ServerInfo,
    repository: Arc<dyn SystemHealthRepository>,
    checks: Arc<dyn ServiceChecks>,
    clock: Arc<dyn Clock>,
}

impl SystemHealthService {
    #[must_use]
    pub fn new(
        server: ServerInfo,
        repository: Arc<dyn SystemHealthRepository>,
        checks: Arc<dyn ServiceChecks>,
        clock: Arc<dyn Clock>,
    ) -> Self {
        Self {
            server,
            repository,
            checks,
            clock,
        }
    }

    /// The server, the database and the jobs: fast.
    pub async fn report(&self, actor: &Actor) -> AppResult<SystemReport> {
        actor.require(VIEW)?;
        let checked_at = self.clock.now();
        Ok(SystemReport {
            checked_at,
            server: self.server,
            database: self.repository.database().await?,
            queue: self.repository.queue(checked_at).await?,
            backups: self.repository.backups().await?,
        })
    }

    /// Email, push and files. May take seconds.
    pub async fn services(&self, actor: &Actor) -> AppResult<CheckedServices> {
        actor.require(VIEW)?;
        Ok(self.checks.results().await)
    }
}

#[cfg(test)]
mod tests {
    use app_core::error::AppError;

    use super::*;
    use crate::{
        access::BuiltinRole,
        shared::{PermissionSet, ServiceState},
        testing::InMemory,
    };

    #[tokio::test]
    async fn viewers_see_the_report_and_the_services() {
        let fakes = InMemory::new();
        let service = fakes.system_health_service();
        let viewer = fakes
            .add_admin_with_role("viewer@example.com", BuiltinRole::Viewer)
            .await
            .actor();

        let report = service.report(&viewer).await.unwrap();
        assert_eq!(report.database.tables[0].name, "audit_logs");
        let checked = service.services(&viewer).await.unwrap();
        assert_eq!(checked.services[0].name, "Email");
        assert!(matches!(
            checked.services[0].state,
            ServiceState::Working(_)
        ));
    }

    #[tokio::test]
    async fn the_permission_is_needed() {
        let fakes = InMemory::new();
        let service = fakes.system_health_service();
        let admin = fakes
            .add_admin_with_role("viewer@example.com", BuiltinRole::Viewer)
            .await;
        let nobody = Actor {
            permissions: PermissionSet::from_keys(["users.view"]),
            ..admin.actor()
        };
        let report = service.report(&nobody).await;
        assert!(matches!(report, Err(AppError::Forbidden)));
        let services = service.services(&nobody).await;
        assert!(matches!(services, Err(AppError::Forbidden)));
    }
}
