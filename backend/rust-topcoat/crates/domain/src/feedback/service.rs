use std::sync::Arc;

use app_core::{
    clock::Clock,
    error::{AppError, AppResult},
    pagination::{Page, PageRequest},
};
use chrono::Duration;
use uuid::Uuid;

use super::{
    model::{
        Feedback, FeedbackFilter, FeedbackInput, FeedbackNote, FeedbackSource, FeedbackStatus,
        MAX_NOTE_CHARS, Screenshot, Sender, clean_text,
    },
    permissions::{MANAGE, VIEW},
    repository::FeedbackRepository,
};
use crate::{
    audit::{AuditAction, AuditService},
    auth::LoginThrottle,
    files::{FilesService, Upload, UploadPolicy, Uploader, Visibility},
    shared::Actor,
};

/// Per hour from one account, install or email address.
const MAX_PER_SENDER: usize = 5;
/// Per hour from one network address, which many people may share.
const MAX_PER_ADDRESS: usize = 20;
/// Orphans deleted per query.
const CLEANUP_BATCH: u32 = 100;

/// One feedback with everything its admin page shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FeedbackDetails {
    pub feedback: Feedback,
    pub notes: Vec<FeedbackNote>,
    /// A signed link that expires; make it anew for each page.
    pub screenshot_url: Option<String>,
}

pub struct FeedbackService {
    repository: Arc<dyn FeedbackRepository>,
    files: Arc<FilesService>,
    audit: Arc<AuditService>,
    clock: Arc<dyn Clock>,
    by_sender: LoginThrottle,
    by_address: LoginThrottle,
}

impl FeedbackService {
    #[must_use]
    pub fn new(
        repository: Arc<dyn FeedbackRepository>,
        files: Arc<FilesService>,
        audit: Arc<AuditService>,
        clock: Arc<dyn Clock>,
    ) -> Self {
        Self {
            repository,
            files,
            audit,
            clock,
            by_sender: LoginThrottle::new(MAX_PER_SENDER, Duration::hours(1)),
            by_address: LoginThrottle::new(MAX_PER_ADDRESS, Duration::hours(1)),
        }
    }

    /// Stores feedback from anyone. The form is checked first, so a typing
    /// mistake doesn't count towards the limit.
    pub async fn send(
        &self,
        source: FeedbackSource,
        sender: &Sender,
        input: FeedbackInput,
        screenshot: Option<Screenshot>,
    ) -> AppResult<Feedback> {
        let valid = input.validate(source)?;
        if let Some(screenshot) = &screenshot {
            UploadPolicy::SCREENSHOT
                .check(&screenshot.bytes)
                .map_err(|problem| AppError::field("screenshot", &problem))?;
        }
        self.count(sender, valid.reply_email.as_deref())?;
        let screenshot_id = match screenshot {
            Some(screenshot) => Some(self.store(sender, screenshot).await?),
            None => None,
        };
        let feedback = Feedback {
            id: Uuid::now_v7(),
            source,
            category: valid.category,
            status: FeedbackStatus::New,
            message: valid.message,
            reply_email: valid.reply_email,
            from_account: sender.user_id.is_some(),
            user_id: sender.user_id,
            user_email: None,
            installation_id: sender.installation_id,
            device: valid.device,
            screenshot_id,
            created_at: self.clock.now(),
            status_changed_at: None,
            status_changed_by: None,
        };
        if let Err(error) = self.repository.insert(&feedback).await {
            self.delete_screenshot(&feedback).await;
            return Err(error);
        }
        Ok(feedback)
    }

    /// Counts one sending, or refuses it. The address comes first: an
    /// install id or an email is whatever the client says it is.
    fn count(&self, sender: &Sender, email: Option<&str>) -> AppResult<()> {
        let now = self.clock.now();
        let address = sender.address.as_deref().unwrap_or("unknown");
        let who = sender
            .user_id
            .map(|id| format!("user:{id}"))
            .or_else(|| sender.installation_id.map(|id| format!("install:{id}")))
            .or_else(|| email.map(|email| format!("email:{email}")));
        if self.by_address.is_locked(address, now)
            || who
                .as_deref()
                .is_some_and(|who| self.by_sender.is_locked(who, now))
        {
            return Err(AppError::RateLimited);
        }
        self.by_address.record_failure(address, now);
        if let Some(who) = who {
            self.by_sender.record_failure(&who, now);
        }
        Ok(())
    }

    async fn store(&self, sender: &Sender, screenshot: Screenshot) -> AppResult<Uuid> {
        let file = self
            .files
            .upload(
                sender.user_id.map_or(Uploader::System, Uploader::AppUser),
                Upload {
                    original_name: screenshot.original_name,
                    bytes: screenshot.bytes,
                    visibility: Visibility::Private,
                },
                &UploadPolicy::SCREENSHOT,
                "screenshot",
            )
            .await?;
        Ok(file.id)
    }

