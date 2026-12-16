use std::sync::Arc;

use app_core::{
    clock::Clock,
    config::SiteConfig,
    error::{AppError, AppResult},
    locale::{Locale, Localized},
};
use chrono::Duration;

use super::{
    catalog, find,
    model::{EmailDef, EmailInput, EmailPreview, EmailTemplate, SavedEmail},
    permissions::{MANAGE, VIEW},
    repository::EmailTemplateRepository,
    text::fill,
};
use crate::{
    audit::{AuditAction, AuditService},
    auth::LoginThrottle,
    shared::{Actor, Mailer, OutgoingEmail},
};

pub const EDITED_ELSEWHERE: &str =
    "Someone else saved this email while you were editing. Reload and try again.";
/// Test sends per admin in 15 minutes.
const MAX_TESTS: usize = 10;

pub struct EmailService {
    repository: Arc<dyn EmailTemplateRepository>,
    mailer: Arc<dyn Mailer>,
    audit: Arc<AuditService>,
    clock: Arc<dyn Clock>,
    site: SiteConfig,
    tests: LoginThrottle,
}

impl EmailService {
    #[must_use]
    pub fn new(
        repository: Arc<dyn EmailTemplateRepository>,
        mailer: Arc<dyn Mailer>,
        audit: Arc<AuditService>,
        clock: Arc<dyn Clock>,
        site: SiteConfig,
    ) -> Self {
        Self {
            repository,
            mailer,
            audit,
            clock,
            site,
            tests: LoginThrottle::new(MAX_TESTS, Duration::minutes(15)),
        }
    }

    /// Sends an email with its values filled in. `language` is what the
    /// receiver asked for (an `Accept-Language` value); empty: the default.
    /// An optional email that is off is skipped.
    pub async fn send(
        &self,
        def: &'static EmailDef,
        to: &str,
        language: &str,
        values: &[(&str, &str)],
    ) -> AppResult<()> {
        let saved = self.repository.get(def.key).await.unwrap_or_else(|error| {
            tracing::error!(%error, email = def.key, "reading the email's text failed; using the built-in one");
            None
        });
        let template = EmailTemplate::new(def, saved, &self.site.locales);
        if !template.enabled {
            return Ok(());
        }
        let locale = self.site.locales.negotiate(language);
        let (subject, body) = self.filled(locale, &template.subject, &template.body, values);
        self.mailer
            .send(OutgoingEmail {
                to: to.to_owned(),
                subject,
                body,
            })
            .await
    }

    pub async fn list(&self, actor: &Actor) -> AppResult<Vec<EmailTemplate>> {
        actor.require(VIEW)?;
        let mut saved = self.repository.all().await?;
        Ok(catalog()
            .into_iter()
            .map(|def| {
                let own = saved
                    .iter()
                    .position(|row| row.key == def.key)
                    .map(|index| saved.swap_remove(index));
                EmailTemplate::new(def, own, &self.site.locales)
            })
            .collect())
    }

    pub async fn get(&self, actor: &Actor, key: &str) -> AppResult<EmailTemplate> {
        actor.require(VIEW)?;
        let def = find(key).ok_or(AppError::NotFound)?;
        let saved = self.repository.get(key).await?;
        Ok(EmailTemplate::new(def, saved, &self.site.locales))
    }

    /// Saves the text. One equal to the built-in text is not stored, so the
    /// email keeps following the built-in text of later versions.
    pub async fn save(
        &self,
        actor: &Actor,
        key: &str,
        input: &EmailInput,
    ) -> AppResult<EmailTemplate> {
        actor.require(MANAGE)?;
        let def = find(key).ok_or(AppError::NotFound)?;
        let text = input.validate(def, &self.site.locales)?;
        let text = (text != def.built_in(&self.site.locales)).then_some(text);
        let saved = SavedEmail {
            key: def.key.to_owned(),
            text,
            enabled: input.enabled || !def.optional,
            revision: input.revision.saturating_add(1),
            updated_at: self.clock.now(),
            updated_by: Some(actor.admin_id),
        };
        self.store(actor, def, saved, AuditAction::EmailTemplateUpdated)
            .await
    }

