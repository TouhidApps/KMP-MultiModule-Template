//! Uploaded files: type and size checks, storage, signed URLs.
//!
//! A shared service, not a sidebar module: features (media library, avatars,
//! feedback screenshots, backups) call [`FilesService`] with their own
//! [`UploadPolicy`]. See `docs/features/files.md`.

mod model;
mod repository;
mod service;
mod signing;

#[cfg(test)]
pub(crate) use model::samples;
pub use model::{
    FileKind, MAX_NAME_CHARS, PUBLIC_FILES_PREFIX, StoredFile, UploadPolicy, Uploader, Visibility,
    clean_file_name, image_size, is_library_path, is_valid_key,
};
pub use repository::{FileRepository, FileStorage};
pub use service::{Access, FilesService, OpenedFile, SIGNED_URL_MINUTES, Upload, content_hash};
pub use signing::UrlSigner;
