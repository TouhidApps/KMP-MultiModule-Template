use app_core::error::AppResult;
use app_domain::files::{FileRepository, StoredFile, Uploader, Visibility};
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use sqlx::{FromRow, PgPool};
use uuid::Uuid;

use super::db_error;

macro_rules! select_file {
    ($($rest:tt)*) => {
        concat!(
            "SELECT id, key, visibility, content_type, original_name, size_bytes, width, \
             height, sha256, admin_id, user_id, created_at FROM files ",
            $($rest)*
        )
    };
}

#[derive(Debug, Clone)]
pub struct PgFileRepository {
    pool: PgPool,
}

impl PgFileRepository {
    #[must_use]
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

/// A `files` row; also read by the media library's join.
#[derive(FromRow)]
pub(super) struct FileRow {
    pub(super) id: Uuid,
    pub(super) key: String,
    pub(super) visibility: String,
    pub(super) content_type: String,
    pub(super) original_name: String,
    pub(super) size_bytes: i64,
    pub(super) width: Option<i32>,
    pub(super) height: Option<i32>,
    pub(super) sha256: String,
    pub(super) admin_id: Option<Uuid>,
    pub(super) user_id: Option<Uuid>,
    pub(super) created_at: DateTime<Utc>,
}

impl From<FileRow> for StoredFile {
    fn from(row: FileRow) -> Self {
        let uploaded_by = match (row.admin_id, row.user_id) {
            (Some(id), _) => Uploader::Admin(id),
            (None, Some(id)) => Uploader::AppUser(id),
            (None, None) => Uploader::System,
        };
        Self {
            id: row.id,
            key: row.key,
            // The CHECK constraint allows only these two values.
            visibility: Visibility::parse(&row.visibility).unwrap_or(Visibility::Private),
            content_type: row.content_type,
            original_name: row.original_name,
            size_bytes: row.size_bytes,
            width: row.width,
            height: row.height,
            sha256: row.sha256,
            uploaded_by,
            created_at: row.created_at,
        }
    }
}

#[async_trait]
impl FileRepository for PgFileRepository {
    async fn insert(&self, file: &StoredFile) -> AppResult<()> {
        let (admin_id, user_id) = match file.uploaded_by {
            Uploader::Admin(id) => (Some(id), None),
            Uploader::AppUser(id) => (None, Some(id)),
            Uploader::System => (None, None),
        };
        sqlx::query(
            "INSERT INTO files (id, key, visibility, content_type, original_name, size_bytes, \
             width, height, sha256, admin_id, user_id, created_at) \
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12)",
        )
        .bind(file.id)
        .bind(&file.key)
        .bind(file.visibility.as_str())
        .bind(&file.content_type)
        .bind(&file.original_name)
        .bind(file.size_bytes)
        .bind(file.width)
        .bind(file.height)
        .bind(&file.sha256)
        .bind(admin_id)
        .bind(user_id)
        .bind(file.created_at)
        .execute(&self.pool)
        .await
        .map_err(db_error)?;
        Ok(())
    }

    async fn find(&self, id: Uuid) -> AppResult<Option<StoredFile>> {
        let row: Option<FileRow> = sqlx::query_as(select_file!("WHERE id = $1"))
            .bind(id)
            .fetch_optional(&self.pool)
            .await
            .map_err(db_error)?;
        Ok(row.map(Into::into))
    }

    async fn find_by_key(&self, key: &str) -> AppResult<Option<StoredFile>> {
        let row: Option<FileRow> = sqlx::query_as(select_file!("WHERE key = $1"))
            .bind(key)
            .fetch_optional(&self.pool)
            .await
            .map_err(db_error)?;
        Ok(row.map(Into::into))
    }

    async fn delete(&self, id: Uuid) -> AppResult<()> {
        sqlx::query("DELETE FROM files WHERE id = $1")
            .bind(id)
            .execute(&self.pool)
            .await
            .map_err(db_error)?;
        Ok(())
    }
}
