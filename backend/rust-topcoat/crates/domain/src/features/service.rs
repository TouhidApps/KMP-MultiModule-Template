use std::sync::{Arc, Mutex, PoisonError};

use app_core::{
    clock::Clock,
    error::{AppError, AppResult},
};
use chrono::{DateTime, Duration, Utc};

use super::{
    model::{FeatureCatalog, FeatureRuleInput, FeatureSnapshot, FeatureState},
    permissions::MANAGE,
    repository::FeatureRepository,
};
use crate::{
    audit::{AuditAction, AuditService},
    shared::Actor,
};

/// How long a snapshot is reused. A save refreshes this server's copy at
/// once; other servers see the change within this time.
pub const CACHE_SECONDS: i64 = 15;

pub struct FeatureSwitchService {
    repository: Arc<dyn FeatureRepository>,
    audit: Arc<AuditService>,
    catalog: Arc<FeatureCatalog>,
    clock: Arc<dyn Clock>,
    cache: Mutex<Option<(Arc<FeatureSnapshot>, DateTime<Utc>)>>,
}

impl FeatureSwitchService {
    pub fn new(
        repository: Arc<dyn FeatureRepository>,
        audit: Arc<AuditService>,
        catalog: Arc<FeatureCatalog>,
        clock: Arc<dyn Clock>,
    ) -> Self {
        Self {
            repository,
            audit,
            catalog,
            clock,
            cache: Mutex::new(None),
        }
    }

    #[must_use]
    pub fn catalog(&self) -> &FeatureCatalog {
        &self.catalog
    }

    /// Every switch's current rule. Cached for [`CACHE_SECONDS`].
    pub async fn snapshot(&self) -> AppResult<Arc<FeatureSnapshot>> {
        let now = self.clock.now();
        let cached = self
            .cache
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        if let Some((snapshot, loaded_at)) = cached
            && now - loaded_at < Duration::seconds(CACHE_SECONDS)
        {
            return Ok(snapshot);
        }
        self.reload(now).await
    }

    async fn reload(&self, now: DateTime<Utc>) -> AppResult<Arc<FeatureSnapshot>> {
        let stored = self.repository.load().await?;
        let snapshot = Arc::new(FeatureSnapshot::build(&self.catalog, &stored));
        *self.cache.lock().unwrap_or_else(PoisonError::into_inner) = Some((snapshot.clone(), now));
        Ok(snapshot)
    }

    /// Saves the rule of one switch and writes one audit entry.
    pub async fn update(
        &self,
        actor: &Actor,
        key: &str,
        input: FeatureRuleInput,
    ) -> AppResult<FeatureState> {
        actor.require(MANAGE)?;
        let def = *self.catalog.get(key).ok_or(AppError::NotFound)?;
        let rule = input.validate()?;
        let now = self.clock.now();
        self.repository
            .save(def.key, &rule, actor.admin_id, now)
            .await?;
        self.audit
            .record(
                actor,
                AuditAction::FeatureSwitchUpdated,
                Some(format!(
                    "feature:{} ({})",
                    def.key,
                    if rule.enabled { "on" } else { "off" }
                )),
            )
            .await?;
        let snapshot = self.reload(now).await?;
        snapshot
            .state(def.key)
            .cloned()
            .ok_or_else(|| AppError::internal("saved feature is missing"))
    }
}

#[cfg(test)]
mod tests {
    use app_core::pagination::PageRequest;
    use uuid::Uuid;

    use super::*;
    use crate::{
        access::BuiltinRole,
        app_status::Platform,
        audit::AuditFilter,
        auth::AdminStatus,
        features::{ClientInfo, FeatureRule},
        testing::InMemory,
        users::features::SIGN_UP,
    };

    fn input(enabled: bool) -> FeatureRuleInput {
        FeatureRuleInput {
            enabled,
            platforms: Vec::new(),
            min_build: None,
            rollout_percent: 100,
        }
    }

