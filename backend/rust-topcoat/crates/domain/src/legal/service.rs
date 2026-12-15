use std::{fmt::Write as _, sync::Arc};

use app_core::{
    clock::Clock,
    error::{AppError, AppResult},
    locale::{Locale, Locales, Localized},
};
use chrono::{DateTime, Duration, Utc};
use uuid::Uuid;

use super::{
    model::{
        AcceptanceCount, AcceptanceSource, ConsentItem, DraftInput, LegalAcceptance, LegalDocType,
        LegalDocument, LegalVersion, MAX_EFFECTIVE_DAYS, PublishInput, must_accept,
    },
    permissions::{EDIT, PUBLISH},
    repository::LegalRepository,
};
use crate::{
    app_status::Platform,
    audit::{AuditAction, AuditService},
    shared::{Actor, sha256},
};

/// `Conflict` when the draft was saved by someone else after it was opened.
pub const EDITED_ELSEWHERE: &str = "Someone else saved this draft while you were editing. Copy your changes, reload and try again.";

/// `Conflict` when the app accepts a version that is not (or no longer) in
/// effect; the app reloads the status and shows the new text.
pub const NOT_CURRENT: &str =
    "This is not the version in effect. Load the current text and ask again.";

/// A time this close to the past counts as "now", for clocks a little off
/// and for a form submitted in the same minute.
const PAST_GRACE_MINUTES: i64 = 5;

/// What the app sends when the user accepts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AcceptRequest {
    pub version_ids: Vec<Uuid>,
    pub source: AcceptanceSource,
    /// The app's language; the text in it (or the default) is recorded.
    pub locale: String,
    pub platform: Platform,
    pub app_build: Option<u32>,
}

pub struct LegalService {
    repository: Arc<dyn LegalRepository>,
    audit: Arc<AuditService>,
    clock: Arc<dyn Clock>,
    locales: Locales,
}

impl LegalService {
    pub fn new(
        repository: Arc<dyn LegalRepository>,
        audit: Arc<AuditService>,
        clock: Arc<dyn Clock>,
        locales: Locales,
    ) -> Self {
        Self {
            repository,
            audit,
            clock,
            locales,
        }
    }

    #[must_use]
    pub fn locales(&self) -> &Locales {
        &self.locales
    }

    #[must_use]
    pub fn now(&self) -> DateTime<Utc> {
        self.clock.now()
    }

    /// The language a version is shown in for `wanted` (an app language or
    /// an `Accept-Language` header): that language if the text is written
    /// in it, else the default.
    #[must_use]
    pub fn shown_locale(&self, version: &LegalVersion, wanted: &str) -> Locale {
        let asked = self.locales.negotiate(wanted);
        if version.body.exact(asked.as_str()).is_some() {
            asked.clone()
        } else {
            self.locales.default_locale().clone()
        }
    }

    pub async fn document(&self, doc_type: LegalDocType) -> AppResult<LegalDocument> {
        let versions = self.repository.versions(doc_type).await?;
        Ok(LegalDocument::build(doc_type, versions, self.clock.now()))
    }

    pub async fn get(&self, id: Uuid) -> AppResult<LegalVersion> {
        self.repository.get(id).await?.ok_or(AppError::NotFound)
    }

    /// A new draft, from the newest published text, or from the template
    /// for a document never published.
    pub async fn create_draft(
        &self,
        actor: &Actor,
        doc_type: LegalDocType,
    ) -> AppResult<LegalVersion> {
        actor.require(EDIT)?;
        let document = self.document(doc_type).await?;
        if document.draft.is_some() {
            return Err(AppError::Conflict(
                "There is already a draft. Edit it, or delete it to start again.".into(),
            ));
        }
        let default = self.locales.default_locale().as_str();
        let (title, body) = match document.published.first() {
            Some(latest) => (latest.title.clone(), latest.body.clone()),
            None => (
                Localized::new().with(default, doc_type.label()),
                Localized::new().with(default, doc_type.template()),
            ),
        };
        let number = document
            .published
            .first()
            .map_or(1, |latest| latest.version + 1);
        let now = self.clock.now();
        let draft = LegalVersion {
            id: Uuid::now_v7(),
            doc_type,
            version: number,
            title,
            body,
            change_summary: Localized::new(),
            requires_acceptance: number == 1,
            effective_at: None,
            published_at: None,
            published_by: None,
            revision: 1,
            created_at: now,
            updated_at: now,
        };
        self.repository.insert(&draft).await?;
        self.audit
            .record(actor, AuditAction::LegalDraftCreated, Some(target(&draft)))
            .await?;
        Ok(draft)
    }

