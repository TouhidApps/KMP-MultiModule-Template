use std::sync::{Arc, Mutex, PoisonError};

use app_core::{
    clock::Clock,
    error::{AppError, AppResult, FieldErrors},
    locale::{Locales, Localized},
};
use chrono::{DateTime, Duration, Utc};

use super::{
    model::{SettingKind, SettingsCatalog, SettingsSnapshot},
    permissions::MANAGE,
    repository::SettingsRepository,
};
use crate::{
    audit::{AuditAction, AuditService},
    shared::Actor,
};

/// How long a snapshot is reused. A save refreshes this server's copy at
/// once; other servers see the change within this time.
pub const CACHE_SECONDS: i64 = 15;

pub struct SettingsService {
    repository: Arc<dyn SettingsRepository>,
    audit: Arc<AuditService>,
    catalog: Arc<SettingsCatalog>,
    clock: Arc<dyn Clock>,
    locales: Locales,
    cache: Mutex<Option<(Arc<SettingsSnapshot>, DateTime<Utc>)>>,
}

impl SettingsService {
    pub fn new(
        repository: Arc<dyn SettingsRepository>,
        audit: Arc<AuditService>,
        catalog: Arc<SettingsCatalog>,
        clock: Arc<dyn Clock>,
        locales: Locales,
    ) -> Self {
        Self {
            repository,
            audit,
            catalog,
            clock,
            locales,
            cache: Mutex::new(None),
        }
    }

    #[must_use]
    pub fn catalog(&self) -> &SettingsCatalog {
        &self.catalog
    }

    /// The languages translated settings are edited in.
    #[must_use]
    pub fn locales(&self) -> &Locales {
        &self.locales
    }

    /// Every setting's current value. Cached for [`CACHE_SECONDS`].
    pub async fn snapshot(&self) -> AppResult<Arc<SettingsSnapshot>> {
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

    async fn reload(&self, now: DateTime<Utc>) -> AppResult<Arc<SettingsSnapshot>> {
        let stored = self.repository.load().await?;
        let snapshot = Arc::new(SettingsSnapshot::build(&self.catalog, &stored));
        *self.cache.lock().unwrap_or_else(PoisonError::into_inner) = Some((snapshot.clone(), now));
        Ok(snapshot)
    }

    /// Saves one module's form. `form` holds the submitted `(key, text)`
    /// pairs; a toggle that is missing means "off". Every field is checked
    /// before anything is stored, and only changed values are written.
    pub async fn update(
        &self,
        actor: &Actor,
        module: &str,
        form: &[(String, String)],
    ) -> AppResult<Arc<SettingsSnapshot>> {
        actor.require(MANAGE)?;
        let group = *self.catalog.group(module).ok_or(AppError::NotFound)?;
        let current = self.reload(self.clock.now()).await?;

        let mut errors = FieldErrors::new();
        let mut changes = Vec::new();
        for def in group.settings {
            let raw = if let SettingKind::Translated { max_chars, .. } = def.kind {
                // Sent as `key[en]`, `key[bn]`. Missing means unchanged.
                let Some(submitted) = Localized::from_form(def.key, form) else {
                    continue;
                };
                match submitted.validate(&self.locales, false, max_chars) {
                    Ok(value) => value.to_json(),
                    Err(problems) => {
                        for problem in problems {
                            let field = problem.locale.map_or_else(
                                || def.key.to_owned(),
                                |locale| format!("{}[{locale}]", def.key),
                            );
                            errors.entry(field).or_default().push(problem.message);
                        }
                        continue;
                    }
                }
            } else {
                let submitted = form
                    .iter()
                    .find(|(key, _)| key == def.key)
                    .map(|(_, value)| value.as_str());
                match (submitted, def.kind) {
                    (None, SettingKind::Toggle) => "false".to_owned(),
                    (None, _) => current.get(def).to_stored(),
                    (Some(value), _) => value.to_owned(),
                }
            };
            match def.parse(&raw) {
                Ok(value) if &value != current.get(def) => {
                    changes.push((def.key.to_owned(), value.to_stored()));
                }
                Ok(_) => {}
                Err(message) => {
                    errors.entry(def.key.to_owned()).or_default().push(message);
                }
            }
        }
        if !errors.is_empty() {
            return Err(AppError::Validation(errors));
        }
        if changes.is_empty() {
            return Ok(current);
        }

        let now = self.clock.now();
        self.repository.save(&changes, actor.admin_id, now).await?;
        let names: Vec<&str> = changes
            .iter()
            .filter_map(|(key, _)| group.settings.iter().find(|def| def.key == key))
            .map(|def| def.label)
            .collect();
        self.audit
            .record(
                actor,
                AuditAction::SettingsUpdated,
                Some(format!("{}: {}", group.label, names.join(", "))),
            )
            .await?;
        self.reload(now).await
    }
}

#[cfg(test)]
mod tests {
    use app_core::pagination::PageRequest;
    use chrono::Duration;

