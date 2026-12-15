use std::sync::Arc;

use app_core::{
    clock::Clock,
    error::{AppError, AppResult},
    pagination::{Page, PageRequest},
};
use uuid::Uuid;

use super::{
    model::{
        MAX_FILES_PER_UPLOAD, MediaEdit, MediaFilter, MediaItem, MediaUse, NewImage, UploadResult,
        default_title,
    },
    permissions::MANAGE,
    repository::{MediaRepository, MediaUsage},
};
use crate::{
    audit::{AuditAction, AuditService},
    files::{FilesService, Upload, UploadPolicy, Uploader, Visibility, content_hash},
    shared::Actor,
};

/// Returned as `Conflict` when the image was saved by someone else after
/// the admin opened it.
pub const EDITED_ELSEWHERE: &str =
    "Someone else saved this image while you were editing. Reload and try again.";

/// The `Conflict` message for deleting an image that is in use.
#[must_use]
pub fn in_use_message(uses: usize) -> String {
    let places = if uses == 1 {
        "1 place"
    } else {
        &format!("{uses} places")
    };
    format!("This image is used in {places}. Remove it there first, then delete it.")
}

pub struct MediaService {
    repository: Arc<dyn MediaRepository>,
    usage: Arc<dyn MediaUsage>,
    files: Arc<FilesService>,
    audit: Arc<AuditService>,
    clock: Arc<dyn Clock>,
}

impl MediaService {
    pub fn new(
        repository: Arc<dyn MediaRepository>,
        usage: Arc<dyn MediaUsage>,
        files: Arc<FilesService>,
        audit: Arc<AuditService>,
        clock: Arc<dyn Clock>,
    ) -> Self {
        Self {
            repository,
            usage,
            files,
            audit,
            clock,
        }
    }

    /// Newest first.
    pub async fn list(
        &self,
        filter: &MediaFilter,
        page: &PageRequest,
    ) -> AppResult<Page<MediaItem>> {
        self.repository.list(filter, page).await
    }

    pub async fn get(&self, id: Uuid) -> AppResult<MediaItem> {
        self.repository.get(id).await?.ok_or(AppError::NotFound)
    }

    /// Where the image is used, by kind then title.
    pub async fn uses(&self, item: &MediaItem) -> AppResult<Vec<MediaUse>> {
        let mut uses = self.usage.uses_of(&item.path()).await?;
        uses.sort_by(|a, b| (a.used_in, &a.label).cmp(&(b.used_in, &b.label)));
        Ok(uses)
    }

    /// Adds each image unless the same bytes are already in the library.
    /// One refused file doesn't stop the others. More than
    /// [`MAX_FILES_PER_UPLOAD`] files, or none, is a `files` field error.
    pub async fn upload(
        &self,
        actor: &Actor,
        images: Vec<NewImage>,
    ) -> AppResult<Vec<UploadResult>> {
        actor.require(MANAGE)?;
        if images.is_empty() {
            return Err(AppError::field("files", "Choose one or more images."));
        }
        if images.len() > MAX_FILES_PER_UPLOAD {
            return Err(AppError::field(
                "files",
                &format!("Upload at most {MAX_FILES_PER_UPLOAD} files at once."),
            ));
        }
        let mut results = Vec::with_capacity(images.len());
        for image in images {
            results.push(self.upload_one(actor, image).await?);
        }
        Ok(results)
    }