    pub async fn save_draft(
        &self,
        actor: &Actor,
        id: Uuid,
        revision: u32,
        input: DraftInput,
    ) -> AppResult<LegalVersion> {
        actor.require(EDIT)?;
        let input = input.validate(&self.locales, false)?;
        let current = self.editable_draft(id, revision).await?;
        let draft = LegalVersion {
            title: input.title,
            body: input.body,
            change_summary: input.change_summary,
            revision: revision + 1,
            updated_at: self.clock.now(),
            ..current
        };
        if !self.repository.save_draft(&draft).await? {
            return Err(AppError::Conflict(EDITED_ELSEWHERE.into()));
        }
        self.audit
            .record(actor, AuditAction::LegalDraftSaved, Some(target(&draft)))
            .await?;
        Ok(draft)
    }

    pub async fn delete_draft(&self, actor: &Actor, id: Uuid) -> AppResult<()> {
        actor.require(EDIT)?;
        let draft = self.get(id).await?;
        if draft.is_published() || !self.repository.delete_draft(id).await? {
            return Err(AppError::Conflict(
                "Published versions are kept forever and cannot be deleted.".into(),
            ));
        }
        self.audit
            .record(actor, AuditAction::LegalDraftDeleted, Some(target(&draft)))
            .await?;
        Ok(())
    }

    /// Saves the draft's text and publishes it. From then on it never changes.
    pub async fn publish(
        &self,
        actor: &Actor,
        id: Uuid,
        revision: u32,
        input: DraftInput,
        publish: PublishInput,
    ) -> AppResult<LegalVersion> {
        actor.require(PUBLISH)?;
        let input = input.validate(&self.locales, true)?;
        let current = self.editable_draft(id, revision).await?;
        let document = self.document(current.doc_type).await?;
        if let Some(upcoming) = &document.upcoming {
            return Err(AppError::Conflict(format!(
                "Version {} takes effect on {}. Publish the next one after that.",
                upcoming.version,
                upcoming.effective_at.map(day).unwrap_or_default(),
            )));
        }

        let now = self.clock.now();
        let effective_at = publish.effective_at.unwrap_or(now);
        if effective_at < now - Duration::minutes(PAST_GRACE_MINUTES) {
            return Err(AppError::field(
                "effective_at",
                "Choose now or a later time.",
            ));
        }
        if effective_at > now + Duration::days(MAX_EFFECTIVE_DAYS) {
            return Err(AppError::field(
                "effective_at",
                "Choose a time within a year.",
            ));
        }
        let effective_at = effective_at.max(now);
        // Version 1 always needs consent: nobody has accepted anything yet.
        let requires_acceptance = publish.requires_acceptance || current.version == 1;
        let default = self.locales.default_locale();
        if requires_acceptance
            && current.version > 1
            && input.change_summary.exact(default.as_str()).is_none()
        {
            return Err(AppError::field(
                &format!("change_summary[{default}]"),
                "Say in a sentence what changed. Users read it before they accept.",
            ));
        }

        let published = LegalVersion {
            title: input.title,
            body: input.body,
            change_summary: input.change_summary,
            requires_acceptance,
            effective_at: Some(effective_at),
            published_at: Some(now),
            published_by: Some(actor.admin_id),
            revision: revision + 1,
            updated_at: now,
            ..current
        };
        if !self.repository.save_draft(&published).await? {
            return Err(AppError::Conflict(EDITED_ELSEWHERE.into()));
        }
        let when = if effective_at <= now {
            "at once".to_owned()
        } else {
            format!("from {}", day(effective_at))
        };
        let consent = if requires_acceptance {
            "users must accept"
        } else {
            "no new consent"
        };
        self.audit
            .record(
                actor,
                AuditAction::LegalPublished,
                Some(format!("{} ({consent}, {when})", target(&published))),
            )
            .await?;
        Ok(published)
    }

    async fn editable_draft(&self, id: Uuid, revision: u32) -> AppResult<LegalVersion> {
        let current = self.get(id).await?;
        if current.is_published() {
            return Err(AppError::Conflict(
                "This version is published and can no longer change. Start a new draft.".into(),
            ));
        }
        if current.revision != revision {
            return Err(AppError::Conflict(EDITED_ELSEWHERE.into()));
        }
        Ok(current)
    }

