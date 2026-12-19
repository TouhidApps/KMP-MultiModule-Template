use app_core::{
    error::{AppError, AppResult},
    pagination::{Page, PageRequest},
};
use app_domain::{
    files::StoredFile,
    media::{MediaFilter, MediaItem, MediaRepository, MediaUsage, MediaUse, UsedIn},
};
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use sqlx::{FromRow, PgPool};
use uuid::Uuid;

use super::{db_error, files::FileRow, to_i32, to_u32};

#[derive(Debug, Clone)]
pub struct PgMediaRepository {
    pool: PgPool,
}

impl PgMediaRepository {
    #[must_use]
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

/// `media_items` joined with its file.
macro_rules! select_media {
    ($($rest:tt)*) => {
        concat!(
            "SELECT f.id, f.key, f.visibility, f.content_type, f.original_name, f.size_bytes, \
             f.width, f.height, f.sha256, f.admin_id, f.user_id, f.created_at, \
             m.title, m.alt_text, m.revision, m.updated_at, m.updated_by \
             FROM media_items m JOIN files f ON f.id = m.file_id ",
            $($rest)*
        )
    };
}

#[derive(FromRow)]
struct MediaRow {
    #[sqlx(flatten)]
    file: FileRow,
    title: String,
    alt_text: String,
    revision: i32,
    updated_at: DateTime<Utc>,
    updated_by: Option<Uuid>,
}

fn to_item(row: MediaRow) -> AppResult<MediaItem> {
    Ok(MediaItem {
        file: StoredFile::from(row.file),
        title: row.title,
        alt_text: row.alt_text,
        revision: to_u32(row.revision, "revision")?,
        updated_at: row.updated_at,
        updated_by: row.updated_by,
    })
}

/// `%text%` for `ILIKE … ESCAPE '\'`, with `%`, `_` and `\` taken literally.
fn like_pattern(text: &str) -> String {
    let escaped: String = text
        .chars()
        .flat_map(|c| match c {
            '%' | '_' | '\\' => vec!['\\', c],
            other => vec![other],
        })
        .collect();
    format!("%{escaped}%")
}

#[async_trait]
impl MediaRepository for PgMediaRepository {
    async fn list(&self, filter: &MediaFilter, page: &PageRequest) -> AppResult<Page<MediaItem>> {
        let rows: Vec<MediaRow> = sqlx::query_as(select_media!(
            "WHERE ($1::text IS NULL OR m.title ILIKE $1 ESCAPE '\\' \
                    OR f.original_name ILIKE $1 ESCAPE '\\') \
               AND ($2::timestamptz IS NULL OR (f.created_at, f.id) < ($2, $3)) \
             ORDER BY f.created_at DESC, f.id DESC \
             LIMIT $4"
        ))
        .bind(filter.search.as_deref().map(like_pattern))
        .bind(page.after.map(|cursor| cursor.created_at))
        .bind(page.after.map(|cursor| cursor.id))
        .bind(page.fetch_size())
        .fetch_all(&self.pool)
        .await
        .map_err(db_error)?;
        let items = rows
            .into_iter()
            .map(to_item)
            .collect::<AppResult<Vec<_>>>()?;
        Ok(Page::from_rows(items, page))
    }

    async fn get(&self, id: Uuid) -> AppResult<Option<MediaItem>> {
        let row: Option<MediaRow> = sqlx::query_as(select_media!("WHERE m.file_id = $1"))
            .bind(id)
            .fetch_optional(&self.pool)
            .await
            .map_err(db_error)?;
        row.map(to_item).transpose()
    }

    async fn find_by_hash(&self, sha256: &str) -> AppResult<Option<MediaItem>> {
        let row: Option<MediaRow> = sqlx::query_as(select_media!(
            "WHERE f.sha256 = $1 ORDER BY f.created_at LIMIT 1"
        ))
        .bind(sha256)
        .fetch_optional(&self.pool)
        .await
        .map_err(db_error)?;
        row.map(to_item).transpose()
    }