    use super::*;
    use crate::{
        access::BuiltinRole,
        audit::AuditFilter,
        auth::AdminStatus,
        settings::general::{
            ABOUT_TEXT, COMPANY_NAME, DEFAULT_LANGUAGE, SHOW_DISCLAIMER, SUPPORT_EMAIL,
        },
        testing::InMemory,
    };

    fn form(pairs: &[(&str, &str)]) -> Vec<(String, String)> {
        pairs
            .iter()
            .map(|(key, value)| ((*key).to_owned(), (*value).to_owned()))
            .collect()
    }

    #[tokio::test]
    async fn defaults_apply_until_saved() {
        let fakes = InMemory::new();

        let snapshot = fakes.settings_service().snapshot().await.unwrap();

        assert_eq!(snapshot.version, 0);
        assert_eq!(snapshot.text(&DEFAULT_LANGUAGE), "en");
        assert!(!snapshot.bool(&SHOW_DISCLAIMER));
    }

    #[tokio::test]
    async fn saves_changed_values_bumps_the_version_and_audits() {
        let fakes = InMemory::new();
        let owner = fakes
            .add_admin("owner@example.com", AdminStatus::Active)
            .await
            .actor();
        let service = fakes.settings_service();

        let saved = service
            .update(
                &owner,
                "settings",
                &form(&[
                    ("settings.company_name", "  Acme Ltd "),
                    ("settings.support_email", "Help@Acme.test"),
                    ("settings.default_language", "bn"),
                    ("settings.show_disclaimer", "true"),
                ]),
            )
            .await
            .unwrap();

        assert_eq!(saved.version, 1);
        assert_eq!(saved.text(&COMPANY_NAME), "Acme Ltd");
        assert_eq!(saved.text(&SUPPORT_EMAIL), "help@acme.test");
        assert!(saved.bool(&SHOW_DISCLAIMER));
        assert_eq!(fakes.settings.stored().values.len(), 4, "only changes");
        let log = fakes
            .audit_service()
            .list(&AuditFilter::default(), &PageRequest::default())
            .await
            .unwrap();
        assert_eq!(log.items[0].action, AuditAction::SettingsUpdated);
        assert!(
            log.items[0]
                .target
                .as_deref()
                .unwrap()
                .contains("Company name")
        );
    }

    #[tokio::test]
    async fn a_missing_toggle_means_off_and_nothing_changed_writes_nothing() {
        let fakes = InMemory::new();
        let owner = fakes
            .add_admin("owner@example.com", AdminStatus::Active)
            .await
            .actor();
        let service = fakes.settings_service();
        service
            .update(
                &owner,
                "settings",
                &form(&[("settings.show_disclaimer", "true")]),
            )
            .await
            .unwrap();

        let off = service.update(&owner, "settings", &[]).await.unwrap();
        let again = service.update(&owner, "settings", &[]).await.unwrap();

        assert!(!off.bool(&SHOW_DISCLAIMER));
        assert_eq!(again.version, off.version, "no change, no new version");
    }