    /// Each document in effect, and whether this user must accept it.
    pub async fn status_for(&self, user_id: Uuid) -> AppResult<Vec<ConsentItem>> {
        let accepted = self.repository.accepted_versions(user_id).await?;
        let mut items = Vec::new();
        for doc_type in LegalDocType::ALL {
            let document = self.document(doc_type).await?;
            let Some(current) = document.current else {
                continue;
            };
            let accepted_version = accepted
                .iter()
                .filter(|(accepted_type, _)| *accepted_type == doc_type)
                .map(|(_, version)| *version)
                .max();
            items.push(ConsentItem {
                doc_type,
                must_accept: must_accept(document.required_version, accepted_version),
                accepted_version,
                current,
            });
        }
        Ok(items)
    }

    /// Records that the user accepted these versions. Every id must be a
    /// version in effect ([`NOT_CURRENT`] otherwise); accepting one twice is
    /// fine. Returns how many versions the user has now accepted.
    pub async fn accept(&self, user_id: Uuid, request: AcceptRequest) -> AppResult<usize> {
        let mut ids = request.version_ids.clone();
        ids.sort_unstable();
        ids.dedup();
        if ids.is_empty() || ids.len() > LegalDocType::ALL.len() {
            return Err(AppError::field(
                "versionIds",
                "Send the id of each version the user accepted.",
            ));
        }
        let mut versions = Vec::with_capacity(ids.len());
        for id in &ids {
            let version = self
                .get(*id)
                .await
                .map_err(|_| AppError::Conflict(NOT_CURRENT.into()))?;
            let document = self.document(version.doc_type).await?;
            if document.current.as_ref().map(|current| current.id) != Some(version.id) {
                return Err(AppError::Conflict(NOT_CURRENT.into()));
            }
            versions.push(version);
        }
        let now = self.clock.now();
        for version in &versions {
            let locale = self.shown_locale(version, &request.locale);
            let text = version.body.get(&locale, &self.locales);
            self.repository
                .record_acceptance(&LegalAcceptance {
                    id: Uuid::now_v7(),
                    user_id,
                    version_id: version.id,
                    doc_type: version.doc_type,
                    version: version.version,
                    locale: locale.to_string(),
                    body_sha256: hex(&sha256(&[text])),
                    source: request.source,
                    platform: request.platform,
                    app_build: request.app_build,
                    accepted_at: now,
                })
                .await?;
        }
        Ok(versions.len())
    }

    pub async fn acceptance_counts(
        &self,
        doc_type: LegalDocType,
    ) -> AppResult<Vec<AcceptanceCount>> {
        self.repository.acceptance_counts(doc_type).await
    }
}

/// `terms v2` for the audit log.
fn target(version: &LegalVersion) -> String {
    format!("{} v{}", version.doc_type, version.version)
}

fn day(at: DateTime<Utc>) -> String {
    at.format("%Y-%m-%d %H:%M UTC").to_string()
}

fn hex(bytes: &[u8]) -> String {
    bytes
        .iter()
        .fold(String::with_capacity(64), |mut out, byte| {
            let _ = write!(out, "{byte:02x}");
            out
        })
}

#[cfg(test)]
mod tests {
    use app_core::pagination::PageRequest;

    use super::*;
    use crate::{access::BuiltinRole, audit::AuditFilter, auth::AdminStatus, testing::InMemory};

    fn text(body: &str, summary: &str) -> DraftInput {
        DraftInput {
            title: Localized::new().with("en", "Terms of service"),
            body: Localized::new().with("en", body).with("bn", "বাংলা শর্ত"),
            change_summary: Localized::new().with("en", summary),
        }
    }

    fn at_once(requires_acceptance: bool) -> PublishInput {
        PublishInput {
            effective_at: None,
            requires_acceptance,
        }
    }

    async fn owner(fakes: &InMemory) -> Actor {
        fakes
            .add_admin("owner@example.com", AdminStatus::Active)
            .await
            .actor()
    }

    /// Publishes a new version of the Terms with `body` and returns it.
    async fn publish(
        fakes: &InMemory,
        actor: &Actor,
        body: &str,
        publish: PublishInput,
    ) -> AppResult<LegalVersion> {
        let service = fakes.legal_service();
        let draft = service.create_draft(actor, LegalDocType::Terms).await?;
        service
            .publish(
                actor,
                draft.id,
                draft.revision,
                text(body, "What changed."),
                publish,
            )
            .await
    }

    fn accept(ids: Vec<Uuid>, locale: &str) -> AcceptRequest {
        AcceptRequest {
            version_ids: ids,
            source: AcceptanceSource::Reaccept,
            locale: locale.into(),
            platform: Platform::Android,
            app_build: Some(15),
        }
    }