    async fn upload_one(&self, actor: &Actor, image: NewImage) -> AppResult<UploadResult> {
        let name = image.original_name.clone();
        if let Some(existing) = self
            .repository
            .find_by_hash(&content_hash(&image.bytes))
            .await?
        {
            return Ok(UploadResult::AlreadyInLibrary { name, existing });
        }

        let stored = self
            .files
            .upload(
                Uploader::Admin(actor.admin_id),
                Upload {
                    original_name: image.original_name,
                    bytes: image.bytes,
                    visibility: Visibility::Public,
                },
                &UploadPolicy::IMAGES,
                "files",
            )
            .await;
        let file = match stored {
            Ok(file) => file,
            Err(AppError::Validation(fields)) => {
                let problem = fields
                    .into_values()
                    .flatten()
                    .next()
                    .unwrap_or_else(|| "Not an accepted image.".into());
                return Ok(UploadResult::Refused { name, problem });
            }
            Err(error) => return Err(error),
        };
        let item = MediaItem {
            title: default_title(&file.original_name),
            alt_text: String::new(),
            revision: 1,
            updated_at: file.created_at,
            updated_by: Some(actor.admin_id),
            file,
        };
        if let Err(error) = self.repository.insert(&item).await {
            // Don't leave a file the library can't show.
            let _ = self.files.delete(item.id()).await;
            return Err(error);
        }
        self.audit
            .record(actor, AuditAction::MediaUploaded, Some(target(&item)))
            .await?;
        Ok(UploadResult::Added(item))
    }

    /// Saves title and alt text over the image as it was at `revision`.
    pub async fn update(
        &self,
        actor: &Actor,
        id: Uuid,
        revision: u32,
        edit: MediaEdit,
    ) -> AppResult<MediaItem> {
        actor.require(MANAGE)?;
        let edit = edit.validate()?;
        let current = self.get(id).await?;
        if current.revision != revision {
            return Err(AppError::Conflict(EDITED_ELSEWHERE.into()));
        }
        let item = MediaItem {
            title: edit.title,
            alt_text: edit.alt_text,
            revision: revision + 1,
            updated_at: self.clock.now(),
            updated_by: Some(actor.admin_id),
            ..current
        };
        if !self.repository.update(&item).await? {
            return Err(AppError::Conflict(EDITED_ELSEWHERE.into()));
        }
        self.audit
            .record(actor, AuditAction::MediaUpdated, Some(target(&item)))
            .await?;
        Ok(item)
    }

    /// Deletes an unused image and its file. An image in use is a
    /// `Conflict`: deleting it would break the content that shows it.
    pub async fn delete(&self, actor: &Actor, id: Uuid) -> AppResult<()> {
        actor.require(MANAGE)?;
        let item = self.get(id).await?;
        let uses = self.uses(&item).await?;
        if !uses.is_empty() {
            return Err(AppError::Conflict(in_use_message(uses.len())));
        }
        if !self.repository.delete(id).await? {
            return Err(AppError::NotFound);
        }
        self.files.delete(id).await?;
        self.audit
            .record(actor, AuditAction::MediaDeleted, Some(target(&item)))
            .await?;
        Ok(())
    }
}

