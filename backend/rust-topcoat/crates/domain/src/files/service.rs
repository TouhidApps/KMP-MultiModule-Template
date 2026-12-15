use std::sync::Arc;

use app_core::{
    clock::Clock,
    error::{AppError, AppResult},
};
use chrono::{Datelike, Duration};
use sha2::{Digest, Sha256};
use uuid::Uuid;

use super::{
    FileRepository, FileStorage, StoredFile, UploadPolicy, Uploader, UrlSigner, Visibility,
    clean_file_name, is_valid_key,
};

/// How long a signed link to a private file works.
pub const SIGNED_URL_MINUTES: i64 = 15;

/// What a client sent.
#[derive(Debug, Clone)]
pub struct Upload {
    /// The name on the client's device; cleaned before it is stored.
    pub original_name: String,
    pub bytes: Vec<u8>,
    pub visibility: Visibility,
}

/// How a request may read a file.
#[derive(Debug, Clone, Default)]
pub struct Access<'a> {
    /// `expires` and `sig` from a signed URL, when present.
    pub signed: Option<(i64, &'a str)>,
}

/// A file ready to send.
#[derive(Debug, Clone)]
pub struct OpenedFile {
    pub file: StoredFile,
    pub bytes: Vec<u8>,
    /// Seconds the client may cache it: a year for public files (their URL
    /// never changes content), until the link expires for private ones.
    pub max_age: i64,
}

/// Stores and reads uploaded files. Features call [`Self::upload`] with their
/// [`UploadPolicy`], save the returned id, and show [`Self::url`].
pub struct FilesService {
    storage: Arc<dyn FileStorage>,
    repository: Arc<dyn FileRepository>,
    signer: UrlSigner,
    clock: Arc<dyn Clock>,
}

impl FilesService {
    pub fn new(
        storage: Arc<dyn FileStorage>,
        repository: Arc<dyn FileRepository>,
        signer: UrlSigner,
        clock: Arc<dyn Clock>,
    ) -> Self {
        Self {
            storage,
            repository,
            signer,
            clock,
        }
    }

    /// Checks `upload` against `policy`, stores it and records it. A rejected
    /// file is a validation error on `field`.
    pub async fn upload(
        &self,
        uploader: Uploader,
        upload: Upload,
        policy: &UploadPolicy,
        field: &str,
    ) -> AppResult<StoredFile> {
        let (kind, size) = policy
            .check(&upload.bytes)
            .map_err(|message| AppError::field(field, &message))?;
        let now = self.clock.now();
        let id = Uuid::now_v7();
        let key = format!(
            "{}/{:04}/{:02}/{id}.{}",
            upload.visibility.as_str(),
            now.year(),
            now.month(),
            kind.extension()
        );
        let to_i32 = |value: u32| i32::try_from(value).ok();
        let file = StoredFile {
            id,
            key,
            visibility: upload.visibility,
            content_type: kind.content_type().to_owned(),
            original_name: clean_file_name(&upload.original_name),
            size_bytes: i64::try_from(upload.bytes.len()).unwrap_or(i64::MAX),
            width: size.and_then(|(width, _)| to_i32(width)),
            height: size.and_then(|(_, height)| to_i32(height)),
            sha256: content_hash(&upload.bytes),
            uploaded_by: uploader,
            created_at: now,
        };

        self.storage
            .put(&file.key, upload.bytes, &file.content_type)
            .await?;
        if let Err(error) = self.repository.insert(&file).await {
            // Do not leave an object nobody can find.
            let _ = self.storage.delete(&file.key).await;
            return Err(error);
        }
        Ok(file)
    }

    /// The URL to show or send to the app. Private files get a signed URL
    /// that works for [`SIGNED_URL_MINUTES`]; create it when the page is
    /// rendered, never store it.
    #[must_use]
    pub fn url(&self, file: &StoredFile) -> String {
        match file.visibility {
            Visibility::Public => format!("/files/{}", file.key),
            Visibility::Private => {
                let expires = self.clock.now() + Duration::minutes(SIGNED_URL_MINUTES);
                format!(
                    "/files/{}?expires={}&sig={}",
                    file.key,
                    expires.timestamp(),
                    self.signer.sign(&file.key, expires)
                )
            }
        }
    }

    /// The file at `key` if `access` allows it. Anything else (bad key, no
    /// record, missing or expired signature) is `None`, so a response never
    /// tells whether a private file exists.
    pub async fn open(&self, key: &str, access: &Access<'_>) -> AppResult<Option<OpenedFile>> {
        if !is_valid_key(key) {
            return Ok(None);
        }
        let Some(file) = self.repository.find_by_key(key).await? else {
            return Ok(None);
        };
        let now = self.clock.now();
        let max_age = match file.visibility {
            Visibility::Public => 365 * 24 * 60 * 60,
            Visibility::Private => match access.signed {
                Some((expires, signature)) if self.signer.verify(key, expires, signature, now) => {
                    expires - now.timestamp()
                }
                _ => return Ok(None),
            },
        };
        // A record without bytes is a storage problem; answer as not found.
        let Some(bytes) = self.storage.get(key).await? else {
            return Ok(None);
        };
        Ok(Some(OpenedFile {
            file,
            bytes,
            max_age,
        }))
    }