    #[tokio::test]
    async fn the_first_draft_starts_from_the_template_and_needs_consent() {
        let fakes = InMemory::new();
        let owner = owner(&fakes).await;

        let draft = fakes
            .legal_service()
            .create_draft(&owner, LegalDocType::Privacy)
            .await
            .unwrap();
        let second = fakes
            .legal_service()
            .create_draft(&owner, LegalDocType::Privacy)
            .await;

        assert_eq!(draft.version, 1);
        assert!(draft.requires_acceptance);
        assert!(draft.body.exact("en").unwrap().contains("{{APP_NAME}}"));
        assert_eq!(second.unwrap_err().code(), "conflict");
    }

    #[tokio::test]
    async fn placeholders_block_publishing() {
        let fakes = InMemory::new();
        let owner = owner(&fakes).await;
        let service = fakes.legal_service();
        let draft = service
            .create_draft(&owner, LegalDocType::Terms)
            .await
            .unwrap();

        let result = service
            .publish(
                &owner,
                draft.id,
                draft.revision,
                DraftInput {
                    title: draft.title.clone(),
                    body: draft.body.clone(),
                    change_summary: Localized::new(),
                },
                at_once(true),
            )
            .await;

        let Err(AppError::Validation(fields)) = result else {
            panic!("published with placeholders");
        };
        assert!(fields["body[en]"][0].contains("{{APP_NAME}}"));
        assert!(!service.get(draft.id).await.unwrap().is_published());
    }

    #[tokio::test]
    async fn published_versions_never_change() {
        let fakes = InMemory::new();
        let owner = owner(&fakes).await;
        let v1 = publish(&fakes, &owner, "Version one.", at_once(false))
            .await
            .unwrap();
        let service = fakes.legal_service();

        let edit = service
            .save_draft(&owner, v1.id, v1.revision, text("Changed", ""))
            .await;
        let delete = service.delete_draft(&owner, v1.id).await;

        assert!(v1.requires_acceptance, "version 1 always needs consent");
        assert_eq!(edit.unwrap_err().code(), "conflict");
        assert_eq!(delete.unwrap_err().code(), "conflict");
        assert_eq!(service.get(v1.id).await.unwrap(), v1);
        let log = fakes
            .audit_service()
            .list(&AuditFilter::default(), &PageRequest::default())
            .await
            .unwrap();
        assert_eq!(log.items[0].action, AuditAction::LegalPublished);
        assert_eq!(
            log.items[0].target.as_deref(),
            Some("terms v1 (users must accept, at once)")
        );
    }

    #[tokio::test]
    async fn users_accept_once_and_again_when_a_version_requires_it() {
        let fakes = InMemory::new();
        let owner = owner(&fakes).await;
        let user = Uuid::now_v7();
        let service = fakes.legal_service();
        let v1 = publish(&fakes, &owner, "Version one.", at_once(true))
            .await
            .unwrap();

        let before = service.status_for(user).await.unwrap();
        service
            .accept(user, accept(vec![v1.id], "bn-BD"))
            .await
            .unwrap();
        let after = service.status_for(user).await.unwrap();
        // A typo fix: no new consent.
        let v2 = publish(&fakes, &owner, "Version one, fixed.", at_once(false))
            .await
            .unwrap();
        let after_fix = service.status_for(user).await.unwrap();
        let v3 = publish(&fakes, &owner, "New rules.", at_once(true))
            .await
            .unwrap();
        let after_new_rules = service.status_for(user).await.unwrap();

        assert!(before[0].must_accept && before[0].accepted_version.is_none());
        assert!(!after[0].must_accept);
        assert_eq!(after_fix[0].current.id, v2.id);
        assert!(!after_fix[0].must_accept);
        assert_eq!(after_new_rules[0].current.id, v3.id);
        assert!(after_new_rules[0].must_accept);
        assert_eq!(after_new_rules[0].accepted_version, Some(1));
        let recorded = fakes.legal.acceptances();
        assert_eq!(recorded.len(), 1);
        assert_eq!(recorded[0].locale, "bn");
        assert_eq!(recorded[0].body_sha256, hex(&sha256(&["বাংলা শর্ত"])));
        assert_eq!(recorded[0].app_build, Some(15));
    }

