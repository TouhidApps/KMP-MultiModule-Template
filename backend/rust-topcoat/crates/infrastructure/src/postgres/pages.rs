use app_core::{error::AppResult, locale::Localized};
use app_domain::pages::{MAX_PAGES, Page, PageRepository, PageSummary};
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use sqlx::{PgPool, types::Json};
use uuid::Uuid;

use super::{db_error, to_i32, to_u32};

#[derive(Debug, Clone)]
pub struct PgPageRepository {
    pool: PgPool,
}

impl PgPageRepository {
    #[must_use]
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

macro_rules! page_columns {
    () => {
        "id, slug, title, description, body, published, revision, created_at, updated_at, updated_by"
    };
}

type PageRow = (
    Uuid,
    String,
    Json<Localized>,
    Json<Localized>,
    Json<Localized>,
    bool,
    i32,
    DateTime<Utc>,
    DateTime<Utc>,
    Option<Uuid>,
);

type SummaryRow = (
    Uuid,
    String,
    Json<Localized>,
    Vec<String>,
    bool,
    DateTime<Utc>,
);

fn to_page(row: PageRow) -> AppResult<Page> {
    let (
        id,
        slug,
        title,
        description,
        body,
        published,
        revision,
        created_at,
        updated_at,
        updated_by,
    ) = row;
    Ok(Page {
        id,
        slug,
        title: title.0,
        description: description.0,
        body: body.0,
        published,
        revision: to_u32(revision, "revision")?,
        created_at,
        updated_at,
        updated_by,
    })
}

#[async_trait]
impl PageRepository for PgPageRepository {
    async fn list(&self) -> AppResult<Vec<PageSummary>> {
        let rows: Vec<SummaryRow> = sqlx::query_as(
            "SELECT id, slug, title, ARRAY(SELECT jsonb_object_keys(body) ORDER BY 1), published,
                    updated_at
             FROM pages ORDER BY slug LIMIT $1",
        )
        .bind(i64::from(MAX_PAGES))
        .fetch_all(&self.pool)
        .await
        .map_err(db_error)?;
        Ok(rows
            .into_iter()
            .map(
                |(id, slug, title, languages, published, updated_at)| PageSummary {
                    id,
                    slug,
                    title: title.0,
                    languages,
                    published,
                    updated_at,
                },
            )
            .collect())
    }

    async fn count(&self) -> AppResult<u32> {
        let (count,): (i64,) = sqlx::query_as("SELECT count(*) FROM pages")
            .fetch_one(&self.pool)
            .await
            .map_err(db_error)?;
        Ok(u32::try_from(count).unwrap_or(u32::MAX))
    }

    async fn get(&self, id: Uuid) -> AppResult<Option<Page>> {
        let row: Option<PageRow> = sqlx::query_as(concat!(
            "SELECT ",
            page_columns!(),
            " FROM pages WHERE id = $1"
        ))
        .bind(id)
        .fetch_optional(&self.pool)
        .await
        .map_err(db_error)?;
        row.map(to_page).transpose()
    }

    async fn by_slug(&self, slug: &str) -> AppResult<Option<Page>> {
        let row: Option<PageRow> = sqlx::query_as(concat!(
            "SELECT ",
            page_columns!(),
            " FROM pages WHERE slug = $1"
        ))
        .bind(slug)
        .fetch_optional(&self.pool)
        .await
        .map_err(db_error)?;
        row.map(to_page).transpose()
    }

    async fn insert(&self, page: &Page) -> AppResult<()> {
        sqlx::query(concat!(
            "INSERT INTO pages (",
            page_columns!(),
            ") VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)"
        ))
        .bind(page.id)
        .bind(&page.slug)
        .bind(Json(&page.title))
        .bind(Json(&page.description))
        .bind(Json(&page.body))
        .bind(page.published)
        .bind(to_i32(page.revision, "revision")?)
        .bind(page.created_at)
        .bind(page.updated_at)
        .bind(page.updated_by)
        .execute(&self.pool)
        .await
        .map_err(db_error)?;
        Ok(())
    }

    async fn update(&self, page: &Page) -> AppResult<bool> {
        let result = sqlx::query(
            "UPDATE pages
             SET slug = $2, title = $3, description = $4, body = $5, published = $6,
                 revision = $7, updated_at = $8, updated_by = $9
             WHERE id = $1 AND revision = $7 - 1",
        )
        .bind(page.id)
        .bind(&page.slug)
        .bind(Json(&page.title))
        .bind(Json(&page.description))
        .bind(Json(&page.body))
        .bind(page.published)
        .bind(to_i32(page.revision, "revision")?)
        .bind(page.updated_at)
        .bind(page.updated_by)
        .execute(&self.pool)
        .await
        .map_err(db_error)?;
        Ok(result.rows_affected() == 1)
    }

    async fn delete(&self, id: Uuid) -> AppResult<bool> {
        let result = sqlx::query("DELETE FROM pages WHERE id = $1")
            .bind(id)
            .execute(&self.pool)
            .await
            .map_err(db_error)?;
        Ok(result.rows_affected() == 1)
    }
}
