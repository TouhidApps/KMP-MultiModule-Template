//! Push templates (roadmap 3.2): a named message (title and text in each
//! language, image, what a tap opens) that admins start a push from. The
//! audience and the send time are chosen on each push, not in the template.

use std::sync::Arc;

use app_core::{
    clock::Clock,
    error::{AppError, AppResult, FieldErrors},
    locale::{Locales, Localized},
};
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use uuid::Uuid;

use super::{
    model::{Push, PushAction, PushInput},
    permissions::{SEND, VIEW},
};
use crate::{
    audit::{AuditAction, AuditService},
    shared::Actor,
};

/// A template's name, as listed and picked.
pub const MAX_TEMPLATE_NAME_CHARS: usize = 80;
/// Templates listed at most (the list and the picker are not paged).
pub const MAX_TEMPLATES: usize = 200;
const NAME_TAKEN: &str = "A template with this name already exists.";
const EDITED_ELSEWHERE: &str =
    "Someone else saved this template while you were editing. Reload and try again.";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PushTemplate {
    pub id: Uuid,
    pub name: String,
    pub title: Localized,
    pub body: Localized,
    pub image_url: Option<String>,
    pub action: PushAction,
    /// Pushes started from it.
    pub use_count: u32,
    pub last_used_at: Option<DateTime<Utc>>,
    pub revision: u32,
    pub created_at: DateTime<Utc>,
    pub created_by: Option<Uuid>,
    pub updated_at: DateTime<Utc>,
    pub updated_by: Option<Uuid>,
}

impl PushTemplate {
    /// A new push's form, filled with this message; everyone, sent at once.
    #[must_use]
    pub fn to_push_input(&self) -> PushInput {
        let (screen, param, url) = action_fields(&self.action);
        PushInput {
            title: self.title.clone(),
            body: self.body.clone(),
            image_url: self.image_url.clone().unwrap_or_default(),
            action: self.action.kind().to_owned(),
            screen,
            param,
            url,
            ..PushInput::default()
        }
    }

    /// The form, filled with this template.
    #[must_use]
    pub fn to_input(&self) -> TemplateInput {
        let (screen, param, url) = action_fields(&self.action);
        TemplateInput {
            name: self.name.clone(),
            title: self.title.clone(),
            body: self.body.clone(),
            image_url: self.image_url.clone().unwrap_or_default(),
            action: self.action.kind().to_owned(),
            screen,
            param,
            url,
        }
    }
}

/// `(screen, param, url)` form values of an action.
fn action_fields(action: &PushAction) -> (String, String, String) {
    match action {
        PushAction::Screen { screen, param } => (
            screen.key().to_owned(),
            param.clone().unwrap_or_default(),
            String::new(),
        ),
        PushAction::WebUrl(url) => (String::new(), String::new(), url.clone()),
        PushAction::Inbox | PushAction::AppUpdate => Default::default(),
    }
}

/// The template form, as typed.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TemplateInput {
    pub name: String,
    pub title: Localized,
    pub body: Localized,
    pub image_url: String,
    /// One of [`PushAction::KINDS`].
    pub action: String,
    pub screen: String,
    pub param: String,
    pub url: String,
}

impl TemplateInput {
    /// The message of a push, under a name.
    #[must_use]
    pub fn from_push(name: &str, push: &Push) -> Self {
        let input = PushInput::from(push);
        Self {
            name: name.to_owned(),
            title: input.title,
            body: input.body,
            image_url: input.image_url,
            action: input.action,
            screen: input.screen,
            param: input.param,
            url: input.url,
        }
    }
}

/// A checked [`TemplateInput`].
struct ValidTemplate {
    name: String,
    title: Localized,
    body: Localized,
    image_url: Option<String>,
    action: PushAction,
}

impl TemplateInput {
    /// Every problem at once: the name, then the message by the rules of a
    /// push (the same field names: `title[en]`, `url`, …).
    fn validate(self, locales: &Locales, now: DateTime<Utc>) -> AppResult<ValidTemplate> {
        let name = self.name.split_whitespace().collect::<Vec<_>>().join(" ");
        let mut errors = FieldErrors::new();
        if name.is_empty() {
            errors
                .entry("name".into())
                .or_default()
                .push("Give the template a name.".into());
        } else if name.chars().count() > MAX_TEMPLATE_NAME_CHARS {
            errors
                .entry("name".into())
                .or_default()
                .push(format!("Up to {MAX_TEMPLATE_NAME_CHARS} characters."));
        }
        let message = PushInput {
            title: self.title,
            body: self.body,
            image_url: self.image_url,
            action: self.action,
            screen: self.screen,
            param: self.param,
            url: self.url,
            ..PushInput::default()
        }
        .validate(locales, now);
        match message {
            Ok(valid) if errors.is_empty() => Ok(ValidTemplate {
                name,
                title: valid.title,
                body: valid.body,
                image_url: valid.image_url,
                action: valid.action,
            }),
            Ok(_) => Err(AppError::Validation(errors)),
            Err(AppError::Validation(more)) => {
                for (field, messages) in more {
                    errors.entry(field).or_default().extend(messages);
                }
                Err(AppError::Validation(errors))
            }
            Err(other) => Err(other),
        }
    }
}