    pub async fn find(&self, id: Uuid) -> AppResult<Option<StoredFile>> {
        self.repository.find(id).await
    }

    /// Removes the record, then the bytes.
    pub async fn delete(&self, id: Uuid) -> AppResult<()> {
        let file = self.repository.find(id).await?.ok_or(AppError::NotFound)?;
        self.repository.delete(id).await?;
        self.storage.delete(&file.key).await
    }
}

/// Hex SHA-256 of a file's content, as stored in [`StoredFile::sha256`]:
/// equal hashes mean the same bytes.
#[must_use]
pub fn content_hash(bytes: &[u8]) -> String {
    hex(&Sha256::digest(bytes))
}

fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write as _;
    bytes.iter().fold(String::new(), |mut out, byte| {
        let _ = write!(out, "{byte:02x}");
        out
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        files::samples::{pdf, png},
        testing::InMemory,
    };

    fn image(name: &str, visibility: Visibility) -> Upload {
        Upload {
            original_name: name.into(),
            bytes: png(64, 32),
            visibility,
        }
    }

    #[tokio::test]
    async fn uploads_are_checked_stored_and_recorded() {
        let fakes = InMemory::new();
        let files = fakes.files_service();
        let admin = Uuid::now_v7();

        let file = files
            .upload(
                Uploader::Admin(admin),
                image("C:\\me\\Logo.png", Visibility::Public),
                &UploadPolicy::IMAGES,
                "image",
            )
            .await
            .unwrap();

        assert!(file.key.starts_with("public/"));
        assert_eq!(file.key.rsplit_once('.').map(|(_, ext)| ext), Some("png"));
        assert_eq!(file.original_name, "Logo.png");
        assert_eq!((file.width, file.height), (Some(64), Some(32)));
        assert_eq!(file.sha256.len(), 64);
        assert_eq!(files.url(&file), format!("/files/{}", file.key));
        assert!(fakes.storage.contains(&file.key));
        assert_eq!(files.find(file.id).await.unwrap(), Some(file));
    }

    #[tokio::test]
    async fn rejected_files_are_field_errors_and_store_nothing() {
        let fakes = InMemory::new();
        let upload = Upload {
            original_name: "doc.pdf".into(),
            bytes: pdf(),
            visibility: Visibility::Public,
        };

        let error = fakes
            .files_service()
            .upload(Uploader::System, upload, &UploadPolicy::AVATAR, "photo")
            .await
            .unwrap_err();

        let AppError::Validation(fields) = error else {
            panic!("expected a validation error");
        };
        assert!(fields["photo"][0].contains("PNG, JPEG or WebP"));
        assert!(fakes.storage.is_empty());
    }

    #[tokio::test]
    async fn public_files_open_without_a_signature_private_ones_need_one() {
        let fakes = InMemory::new();
        let files = fakes.files_service();
        let public = files
            .upload(
                Uploader::System,
                image("a.png", Visibility::Public),
                &UploadPolicy::IMAGES,
                "f",
            )
            .await
            .unwrap();
        let private = files
            .upload(
                Uploader::System,
                image("b.png", Visibility::Private),
                &UploadPolicy::IMAGES,
                "f",
            )
            .await
            .unwrap();
        let url = files.url(&private);
        let query = url.split_once('?').unwrap().1;
        let expires: i64 = query
            .split('&')
            .find_map(|part| part.strip_prefix("expires="))
            .unwrap()
            .parse()
            .unwrap();
        let sig = query
            .split('&')
            .find_map(|part| part.strip_prefix("sig="))
            .unwrap();
        let signed = Access {
            signed: Some((expires, sig)),
        };

        let open_public = files.open(&public.key, &Access::default()).await.unwrap();
        let unsigned = files.open(&private.key, &Access::default()).await.unwrap();
        let opened = files.open(&private.key, &signed).await.unwrap().unwrap();
        fakes.clock.advance(Duration::minutes(SIGNED_URL_MINUTES));
        let after_expiry = files.open(&private.key, &signed).await.unwrap();

        assert_eq!(open_public.unwrap().max_age, 365 * 24 * 60 * 60);
        assert!(unsigned.is_none());
        assert_eq!(opened.bytes, png(64, 32));
        assert_eq!(opened.max_age, SIGNED_URL_MINUTES * 60);
        assert!(after_expiry.is_none());
        assert!(
            files
                .open("../../etc/passwd", &signed)
                .await
                .unwrap()
                .is_none()
        );
    }

    #[tokio::test]
    async fn deleting_removes_the_record_and_the_bytes() {
        let fakes = InMemory::new();
        let files = fakes.files_service();
        let file = files
            .upload(
                Uploader::System,
                image("a.png", Visibility::Public),
                &UploadPolicy::IMAGES,
                "f",
            )
            .await
            .unwrap();

        files.delete(file.id).await.unwrap();

        assert!(files.find(file.id).await.unwrap().is_none());
        assert!(fakes.storage.is_empty());
        assert_eq!(files.delete(file.id).await.unwrap_err().code(), "not_found");
    }
}