    async fn insert(&self, item: &MediaItem) -> AppResult<()> {
        sqlx::query(
            "INSERT INTO media_items (file_id, title, alt_text, revision, updated_at, updated_by) \
             VALUES ($1, $2, $3, $4, $5, $6)",
        )
        .bind(item.id())
        .bind(&item.title)
        .bind(&item.alt_text)
        .bind(to_i32(item.revision, "revision")?)
        .bind(item.updated_at)
        .bind(item.updated_by)
        .execute(&self.pool)
        .await
        .map_err(db_error)?;
        Ok(())
    }

    async fn update(&self, item: &MediaItem) -> AppResult<bool> {
        let result = sqlx::query(
            "UPDATE media_items \
             SET title = $2, alt_text = $3, revision = $4, updated_at = $5, updated_by = $6 \
             WHERE file_id = $1 AND revision = $4 - 1",
        )
        .bind(item.id())
        .bind(&item.title)
        .bind(&item.alt_text)
        .bind(to_i32(item.revision, "revision")?)
        .bind(item.updated_at)
        .bind(item.updated_by)
        .execute(&self.pool)
        .await
        .map_err(db_error)?;
        Ok(result.rows_affected() == 1)
    }

    async fn delete(&self, id: Uuid) -> AppResult<bool> {
        let result = sqlx::query("DELETE FROM media_items WHERE file_id = $1")
            .bind(id)
            .execute(&self.pool)
            .await
            .map_err(db_error)?;
        Ok(result.rows_affected() == 1)
    }
}

/// Finds a library path in the content tables. Translated fields are
/// searched as JSON text, every language at once; labels are in the
/// default language.
#[derive(Debug, Clone)]
pub struct PgMediaUsage {
    pool: PgPool,
    default_locale: String,
}

impl PgMediaUsage {
    #[must_use]
    pub fn new(pool: PgPool, default_locale: &str) -> Self {
        Self {
            pool,
            default_locale: default_locale.to_owned(),
        }
    }
}

#[async_trait]
impl MediaUsage for PgMediaUsage {
    async fn uses_of(&self, path: &str) -> AppResult<Vec<MediaUse>> {
        let rows: Vec<(String, Uuid, Option<String>)> = sqlx::query_as(
            "SELECT 'page', id, title ->> $2 FROM pages
              WHERE strpos(body::text, $1) > 0 OR strpos(description::text, $1) > 0
             UNION ALL
             SELECT 'faq', id, question ->> $2 FROM faqs WHERE strpos(answer::text, $1) > 0
             UNION ALL
             SELECT 'legal', id, title ->> $2 FROM legal_versions WHERE strpos(body::text, $1) > 0
             UNION ALL
             SELECT 'notice', id, title ->> $2 FROM notices
              WHERE image_url = $1 OR strpos(body::text, $1) > 0
             UNION ALL
             SELECT 'banner', id, title ->> $2 FROM banners WHERE strpos(image_url::text, $1) > 0
             UNION ALL
             SELECT 'landing', $3, 'Landing page' FROM landing_page
              WHERE content ->> 'hero_image_url' = $1 OR content ->> 'share_image_url' = $1
                 OR content -> 'screenshots' @> jsonb_build_array(jsonb_build_object('image_url', $1::text))
                 OR content -> 'details' @> jsonb_build_array(jsonb_build_object('image_url', $1::text))",
        )
        .bind(path)
        .bind(&self.default_locale)
        .bind(Uuid::nil())
        .fetch_all(&self.pool)
        .await
        .map_err(db_error)?;
        rows.into_iter()
            .map(|(kind, id, label)| {
                let used_in = match kind.as_str() {
                    "page" => UsedIn::Page,
                    "faq" => UsedIn::Faq,
                    "legal" => UsedIn::Legal,
                    "notice" => UsedIn::Notice,
                    "banner" => UsedIn::Banner,
                    "landing" => UsedIn::Landing,
                    other => return Err(AppError::internal(format!("unknown use `{other}`"))),
                };
                Ok(MediaUse {
                    used_in,
                    id,
                    label: label.unwrap_or_default(),
                })
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::like_pattern;

    #[test]
    fn search_text_is_taken_literally() {
        assert_eq!(like_pattern("eid"), "%eid%");
        assert_eq!(like_pattern("50%_off\\"), "%50\\%\\_off\\\\%");
    }
}