#[async_trait]
pub trait PushTemplateRepository: Send + Sync {
    /// By name, case ignored; `search` matches the name or the default
    /// title. At most `limit`.
    async fn list(&self, search: Option<&str>, limit: usize) -> AppResult<Vec<PushTemplate>>;
    async fn get(&self, id: Uuid) -> AppResult<Option<PushTemplate>>;
    /// `Conflict` when the name (case ignored) is taken.
    async fn insert(&self, template: &PushTemplate) -> AppResult<()>;
    /// Saves over the row at `template.revision - 1`; `false` when it moved
    /// on. `Conflict` when the name is taken.
    async fn update(&self, template: &PushTemplate) -> AppResult<bool>;
    async fn delete(&self, id: Uuid) -> AppResult<bool>;
    /// Adds 1 to the use count; nothing when it was deleted meanwhile.
    async fn mark_used(&self, id: Uuid, at: DateTime<Utc>) -> AppResult<()>;
}

pub struct PushTemplateService {
    repository: Arc<dyn PushTemplateRepository>,
    audit: Arc<AuditService>,
    clock: Arc<dyn Clock>,
    locales: Locales,
}

impl PushTemplateService {
    pub fn new(
        repository: Arc<dyn PushTemplateRepository>,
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

    pub async fn list(&self, actor: &Actor, search: Option<&str>) -> AppResult<Vec<PushTemplate>> {
        actor.require(VIEW)?;
        let search = search.map(str::trim).filter(|text| !text.is_empty());
        self.repository.list(search, MAX_TEMPLATES).await
    }

    pub async fn get(&self, actor: &Actor, id: Uuid) -> AppResult<PushTemplate> {
        actor.require(VIEW)?;
        self.repository.get(id).await?.ok_or(AppError::NotFound)
    }

    pub async fn create(&self, actor: &Actor, input: TemplateInput) -> AppResult<PushTemplate> {
        actor.require(SEND)?;
        let now = self.clock.now();
        let valid = input.validate(&self.locales, now)?;
        let template = PushTemplate {
            id: Uuid::now_v7(),
            name: valid.name,
            title: valid.title,
            body: valid.body,
            image_url: valid.image_url,
            action: valid.action,
            use_count: 0,
            last_used_at: None,
            revision: 1,
            created_at: now,
            created_by: Some(actor.admin_id),
            updated_at: now,
            updated_by: Some(actor.admin_id),
        };
        self.repository
            .insert(&template)
            .await
            .map_err(name_taken)?;
        self.record(actor, AuditAction::PushTemplateCreated, &template)
            .await?;
        Ok(template)
    }

    /// Saves the form over the template the admin opened at `revision`.
    pub async fn update(
        &self,
        actor: &Actor,
        id: Uuid,
        revision: u32,
        input: TemplateInput,
    ) -> AppResult<PushTemplate> {
        actor.require(SEND)?;
        let current = self.repository.get(id).await?.ok_or(AppError::NotFound)?;
        if current.revision != revision {
            return Err(AppError::Conflict(EDITED_ELSEWHERE.into()));
        }
        let now = self.clock.now();
        let valid = input.validate(&self.locales, now)?;
        let template = PushTemplate {
            name: valid.name,
            title: valid.title,
            body: valid.body,
            image_url: valid.image_url,
            action: valid.action,
            revision: revision + 1,
            updated_at: now,
            updated_by: Some(actor.admin_id),
            ..current
        };
        if !self
            .repository
            .update(&template)
            .await
            .map_err(name_taken)?
        {
            return Err(AppError::Conflict(EDITED_ELSEWHERE.into()));
        }
        self.record(actor, AuditAction::PushTemplateUpdated, &template)
            .await?;
        Ok(template)
    }

    /// Pushes started from it keep their text.
    pub async fn delete(&self, actor: &Actor, id: Uuid) -> AppResult<()> {
        actor.require(SEND)?;
        let template = self.repository.get(id).await?.ok_or(AppError::NotFound)?;
        if !self.repository.delete(id).await? {
            return Err(AppError::NotFound);
        }
        self.record(actor, AuditAction::PushTemplateDeleted, &template)
            .await
    }

    /// Counts a push started from template `id`.
    pub async fn mark_used(&self, id: Uuid) -> AppResult<()> {
        self.repository.mark_used(id, self.clock.now()).await
    }

    async fn record(
        &self,
        actor: &Actor,
        action: AuditAction,
        template: &PushTemplate,
    ) -> AppResult<()> {
        self.audit
            .record(
                actor,
                action,
                Some(format!("push template:\"{}\"", template.name)),
            )
            .await?;
        Ok(())
    }
}

/// A taken name is a mistake in the form, not a conflict to reload for.
fn name_taken(error: AppError) -> AppError {
    match error {
        AppError::Conflict(_) => AppError::field("name", NAME_TAKEN),
        other => other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        access::BuiltinRole, audit::AuditFilter, auth::AdminStatus, push::DeepLinkScreen,
        testing::InMemory,
    };

    fn input(name: &str) -> TemplateInput {
        TemplateInput {
            name: name.into(),
            title: Localized::new()
                .with("en", "Eid offer")
                .with("bn", "ঈদ অফার"),
            body: Localized::new().with("en", "Half price today."),
            action: "deeplink".into(),
            screen: "notice_details".into(),
            param: "42".into(),
            ..TemplateInput::default()
        }
    }

    #[tokio::test]
    async fn admins_keep_named_messages_to_start_pushes_from() {
        let fakes = InMemory::new();
        let service = fakes.push_template_service();
        let owner = fakes
            .add_admin("owner@example.com", AdminStatus::Active)
            .await
            .actor();

        let created = service
            .create(&owner, input("  Eid   offer "))
            .await
            .unwrap();
        let taken = service.create(&owner, input("EID OFFER")).await;
        service.mark_used(created.id).await.unwrap();
        let renamed = service
            .update(&owner, created.id, 1, input("Eid sale"))
            .await
            .unwrap();
        let stale = service.update(&owner, created.id, 1, input("Eid")).await;
        let found = service.list(&owner, Some("sale")).await.unwrap();
        let push = renamed.to_push_input();

        assert_eq!(created.name, "Eid offer", "spaces tidied");
        assert!(
            matches!(&taken, Err(AppError::Validation(f)) if f.contains_key("name")),
            "{taken:?}"
        );
        assert_eq!((renamed.use_count, renamed.revision), (1, 2));
        assert!(renamed.last_used_at.is_some());
        assert!(matches!(stale, Err(AppError::Conflict(_))));
        assert_eq!(found.len(), 1);
        assert_eq!(
            renamed.action,
            PushAction::Screen {
                screen: DeepLinkScreen::NoticeDetails,
                param: Some("42".into())
            }
        );
        assert_eq!(
            (push.action.as_str(), push.param.as_str()),
            ("deeplink", "42")
        );
        assert!(push.platforms.is_empty() && push.scheduled_at.is_none());
        let audit = fakes
            .audit_service()
            .list(
                &AuditFilter::default(),
                &app_core::pagination::PageRequest::first(10),
            )
            .await
            .unwrap();
        assert!(
            audit
                .items
                .iter()
                .any(|entry| entry.action == AuditAction::PushTemplateUpdated)
        );
    }

    #[tokio::test]
    async fn templates_are_checked_like_pushes_and_need_push_rights() {
        let fakes = InMemory::new();
        let service = fakes.push_template_service();
        let owner = fakes
            .add_admin("owner@example.com", AdminStatus::Active)
            .await
            .actor();
        let viewer = fakes
            .add_admin_with_role("viewer@example.com", BuiltinRole::Viewer)
            .await
            .actor();
        let bad = TemplateInput {
            name: " ".into(),
            action: "web_url".into(),
            url: "http://x.com".into(),
            ..TemplateInput::default()
        };

        let error = service.create(&owner, bad).await.unwrap_err();
        let refused = service.create(&viewer, input("Eid offer")).await;
        let created = service.create(&owner, input("Eid offer")).await.unwrap();
        let listed = service.list(&viewer, None).await.unwrap();
        let viewer_delete = service.delete(&viewer, created.id).await;
        service.delete(&owner, created.id).await.unwrap();
        let gone = service.get(&owner, created.id).await;

        let AppError::Validation(fields) = error else {
            panic!("expected a validation error");
        };
        assert!(fields.contains_key("name"));
        assert!(fields.contains_key("title[en]"));
        assert!(fields.contains_key("url"));
        assert!(matches!(refused, Err(AppError::Forbidden)));
        assert_eq!(listed.len(), 1, "viewers can look");
        assert!(matches!(viewer_delete, Err(AppError::Forbidden)));
        assert!(matches!(gone, Err(AppError::NotFound)));
    }
}