    #[tokio::test]
    async fn only_the_version_in_effect_can_be_accepted() {
        let fakes = InMemory::new();
        let owner = owner(&fakes).await;
        let user = Uuid::now_v7();
        let service = fakes.legal_service();
        let v1 = publish(&fakes, &owner, "One.", at_once(true))
            .await
            .unwrap();
        let v2 = publish(&fakes, &owner, "Two.", at_once(true))
            .await
            .unwrap();

        let old = service.accept(user, accept(vec![v1.id], "en")).await;
        let unknown = service
            .accept(user, accept(vec![Uuid::now_v7()], "en"))
            .await;
        let none = service.accept(user, accept(Vec::new(), "en")).await;
        let twice = service.accept(user, accept(vec![v2.id, v2.id], "en")).await;
        let again = service.accept(user, accept(vec![v2.id], "en")).await;

        assert!(matches!(old.unwrap_err(), AppError::Conflict(message) if message == NOT_CURRENT));
        assert_eq!(unknown.unwrap_err().code(), "conflict");
        assert_eq!(none.unwrap_err().code(), "validation_error");
        assert_eq!(twice.unwrap(), 1);
        assert_eq!(again.unwrap(), 1, "idempotent");
        assert_eq!(fakes.legal.acceptances().len(), 1);
    }

    #[tokio::test]
    async fn a_scheduled_version_waits_for_its_date() {
        let fakes = InMemory::new();
        let owner = owner(&fakes).await;
        let user = Uuid::now_v7();
        let service = fakes.legal_service();
        let v1 = publish(&fakes, &owner, "One.", at_once(true))
            .await
            .unwrap();
        service
            .accept(user, accept(vec![v1.id], "en"))
            .await
            .unwrap();
        let in_30_days = fakes.clock.now() + Duration::days(30);

        let v2 = publish(
            &fakes,
            &owner,
            "Two.",
            PublishInput {
                effective_at: Some(in_30_days),
                requires_acceptance: true,
            },
        )
        .await
        .unwrap();
        let another = publish(&fakes, &owner, "Three.", at_once(false)).await;
        let waiting = service.status_for(user).await.unwrap();
        let early = service.accept(user, accept(vec![v2.id], "en")).await;
        fakes.clock.advance(Duration::days(30));
        let due = service.status_for(user).await.unwrap();

        assert_eq!(
            another.unwrap_err().code(),
            "conflict",
            "one upcoming version at a time"
        );
        assert_eq!(waiting[0].current.id, v1.id);
        assert!(!waiting[0].must_accept);
        assert_eq!(early.unwrap_err().code(), "conflict");
        assert_eq!(due[0].current.id, v2.id);
        assert!(due[0].must_accept);
    }

    #[tokio::test]
    async fn publishing_checks_the_date_and_the_change_summary() {
        let fakes = InMemory::new();
        let owner = owner(&fakes).await;
        publish(&fakes, &owner, "One.", at_once(true))
            .await
            .unwrap();
        let service = fakes.legal_service();
        let draft = service
            .create_draft(&owner, LegalDocType::Terms)
            .await
            .unwrap();
        let now = fakes.clock.now();
        let cases = [
            (Some(now - Duration::hours(1)), "Changed.", "effective_at"),
            (Some(now + Duration::days(400)), "Changed.", "effective_at"),
            (None, "", "change_summary[en]"),
        ];

        for (effective_at, summary, field) in cases {
            let result = service
                .publish(
                    &owner,
                    draft.id,
                    draft.revision,
                    text("Two.", summary),
                    PublishInput {
                        effective_at,
                        requires_acceptance: true,
                    },
                )
                .await;
            let Err(AppError::Validation(fields)) = result else {
                panic!("expected a field error for {field}");
            };
            assert!(fields.contains_key(field), "{fields:?}");
        }
    }

    #[tokio::test]
    async fn only_admins_with_the_permissions_change_anything() {
        let fakes = InMemory::new();
        let owner = owner(&fakes).await;
        let viewer = fakes
            .add_admin_with_role("viewer@example.com", BuiltinRole::Viewer)
            .await
            .actor();
        let editor = fakes
            .add_admin_with_permissions("editor@example.com", &["legal.view", "legal.edit"])
            .await
            .actor();
        let service = fakes.legal_service();

        let viewer_draft = service.create_draft(&viewer, LegalDocType::Terms).await;
        let draft = service
            .create_draft(&editor, LegalDocType::Terms)
            .await
            .unwrap();
        let editor_publish = service
            .publish(
                &editor,
                draft.id,
                draft.revision,
                text("One.", ""),
                at_once(true),
            )
            .await;
        let owner_publish = service
            .publish(
                &owner,
                draft.id,
                draft.revision,
                text("One.", ""),
                at_once(true),
            )
            .await;

        assert_eq!(viewer_draft.unwrap_err().code(), "forbidden");
        assert_eq!(editor_publish.unwrap_err().code(), "forbidden");
        assert!(owner_publish.unwrap().is_published());
    }
}