    /// Back to the built-in text. An optional email stays on or off.
    pub async fn reset(&self, actor: &Actor, key: &str) -> AppResult<EmailTemplate> {
        actor.require(MANAGE)?;
        let current = self.get(actor, key).await?;
        let saved = SavedEmail {
            key: current.def.key.to_owned(),
            text: None,
            enabled: current.enabled,
            revision: current.revision.saturating_add(1),
            updated_at: self.clock.now(),
            updated_by: Some(actor.admin_id),
        };
        self.store(actor, current.def, saved, AuditAction::EmailTemplateReset)
            .await
    }

    async fn store(
        &self,
        actor: &Actor,
        def: &'static EmailDef,
        saved: SavedEmail,
        action: AuditAction,
    ) -> AppResult<EmailTemplate> {
        if !self.repository.save(&saved).await? {
            return Err(AppError::Conflict(EDITED_ELSEWHERE.into()));
        }
        let target = if def.optional {
            format!(
                "{} ({})",
                def.label,
                if saved.enabled { "on" } else { "off" }
            )
        } else {
            def.label.to_owned()
        };
        self.audit.record(actor, action, Some(target)).await?;
        Ok(EmailTemplate::new(def, Some(saved), &self.site.locales))
    }

    /// The form with sample values, in each language that has a text.
    /// Problems are left in, so the admin sees them.
    pub fn preview(
        &self,
        actor: &Actor,
        key: &str,
        input: &EmailInput,
    ) -> AppResult<Vec<EmailPreview>> {
        actor.require(VIEW)?;
        let def = find(key).ok_or(AppError::NotFound)?;
        let (subject, body) = input.cleaned();
        Ok(self.previews(def, &subject, &body))
    }

    fn previews(&self, def: &EmailDef, subject: &Localized, body: &Localized) -> Vec<EmailPreview> {
        let samples: Vec<(&str, &str)> = def
            .values
            .iter()
            .map(|value| (value.name, value.sample))
            .collect();
        self.site
            .locales
            .all()
            .iter()
            .filter(|locale| {
                subject.exact(locale.as_str()).is_some() || body.exact(locale.as_str()).is_some()
            })
            .map(|locale| {
                let (subject, body) = self.filled(locale, subject, body, &samples);
                EmailPreview {
                    locale: locale.to_string(),
                    language: locale.native_name().to_owned(),
                    subject,
                    body,
                }
            })
            .collect()
    }

    /// Emails the form to the admin who asks, with sample values: one email
    /// per language. Nothing is saved. Returns how many were sent.
    pub async fn send_test(
        &self,
        actor: &Actor,
        key: &str,
        input: &EmailInput,
    ) -> AppResult<usize> {
        actor.require(MANAGE)?;
        let def = find(key).ok_or(AppError::NotFound)?;
        let (subject, body) = input.validate(def, &self.site.locales)?;
        let now = self.clock.now();
        if self.tests.is_locked(&actor.email, now) {
            return Err(AppError::RateLimited);
        }
        self.tests.record_failure(&actor.email, now);
        let previews = self.previews(def, &subject, &body);
        let count = previews.len();
        for preview in previews {
            self.mailer
                .send(OutgoingEmail {
                    to: actor.email.clone(),
                    subject: format!("[Test] {}", preview.subject),
                    body: preview.body,
                })
                .await?;
        }
        Ok(count)
    }

