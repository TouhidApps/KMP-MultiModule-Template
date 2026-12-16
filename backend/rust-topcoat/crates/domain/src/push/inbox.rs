//! The app's notification list (roadmap 3.3): the latest pushes that reached
//! the person or the install, whether each was read, and the unread count
//! for the badge.

use app_core::error::{AppError, AppResult};
use app_core::locale::Localized;
use chrono::{DateTime, Utc};
use uuid::Uuid;

use super::{model::PushAction, service::PushService};

/// Notifications in the list; older ones stay on the server only.
pub const INBOX_LIMIT: usize = 30;
/// Ids in one "mark read" call.
pub const MAX_READ_PER_CALL: usize = 50;

/// Whose list it is.
///
/// - A push for everyone (or a platform, a language, …) shows on every
///   install it was sent to, and on the other installs of the user who was
///   signed in there when it was sent.
/// - A push aimed at **one user** shows to that user only, so a phone that
///   changes hands never shows the last owner's messages.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InboxReader {
    pub installation_id: Option<Uuid>,
    /// The signed-in user.
    pub user_id: Option<Uuid>,
}

/// One notification in the list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InboxItem {
    pub push_id: Uuid,
    pub title: Localized,
    pub body: Localized,
    /// `https://…` or a media library path.
    pub image_url: Option<String>,
    pub action: PushAction,
    pub sent_at: DateTime<Utc>,
    /// Read on any of the reader's devices; a tap counts as reading.
    pub read_at: Option<DateTime<Utc>>,
}

/// Unread items in a list: the badge never counts what the list can't show.
#[must_use]
pub fn unread(items: &[InboxItem]) -> usize {
    items.iter().filter(|item| item.read_at.is_none()).count()
}

impl PushService {
    /// The latest [`INBOX_LIMIT`], newest first.
    pub async fn inbox(&self, reader: &InboxReader) -> AppResult<Vec<InboxItem>> {
        check(reader)?;
        self.repository.inbox(reader, INBOX_LIMIT).await
    }

    /// Marks these read and returns the new unread count. Ids that are not
    /// in the reader's list are ignored; the first read time is kept.
    pub async fn mark_read(&self, reader: &InboxReader, push_ids: &[Uuid]) -> AppResult<usize> {
        check(reader)?;
        if push_ids.len() > MAX_READ_PER_CALL {
            return Err(AppError::field(
                "pushIds",
                &format!("Send at most {MAX_READ_PER_CALL} ids at once."),
            ));
        }
        self.repository
            .mark_read(reader, Some(push_ids), self.now())
            .await?;
        Ok(unread(&self.inbox(reader).await?))
    }

    /// Marks everything read, older than the list too.
    pub async fn mark_all_read(&self, reader: &InboxReader) -> AppResult<usize> {
        check(reader)?;
        self.repository.mark_read(reader, None, self.now()).await?;
        Ok(unread(&self.inbox(reader).await?))
    }
}