/// `media:"Summer sale" (PNG, 1200 × 500)` for the audit log.
fn target(item: &MediaItem) -> String {
    let dimensions = item.dimensions();
    if dimensions.is_empty() {
        format!("media:\"{}\" ({})", item.title, item.format())
    } else {
        format!("media:\"{}\" ({}, {dimensions})", item.title, item.format())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        access::BuiltinRole,
        auth::AdminStatus,
        files::samples::{pdf, png},
        media::{UsedIn, model::MediaUse},
        testing::InMemory,
    };

    async fn owner(fakes: &InMemory) -> Actor {
        fakes
            .add_admin("owner@example.com", AdminStatus::Active)
            .await
            .actor()
    }

    fn image(name: &str, bytes: Vec<u8>) -> NewImage {
        NewImage {
            original_name: name.into(),
            bytes,
        }
    }

    #[tokio::test]
    async fn uploads_add_images_skip_copies_and_refuse_other_files() {
        let fakes = InMemory::new();
        let service = fakes.media_service();
        let owner = owner(&fakes).await;

        let results = service
            .upload(
                &owner,
                vec![
                    image("summer-sale.png", png(1200, 500)),
                    image("copy.png", png(1200, 500)),
                    image("terms.pdf", pdf()),
                ],
            )
            .await
            .unwrap();

        let UploadResult::Added(added) = &results[0] else {
            panic!("{results:?}");
        };
        assert_eq!(added.title, "summer sale");
        assert_eq!(added.dimensions(), "1200 × 500");
        assert!(
            matches!(&results[1], UploadResult::AlreadyInLibrary { name, existing } if name == "copy.png" && existing.id() == added.id())
        );
        assert!(
            matches!(&results[2], UploadResult::Refused { name, problem } if name == "terms.pdf" && problem.contains("PNG"))
        );
        let page = service
            .list(&MediaFilter::default(), &PageRequest::default())
            .await
            .unwrap();
        assert_eq!(page.items.len(), 1);
        assert_eq!(
            fakes
                .files_service()
                .find(added.id())
                .await
                .unwrap()
                .as_ref(),
            Some(&added.file)
        );
    }

    #[tokio::test]
    async fn an_upload_has_one_to_ten_files() {
        let fakes = InMemory::new();
        let service = fakes.media_service();
        let owner = owner(&fakes).await;

        let none = service.upload(&owner, Vec::new()).await;
        let many = service
            .upload(
                &owner,
                (0..=10u32)
                    .map(|n| image("a.png", png(10 + n, 10)))
                    .collect(),
            )
            .await;

        assert!(matches!(none, Err(AppError::Validation(f)) if f.contains_key("files")));
        assert!(
            matches!(many, Err(AppError::Validation(f)) if f["files"][0].contains("at most 10"))
        );
    }

    #[tokio::test]
    async fn edits_check_the_revision() {
        let fakes = InMemory::new();
        let service = fakes.media_service();
        let owner = owner(&fakes).await;
        let results = service
            .upload(&owner, vec![image("logo.png", png(64, 64))])
            .await
            .unwrap();
        let UploadResult::Added(logo) = &results[0] else {
            panic!()
        };
        let edit = |title: &str| MediaEdit {
            title: title.into(),
            alt_text: "Our logo".into(),
        };

        let saved = service
            .update(&owner, logo.id(), 1, edit("Logo"))
            .await
            .unwrap();
        let stale = service.update(&owner, logo.id(), 1, edit("Lost")).await;

        assert_eq!((saved.title.as_str(), saved.revision), ("Logo", 2));
        assert_eq!(saved.markdown(), format!("![Our logo]({})", logo.path()));
        assert!(matches!(stale, Err(AppError::Conflict(m)) if m == EDITED_ELSEWHERE));
    }

    #[tokio::test]
    async fn images_in_use_cannot_be_deleted() {
        let fakes = InMemory::new();
        let service = fakes.media_service();
        let owner = owner(&fakes).await;
        let results = service
            .upload(
                &owner,
                vec![
                    image("used.png", png(64, 64)),
                    image("free.png", png(32, 32)),
                ],
            )
            .await
            .unwrap();
        let (UploadResult::Added(used), UploadResult::Added(free)) = (&results[0], &results[1])
        else {
            panic!()
        };
        fakes.media_usage.set(
            &used.path(),
            vec![MediaUse {
                used_in: UsedIn::Banner,
                id: Uuid::nil(),
                label: "Summer sale".into(),
            }],
        );

        let refused = service.delete(&owner, used.id()).await;
        service.delete(&owner, free.id()).await.unwrap();

        assert!(matches!(refused, Err(AppError::Conflict(m)) if m.contains("used in 1 place")));
        assert_eq!(service.uses(used).await.unwrap().len(), 1);
        assert!(matches!(
            service.get(free.id()).await,
            Err(AppError::NotFound)
        ));
        assert_eq!(
            fakes.files_service().find(free.id()).await.unwrap(),
            None,
            "the file goes too"
        );
    }

    #[tokio::test]
    async fn only_managers_change_the_library() {
        let fakes = InMemory::new();
        let service = fakes.media_service();
        let viewer = fakes
            .add_admin_with_role("viewer@example.com", BuiltinRole::Viewer)
            .await
            .actor();

        let upload = service
            .upload(&viewer, vec![image("a.png", png(8, 8))])
            .await;
        let delete = service.delete(&viewer, Uuid::now_v7()).await;

        assert!(matches!(upload, Err(AppError::Forbidden)));
        assert!(matches!(delete, Err(AppError::Forbidden)));
    }
}