    /// The feedback itself is already gone (or was never saved), so a
    /// storage problem is only logged.
    async fn delete_screenshot(&self, feedback: &Feedback) {
        let Some(id) = feedback.screenshot_id else {
            return;
        };
        match self.files.delete(id).await {
            Ok(()) | Err(AppError::NotFound) => {}
            Err(error) => {
                tracing::error!(%error, file = %id, "a feedback screenshot was not deleted");
            }
        }
    }

    pub async fn list(
        &self,
        actor: &Actor,
        filter: &FeedbackFilter,
        page: &PageRequest,
    ) -> AppResult<Page<Feedback>> {
        actor.require(VIEW)?;
        self.repository.list(filter, page).await
    }

    /// How many have each status, in [`FeedbackStatus::ALL`] order.
    pub async fn counts(&self, actor: &Actor) -> AppResult<[(FeedbackStatus, u64); 4]> {
        actor.require(VIEW)?;
        let found = self.repository.counts().await?;
        Ok(FeedbackStatus::ALL.map(|status| {
            let count = found
                .iter()
                .find(|(other, _)| *other == status)
                .map_or(0, |(_, count)| *count);
            (status, count)
        }))
    }

    pub async fn details(&self, actor: &Actor, id: Uuid) -> AppResult<FeedbackDetails> {
        actor.require(VIEW)?;
        let feedback = self.repository.get(id).await?.ok_or(AppError::NotFound)?;
        let screenshot_url = match feedback.screenshot_id {
            Some(file) => self
                .files
                .find(file)
                .await?
                .map(|file| self.files.url(&file)),
            None => None,
        };
        Ok(FeedbackDetails {
            notes: self.repository.notes(id).await?,
            feedback,
            screenshot_url,
        })
    }

    /// Moves it to any other status; closed feedback can be reopened.
    pub async fn set_status(
        &self,
        actor: &Actor,
        id: Uuid,
        status: FeedbackStatus,
    ) -> AppResult<()> {
        actor.require(MANAGE)?;
        let before = self.repository.get(id).await?.ok_or(AppError::NotFound)?;
        if before.status == status {
            return Ok(());
        }
        let now = self.clock.now();
        if !self
            .repository
            .set_status(id, status, now, &actor.email)
            .await?
        {
            return Err(AppError::NotFound);
        }
        let target = format!(
            "feedback:{id} ({} → {})",
            before.status.label(),
            status.label()
        );
        self.audit
            .record(actor, AuditAction::FeedbackStatusChanged, Some(target))
            .await?;
        Ok(())
    }

    /// Adds a private note. Notes are not edited, so the history stays true.
    pub async fn add_note(&self, actor: &Actor, id: Uuid, text: &str) -> AppResult<()> {
        actor.require(MANAGE)?;
        let text = clean_text(text);
        if text.is_empty() {
            return Err(AppError::field("note", "Write a note."));
        }
        if text.chars().count() > MAX_NOTE_CHARS {
            return Err(AppError::field(
                "note",
                &format!("Use at most {MAX_NOTE_CHARS} characters."),
            ));
        }
        let note = FeedbackNote {
            id: Uuid::now_v7(),
            author: actor.email.clone(),
            text,
            created_at: self.clock.now(),
        };
        if self.repository.add_note(id, &note).await? {
            Ok(())
        } else {
            Err(AppError::NotFound)
        }
    }

    /// Deletes it with its notes and screenshot, for good.
    pub async fn delete(&self, actor: &Actor, id: Uuid) -> AppResult<()> {
        actor.require(MANAGE)?;
        let feedback = self.repository.get(id).await?.ok_or(AppError::NotFound)?;
        if !self.repository.delete(id).await? {
            return Err(AppError::NotFound);
        }
        self.delete_screenshot(&feedback).await;
        self.audit
            .record(
                actor,
                AuditAction::FeedbackDeleted,
                Some(format!("feedback:{id} ({})", feedback.category.label())),
            )
            .await?;
        Ok(())
    }