fn check(reader: &InboxReader) -> AppResult<()> {
    if reader.installation_id.is_none() && reader.user_id.is_none() {
        return Err(AppError::field(
            "installationId",
            "Send the X-Installation-Id header, or sign in.",
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        app_status::Platform,
        auth::AdminStatus,
        devices::DeviceCheckIn,
        push::{PushEvent, PushEventKind, PushInput},
        shared::Actor,
        testing::InMemory,
    };

    async fn check_in(fakes: &InMemory, installation_id: Uuid, user_id: Option<Uuid>) {
        fakes
            .devices_service()
            .check_in(
                DeviceCheckIn {
                    installation_id,
                    platform: Platform::Android,
                    app_version: "1.0.0".into(),
                    build: 1,
                    os_version: None,
                    model: None,
                    locale: None,
                    push_token: Some(format!("token-{installation_id}")),
                    test_build: false,
                },
                user_id,
            )
            .await
            .unwrap();
    }

    /// Writes a push and runs its send job.
    async fn send(fakes: &InMemory, owner: &Actor, title: &str, user_email: &str) -> Uuid {
        let service = fakes.push_service();
        let push = service
            .create(
                owner,
                PushInput {
                    title: Localized::new().with("en", title),
                    body: Localized::new().with("en", "Text"),
                    action: "default".into(),
                    user_email: user_email.into(),
                    ..PushInput::default()
                },
            )
            .await
            .unwrap();
        service.send(owner, push.id, push.revision).await.unwrap();
        service.run_send(push.id).await.unwrap();
        fakes.clock.advance(chrono::Duration::minutes(1));
        push.id
    }

    fn ids(items: &[InboxItem]) -> Vec<Uuid> {
        items.iter().map(|item| item.push_id).collect()
    }

    #[tokio::test]
    async fn a_users_list_follows_them_and_personal_pushes_stay_theirs() {
        let fakes = InMemory::new();
        let service = fakes.push_service();
        let owner = fakes
            .add_admin("owner@example.com", AdminStatus::Active)
            .await
            .actor();
        let ada = fakes.add_user("ada@example.com", None);
        let bob = fakes.add_user("bob@example.com", None);
        let (phone, tablet) = (Uuid::now_v7(), Uuid::now_v7());
        check_in(&fakes, phone, Some(ada.id)).await;
        check_in(&fakes, tablet, Some(ada.id)).await;
        let everyone = send(&fakes, &owner, "For all", "").await;
        let personal = send(&fakes, &owner, "For Ada", "ada@example.com").await;
        // Ada's phone goes to Bob.
        check_in(&fakes, phone, Some(bob.id)).await;

        let reader = |installation_id, user: Option<Uuid>| InboxReader {
            installation_id,
            user_id: user,
        };
        let adas = service
            .inbox(&reader(Some(tablet), Some(ada.id)))
            .await
            .unwrap();
        let bobs = service
            .inbox(&reader(Some(phone), Some(bob.id)))
            .await
            .unwrap();
        let signed_out = service.inbox(&reader(Some(phone), None)).await.unwrap();
        let no_device = service.inbox(&reader(None, Some(ada.id))).await.unwrap();
        let stranger = service
            .inbox(&reader(Some(Uuid::now_v7()), None))
            .await
            .unwrap();
        let nobody = service.inbox(&reader(None, None)).await;

        assert_eq!(ids(&adas), [personal, everyone], "newest first, once each");
        assert_eq!(ids(&bobs), [everyone], "never Ada's own message");
        assert_eq!(ids(&signed_out), [everyone]);
        assert_eq!(ids(&no_device), [personal, everyone]);
        assert_eq!(ids(&stranger), [] as [Uuid; 0]);
        assert!(matches!(nobody, Err(AppError::Validation(_))));
    }

    #[tokio::test]
    async fn reading_is_shared_between_devices_and_is_not_opening() {
        let fakes = InMemory::new();
        let service = fakes.push_service();
        let owner = fakes
            .add_admin("owner@example.com", AdminStatus::Active)
            .await
            .actor();
        let ada = fakes.add_user("ada@example.com", None);
        let (phone, tablet) = (Uuid::now_v7(), Uuid::now_v7());
        check_in(&fakes, phone, Some(ada.id)).await;
        check_in(&fakes, tablet, Some(ada.id)).await;
        let first = send(&fakes, &owner, "One", "").await;
        let second = send(&fakes, &owner, "Two", "").await;
        let third = send(&fakes, &owner, "Three", "").await;
        let on = |installation_id| InboxReader {
            installation_id: Some(installation_id),
            user_id: Some(ada.id),
        };

        let after_one = service
            .mark_read(&on(phone), &[first, Uuid::now_v7()])
            .await
            .unwrap();
        let on_tablet = service.inbox(&on(tablet)).await.unwrap();
        service
            .record_events(
                phone,
                &[PushEvent {
                    push_id: second,
                    kind: PushEventKind::Opened,
                    at: service.now(),
                }],
            )
            .await
            .unwrap();
        let after_tap = unread(&service.inbox(&on(tablet)).await.unwrap());
        let after_all = service.mark_all_read(&on(tablet)).await.unwrap();
        let too_many = service
            .mark_read(&on(phone), &[first; MAX_READ_PER_CALL + 1])
            .await;

        assert_eq!(after_one, 2, "an unknown id is ignored");
        assert!(
            on_tablet
                .iter()
                .any(|item| item.push_id == first && item.read_at.is_some())
        );
        assert_eq!(after_tap, 1, "a tap reads it");
        assert_eq!(after_all, 0);
        assert!(matches!(too_many, Err(AppError::Validation(_))));
        let third = service.get(third).await.unwrap();
        assert_eq!(third.stats.total.opened, 0, "reading is not a tap");
    }
}