    #[tokio::test]
    async fn switches_use_their_default_until_changed() {
        let fakes = InMemory::new();

        let snapshot = fakes.feature_service().snapshot().await.unwrap();

        assert!(snapshot.is_on(&SIGN_UP));
        assert_eq!(
            snapshot.state(SIGN_UP.key).unwrap().rule,
            FeatureRule::default_for(&SIGN_UP)
        );
    }

    #[tokio::test]
    async fn saving_a_rule_applies_it_at_once_and_audits() {
        let fakes = InMemory::new();
        let owner = fakes
            .add_admin("owner@example.com", AdminStatus::Active)
            .await
            .actor();
        let service = fakes.feature_service();
        service.snapshot().await.unwrap();

        let saved = service
            .update(
                &owner,
                SIGN_UP.key,
                FeatureRuleInput {
                    platforms: vec![Platform::Ios],
                    min_build: Some(30),
                    ..input(true)
                },
            )
            .await
            .unwrap();

        assert_eq!(saved.rule.platforms, [Platform::Ios]);
        assert_eq!(saved.updated_at, Some(fakes.clock.now()));
        let snapshot = service.snapshot().await.unwrap();
        let ios_new = ClientInfo {
            platform: Platform::Ios,
            build: 30,
            installation_id: Some(Uuid::nil()),
        };
        let android = ClientInfo {
            platform: Platform::Android,
            ..ios_new
        };
        assert_eq!(snapshot.for_client(&ios_new), [(SIGN_UP.key, true)]);
        assert_eq!(snapshot.for_client(&android), [(SIGN_UP.key, false)]);
        let log = fakes
            .audit_service()
            .list(&AuditFilter::default(), &PageRequest::default())
            .await
            .unwrap();
        assert_eq!(log.items[0].action, AuditAction::FeatureSwitchUpdated);
        assert_eq!(
            log.items[0].target.as_deref(),
            Some("feature:users.sign_up (on)")
        );
    }

    #[tokio::test]
    async fn changing_a_switch_needs_the_permission_a_known_key_and_valid_numbers() {
        let fakes = InMemory::new();
        let viewer = fakes
            .add_admin_with_role("viewer@example.com", BuiltinRole::Viewer)
            .await
            .actor();
        let owner = fakes
            .add_admin("owner@example.com", AdminStatus::Active)
            .await
            .actor();
        let service = fakes.feature_service();

        let forbidden = service.update(&viewer, SIGN_UP.key, input(false)).await;
        let unknown = service.update(&owner, "users.nope", input(false)).await;
        let invalid = service
            .update(
                &owner,
                SIGN_UP.key,
                FeatureRuleInput {
                    rollout_percent: 150,
                    ..input(true)
                },
            )
            .await;

        assert_eq!(forbidden.unwrap_err().code(), "forbidden");
        assert_eq!(unknown.unwrap_err().code(), "not_found");
        assert_eq!(invalid.unwrap_err().code(), "validation_error");
        assert_eq!(fakes.features.load().await.unwrap(), Vec::new());
    }

    #[tokio::test]
    async fn snapshots_are_cached_for_a_few_seconds() {
        let fakes = InMemory::new();
        let service = fakes.feature_service();
        service.snapshot().await.unwrap();
        // Another server saves directly to the database.
        fakes
            .features
            .save(
                SIGN_UP.key,
                &FeatureRule {
                    enabled: false,
                    ..FeatureRule::default_for(&SIGN_UP)
                },
                Uuid::nil(),
                fakes.clock.now(),
            )
            .await
            .unwrap();

        let cached = service.snapshot().await.unwrap();
        fakes.clock.advance(Duration::seconds(CACHE_SECONDS));
        let fresh = service.snapshot().await.unwrap();

        assert!(cached.is_on(&SIGN_UP));
        assert!(!fresh.is_on(&SIGN_UP));
    }
}