    /// Deletes what deleted accounts sent: deleting an account deletes the
    /// user's data. Returns how many.
    pub async fn delete_orphans(&self) -> AppResult<usize> {
        let mut deleted = 0;
        loop {
            let batch = self.repository.orphans(CLEANUP_BATCH).await?;
            if batch.is_empty() {
                return Ok(deleted);
            }
            for feedback in &batch {
                self.repository.delete(feedback.id).await?;
                self.delete_screenshot(feedback).await;
                deleted += 1;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        access::BuiltinRole,
        app_status::Platform,
        feedback::{FeedbackCategory, FeedbackDevice},
        testing::InMemory,
        users::account::AccountRepository,
    };

    fn png() -> Screenshot {
        let mut bytes = b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR".to_vec();
        bytes.extend(1080_u32.to_be_bytes());
        bytes.extend(2400_u32.to_be_bytes());
        bytes.extend([8, 6, 0, 0, 0]);
        Screenshot {
            original_name: "screen.png".into(),
            bytes,
        }
    }

    fn input(message: &str) -> FeedbackInput {
        FeedbackInput {
            category: "bug".into(),
            message: message.into(),
            email: String::new(),
            device: FeedbackDevice {
                platform: Some(Platform::Android),
                app_version: Some(" 1.2.0 ".into()),
                build: Some(12),
                os_version: Some("15".into()),
                model: Some("Pixel 9".into()),
                locale: Some("x".repeat(500)),
            },
        }
    }

    fn install() -> Sender {
        Sender {
            installation_id: Some(Uuid::now_v7()),
            address: Some("203.0.113.7".into()),
            ..Sender::default()
        }
    }

    async fn admin(fakes: &InMemory, role: BuiltinRole) -> Actor {
        fakes
            .add_admin_with_role(&format!("{role:?}@example.com").to_lowercase(), role)
            .await
            .actor()
    }

    #[tokio::test]
    async fn feedback_is_stored_with_its_phone_and_a_private_screenshot() {
        let fakes = InMemory::new();
        let service = fakes.feedback_service();
        let viewer = admin(&fakes, BuiltinRole::Viewer).await;
        let user = fakes.add_user("ada@example.com", None);
        let sender = Sender {
            user_id: Some(user.id),
            ..install()
        };

        let sent = service
            .send(
                FeedbackSource::App,
                &sender,
                input("  It crashes.\r\nEvery time.\0 "),
                Some(png()),
            )
            .await
            .unwrap();
        let details = service.details(&viewer, sent.id).await.unwrap();

        let feedback = details.feedback;
        assert_eq!(feedback.message, "It crashes.\nEvery time.");
        assert_eq!(feedback.category, FeedbackCategory::Bug);
        assert_eq!(feedback.status, FeedbackStatus::New);
        assert_eq!(feedback.answer_to(), Some("ada@example.com"));
        assert_eq!(
            feedback.device.summary(),
            "Pixel 9 · Android 15 · 1.2.0 (12)"
        );
        assert_eq!(feedback.device.locale.map(|text| text.len()), Some(100));
        let url = details.screenshot_url.unwrap();
        assert!(url.starts_with("/files/private/") && url.contains("sig="));
    }

    #[tokio::test]
    async fn every_problem_is_reported_and_none_counts_towards_the_limit() {
        let fakes = InMemory::new();
        let service = fakes.feedback_service();
        let sender = install();
        let text_file = Screenshot {
            original_name: "a.png".into(),
            bytes: b"not a picture".to_vec(),
        };

        let bad = FeedbackInput {
            category: "rant".into(),
            message: " hi ".into(),
            email: "nope".into(),
            ..FeedbackInput::default()
        };
        let Err(AppError::Validation(fields)) =
            service.send(FeedbackSource::App, &sender, bad, None).await
        else {
            panic!("expected field errors");
        };
        for _ in 0..MAX_PER_SENDER {
            let not_an_image = service
                .send(
                    FeedbackSource::App,
                    &sender,
                    input("It crashes."),
                    Some(text_file.clone()),
                )
                .await;
            assert_eq!(not_an_image.unwrap_err().code(), "validation_error");
        }
        let sent = service
            .send(FeedbackSource::App, &sender, input("It crashes."), None)
            .await;

        assert_eq!(
            fields.keys().collect::<Vec<_>>(),
            ["category", "email", "message"]
        );
        assert!(sent.is_ok());
    }

    #[tokio::test]
    async fn the_website_needs_an_email_and_is_limited_by_it() {
        let fakes = InMemory::new();
        let service = fakes.feedback_service();
        let send = |email: &str, address: usize| {
            let service = &service;
            let input = FeedbackInput {
                email: email.into(),
                ..input("How do I start?")
            };
            let sender = Sender {
                address: Some(format!("203.0.113.{address}")),
                ..Sender::default()
            };
            async move {
                service
                    .send(FeedbackSource::Website, &sender, input, None)
                    .await
            }
        };

        let no_email = send(" ", 1).await;
        for address in 0..MAX_PER_SENDER {
            send("lin@example.com", address).await.unwrap();
        }
        let sixth = send("LIN@example.com", 99).await;
        let other = send("ada@example.com", 99).await;

        assert_eq!(no_email.unwrap_err().code(), "validation_error");
        assert_eq!(sixth.unwrap_err().code(), "too_many_requests");
        assert!(other.is_ok());
    }

    #[tokio::test]
    async fn one_sender_and_one_address_are_limited_per_hour() {
        let fakes = InMemory::new();
        let service = fakes.feedback_service();
        let send = |sender: Sender| {
            let service = &service;
            async move {
                service
                    .send(FeedbackSource::App, &sender, input("It crashes."), None)
                    .await
            }
        };
        let one = install();

        for _ in 0..MAX_PER_SENDER {
            send(one.clone()).await.unwrap();
        }
        let sixth = send(one.clone()).await;
        for _ in MAX_PER_SENDER..MAX_PER_ADDRESS {
            send(install()).await.unwrap();
        }
        let new_id_same_address = send(install()).await;
        fakes.clock.advance(Duration::minutes(61));
        let later = send(one).await;

        assert_eq!(sixth.unwrap_err().code(), "too_many_requests");
        assert_eq!(new_id_same_address.unwrap_err().code(), "too_many_requests");
        assert!(later.is_ok());
    }

    #[tokio::test]
    async fn admins_move_note_filter_and_delete() {
        let fakes = InMemory::new();
        let service = fakes.feedback_service();
        let owner = admin(&fakes, BuiltinRole::Owner).await;
        let viewer = admin(&fakes, BuiltinRole::Viewer).await;
        let sender = install();
        let sent = service
            .send(
                FeedbackSource::App,
                &sender,
                input("It crashes."),
                Some(png()),
            )
            .await
            .unwrap();
        let praise = FeedbackInput {
            category: "praise".into(),
            ..input("Lovely app")
        };
        service
            .send(FeedbackSource::App, &sender, praise, None)
            .await
            .unwrap();

        service
            .set_status(&owner, sent.id, FeedbackStatus::InProgress)
            .await
            .unwrap();
        service
            .add_note(&owner, sent.id, " Seen on tablets ")
            .await
            .unwrap();
        let empty_note = service.add_note(&owner, sent.id, "  ").await;
        let refused = [
            service
                .set_status(&viewer, sent.id, FeedbackStatus::Resolved)
                .await,
            service.add_note(&viewer, sent.id, "Hi").await,
            service.delete(&viewer, sent.id).await,
        ];
        let details = service.details(&viewer, sent.id).await.unwrap();
        let by_note = FeedbackFilter {
            search: Some("TABLETS".into()),
            ..FeedbackFilter::default()
        };
        let new_praise = FeedbackFilter {
            status: Some(FeedbackStatus::New),
            category: Some(FeedbackCategory::Praise),
            search: None,
        };
        let page = PageRequest::default();
        let noted = service.list(&viewer, &by_note, &page).await.unwrap();
        let praised = service.list(&viewer, &new_praise, &page).await.unwrap();
        let counts = service.counts(&viewer).await.unwrap();
        service.delete(&owner, sent.id).await.unwrap();
        let gone = service.details(&owner, sent.id).await;

        assert_eq!(details.feedback.status, FeedbackStatus::InProgress);
        assert_eq!(
            details.feedback.status_changed_by.as_deref(),
            Some("owner@example.com")
        );
        assert_eq!(details.notes[0].text, "Seen on tablets");
        assert_eq!(details.notes[0].author, "owner@example.com");
        assert_eq!(empty_note.unwrap_err().code(), "validation_error");
        for result in refused {
            assert_eq!(result.unwrap_err().code(), "forbidden");
        }
        assert_eq!(noted.items.len(), 1);
        assert_eq!(noted.items[0].id, sent.id);
        assert_eq!(praised.items[0].message, "Lovely app");
        assert_eq!(counts.map(|(_, count)| count), [1, 1, 0, 0]);
        assert_eq!(gone.unwrap_err().code(), "not_found");
        let file = fakes
            .files_service()
            .find(sent.screenshot_id.unwrap())
            .await
            .unwrap();
        assert_eq!(file, None, "the screenshot goes with it");
    }

    #[tokio::test]
    async fn feedback_of_a_deleted_account_is_deleted() {
        let fakes = InMemory::new();
        let service = fakes.feedback_service();
        let user = fakes.add_user("ada@example.com", None);
        let signed_in = Sender {
            user_id: Some(user.id),
            ..install()
        };
        for sender in [signed_in, install()] {
            service
                .send(
                    FeedbackSource::App,
                    &sender,
                    input("It crashes."),
                    Some(png()),
                )
                .await
                .unwrap();
        }

        let before = service.delete_orphans().await.unwrap();
        fakes.accounts.delete(user.id).await.unwrap();
        let after = service.delete_orphans().await.unwrap();

        let left = fakes.feedback.all();
        assert_eq!((before, after), (0, 1));
        assert_eq!(left.len(), 1);
        assert!(!left[0].from_account, "anonymous feedback stays");
    }
}