    fn filled(
        &self,
        locale: &Locale,
        subject: &Localized,
        body: &Localized,
        values: &[(&str, &str)],
    ) -> (String, String) {
        let locales = &self.site.locales;
        let mut values = values.to_vec();
        values.push(("app_name", &self.site.app_name));
        values.push(("site_url", &self.site.base_url));
        // A value must not break the subject line.
        let subject = fill(subject.get(locale, locales), &values)
            .replace(|character: char| character.is_control(), " ");
        let body = fill(body.get(locale, locales), &values);
        (subject, format!("{body}\n"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        access::BuiltinRole,
        auth::emails::{LOGIN_CODE, PASSWORD_RESET},
        testing::InMemory,
        users::account::emails::WELCOME,
    };
    use app_core::error::FieldErrors;

    const LOGIN: &str = "admin.sign_in_code";

    fn input(subject: &str, body: &str, revision: u32) -> EmailInput {
        EmailInput {
            subject: Localized::new().with("en", subject),
            body: Localized::new().with("en", body),
            enabled: false,
            revision,
        }
    }

    fn fields(error: AppError) -> FieldErrors {
        match error {
            AppError::Validation(fields) => fields,
            other => panic!("expected field errors, got {other:?}"),
        }
    }

    async fn owner(fakes: &InMemory) -> Actor {
        fakes
            .add_admin_with_role("owner@example.com", BuiltinRole::Owner)
            .await
            .actor()
    }

    #[test]
    fn every_built_in_text_passes_its_own_rules() {
        let site = InMemory::new().site;
        let mut keys = std::collections::HashSet::new();
        for def in catalog() {
            assert!(keys.insert(def.key), "{} declared twice", def.key);
            assert!(def.texts.iter().any(|text| text.locale == "en"));
            for text in def.texts {
                let alone = EmailInput {
                    subject: Localized::new().with("en", text.subject),
                    body: Localized::new().with("en", text.body),
                    ..EmailInput::default()
                };
                let checked = alone.validate(def, &site.locales);
                assert!(checked.is_ok(), "{} {}: {checked:?}", def.key, text.locale);
            }
            assert!(def.values.iter().all(|value| !value.sample.is_empty()));
        }
    }

    #[tokio::test]
    async fn a_saved_text_is_sent_and_reset_brings_the_built_in_one_back() {
        let fakes = InMemory::new();
        let owner = owner(&fakes).await;
        let service = fakes.email_service();
        let values = [("code", "123456"), ("minutes", "10")];

        service
            .save(
                &owner,
                LOGIN,
                &input("Code  {{code}}", "Use {{code}}.\r\nBye", 0),
            )
            .await
            .unwrap();
        service
            .send(&LOGIN_CODE, "ada@example.com", "", &values)
            .await
            .unwrap();
        let custom = fakes.mailer.sent().pop().unwrap();
        let reset = service.reset(&owner, LOGIN).await.unwrap();
        service
            .send(&LOGIN_CODE, "ada@example.com", "", &values)
            .await
            .unwrap();
        let built_in = fakes.mailer.sent().pop().unwrap();

        assert_eq!(custom.subject, "Code 123456");
        assert_eq!(custom.body, "Use 123456.\nBye\n");
        assert!(!reset.customised);
        assert_eq!(reset.revision, 2);
        assert!(built_in.subject.starts_with("123456 is your "));
        assert!(built_in.body.contains("expires in 10 minutes"));
    }

    #[tokio::test]
    async fn the_receivers_language_is_used_when_translated() {
        let fakes = InMemory::new();
        let owner = owner(&fakes).await;
        let service = fakes.email_service();
        let mut both = input("Code {{code}}", "Use {{code}}", 0);
        both.subject.set("bn", "কোড {{code}}");
        both.body.set("bn", "{{code}} ব্যবহার করুন");
        service.save(&owner, LOGIN, &both).await.unwrap();

        for language in ["bn-BD,bn;q=0.9", "fr", ""] {
            service
                .send(&LOGIN_CODE, "ada@example.com", language, &[("code", "1")])
                .await
                .unwrap();
        }

        let subjects: Vec<_> = fakes
            .mailer
            .sent()
            .into_iter()
            .map(|email| email.subject)
            .collect();
        assert_eq!(subjects, ["কোড 1", "Code 1", "Code 1"]);
    }

    #[tokio::test]
    async fn required_values_stay_and_unknown_ones_are_refused() {
        let fakes = InMemory::new();
        let owner = owner(&fakes).await;
        let service = fakes.email_service();

        let no_link = service
            .save(&owner, PASSWORD_RESET.key, &input("Reset", "Click here", 0))
            .await;
        let mut typos = input("Hi {{name}}", "{{code}} {{app_name", 0);
        typos.subject.set("bn", "কোড");
        let typos = service.save(&owner, LOGIN, &typos).await;
        let empty = service.save(&owner, LOGIN, &input("", "", 0)).await;

        assert!(fields(no_link.unwrap_err())["body[en]"][0].contains("{{link}}"));
        let typos = fields(typos.unwrap_err());
        assert!(typos["subject[en]"][0].contains("{{name}}"));
        assert_eq!(typos["body[en]"], ["Close every {{ with }}."]);
        assert!(typos.contains_key("body[bn]"), "a subject without a text");
        let empty = fields(empty.unwrap_err());
        assert!(empty.contains_key("subject[en]") && empty.contains_key("body[en]"));
    }

    #[tokio::test]
    async fn a_broken_saved_text_never_stops_a_code() {
        let fakes = InMemory::new();
        let broken = SavedEmail {
            key: LOGIN.into(),
            text: Some((
                Localized::new().with("en", "Hello"),
                Localized::new().with("en", "No code here"),
            )),
            enabled: true,
            revision: 1,
            updated_at: fakes.clock.now(),
            updated_by: None,
        };
        fakes.email_templates.save(&broken).await.unwrap();

        let service = fakes.email_service();
        service
            .send(&LOGIN_CODE, "ada@example.com", "", &[("code", "654321")])
            .await
            .unwrap();
        fakes.email_templates.fail();
        service
            .send(&LOGIN_CODE, "ada@example.com", "", &[("code", "777777")])
            .await
            .unwrap();

        let sent = fakes.mailer.sent();
        assert!(sent[0].body.contains("654321"));
        assert!(sent[1].body.contains("777777"));
    }

    #[tokio::test]
    async fn optional_emails_wait_until_they_are_turned_on() {
        let fakes = InMemory::new();
        let owner = owner(&fakes).await;
        let service = fakes.email_service();
        let send = || service.send(&WELCOME, "ada@example.com", "", &[]);

        send().await.unwrap();
        let before = fakes.mailer.sent().len();
        let current = service.get(&owner, WELCOME.key).await.unwrap();
        let on = EmailInput {
            subject: current.subject,
            body: current.body,
            enabled: true,
            revision: current.revision,
        };
        let saved = service.save(&owner, WELCOME.key, &on).await.unwrap();
        send().await.unwrap();

        assert_eq!(before, 0);
        assert!(saved.enabled && !saved.customised, "same text: built-in");
        assert_eq!(fakes.mailer.sent().len(), 1);
    }

    #[tokio::test]
    async fn tests_go_to_the_admin_only_and_are_limited() {
        let fakes = InMemory::new();
        let owner = owner(&fakes).await;
        let service = fakes.email_service();
        let form = input("Code {{code}}", "Use {{code}}", 0);

        let count = service.send_test(&owner, LOGIN, &form).await.unwrap();
        for _ in 1..MAX_TESTS {
            service.send_test(&owner, LOGIN, &form).await.unwrap();
        }
        let limited = service.send_test(&owner, LOGIN, &form).await;

        let sent = fakes.mailer.sent();
        assert_eq!(count, 1);
        assert_eq!(sent[0].to, "owner@example.com");
        assert!(sent[0].subject.starts_with("[Test] Code "));
        assert_eq!(limited.unwrap_err().code(), "too_many_requests");
        assert!(!service.get(&owner, LOGIN).await.unwrap().customised);
    }

    #[tokio::test]
    async fn saving_needs_the_permission_and_the_latest_revision() {
        let fakes = InMemory::new();
        let owner = owner(&fakes).await;
        let viewer = fakes
            .add_admin_with_role("viewer@example.com", BuiltinRole::Viewer)
            .await
            .actor();
        let service = fakes.email_service();
        let form = input("Code {{code}}", "Use {{code}}", 0);

        let refused = service.save(&viewer, LOGIN, &form).await;
        let refused_test = service.send_test(&viewer, LOGIN, &form).await;
        let listed = service.list(&viewer).await.unwrap();
        service.save(&owner, LOGIN, &form).await.unwrap();
        let stale = service.save(&owner, LOGIN, &form).await;
        let unknown = service.get(&owner, "admin.nope").await;

        assert_eq!(refused.unwrap_err().code(), "forbidden");
        assert_eq!(refused_test.unwrap_err().code(), "forbidden");
        assert_eq!(listed.len(), catalog().len());
        assert_eq!(stale.unwrap_err().code(), "conflict");
        assert_eq!(unknown.unwrap_err().code(), "not_found");
    }
}