    #[tokio::test]
    async fn translated_settings_keep_offered_languages_and_check_each() {
        let fakes = InMemory::new();
        let owner = fakes
            .add_admin("owner@example.com", AdminStatus::Active)
            .await
            .actor();
        let service = fakes.settings_service();
        let long = "x".repeat(1001);

        let saved = service
            .update(
                &owner,
                "settings",
                &form(&[
                    ("settings.about_text[en]", " Find flowers "),
                    ("settings.about_text[bn]", "ফুল খুঁজুন"),
                    ("settings.about_text[fr]", "Pas offert"),
                ]),
            )
            .await
            .unwrap();
        let error = service
            .update(
                &owner,
                "settings",
                &form(&[("settings.disclaimer[bn]", &long)]),
            )
            .await
            .unwrap_err();

        let about = saved.localized(&ABOUT_TEXT);
        assert_eq!(about.exact("en"), Some("Find flowers"));
        assert_eq!(about.exact("bn"), Some("ফুল খুঁজুন"));
        assert_eq!(about.exact("fr"), None, "not an offered language");
        let AppError::Validation(fields) = error else {
            panic!("expected a validation error");
        };
        assert!(fields.contains_key("settings.disclaimer[bn]"));
        let kept = service.snapshot().await.unwrap();
        assert_eq!(
            kept.localized(&ABOUT_TEXT),
            about,
            "a form without the field keeps it"
        );
    }

    #[tokio::test]
    async fn invalid_values_store_nothing() {
        let fakes = InMemory::new();
        let owner = fakes
            .add_admin("owner@example.com", AdminStatus::Active)
            .await
            .actor();

        let error = fakes
            .settings_service()
            .update(
                &owner,
                "settings",
                &form(&[
                    ("settings.company_name", "Acme"),
                    ("settings.website_url", "acme.test"),
                    ("settings.default_language", "xx"),
                ]),
            )
            .await
            .unwrap_err();

        let AppError::Validation(fields) = error else {
            panic!("expected a validation error");
        };
        assert!(fields.contains_key("settings.website_url"));
        assert!(fields.contains_key("settings.default_language"));
        assert_eq!(fakes.settings.stored().version, 0);
    }

    #[tokio::test]
    async fn changing_settings_needs_the_permission_and_a_known_module() {
        let fakes = InMemory::new();
        let viewer = fakes
            .add_admin_with_role("viewer@example.com", BuiltinRole::Viewer)
            .await
            .actor();
        let owner = fakes
            .add_admin("owner@example.com", AdminStatus::Active)
            .await
            .actor();
        let service = fakes.settings_service();

        let forbidden = service.update(&viewer, "settings", &[]).await;
        let unknown = service.update(&owner, "nope", &[]).await;

        assert_eq!(forbidden.unwrap_err().code(), "forbidden");
        assert_eq!(unknown.unwrap_err().code(), "not_found");
    }

    #[tokio::test]
    async fn snapshots_are_cached_for_a_few_seconds() {
        let fakes = InMemory::new();
        let service = fakes.settings_service();
        service.snapshot().await.unwrap();
        // Another server saves directly to the database.
        fakes
            .settings
            .save(
                &[("settings.company_name".into(), "Elsewhere".into())],
                uuid::Uuid::nil(),
                fakes.clock.now(),
            )
            .await
            .unwrap();

        let cached = service.snapshot().await.unwrap();
        fakes.clock.advance(Duration::seconds(CACHE_SECONDS));
        let fresh = service.snapshot().await.unwrap();

        assert_eq!(cached.text(&COMPANY_NAME), "");
        assert_eq!(fresh.text(&COMPANY_NAME), "Elsewhere");
    }
}
