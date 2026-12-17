use app_core::error::AppResult;
use app_domain::landing::{Landing, LandingContent, LandingRepository};
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use sqlx::{PgPool, types::Json};
use uuid::Uuid;

use super::{db_error, to_i32, to_u32};

#[derive(Debug, Clone)]
pub struct PgLandingRepository {
    pool: PgPool,
}

impl PgLandingRepository {
    #[must_use]
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

#[async_trait]
impl LandingRepository for PgLandingRepository {
    async fn get(&self) -> AppResult<Option<Landing>> {
        let row: Option<(Json<LandingContent>, i32, DateTime<Utc>)> =
            sqlx::query_as("SELECT content, revision, updated_at FROM landing_page")
                .fetch_optional(&self.pool)
                .await
                .map_err(db_error)?;
        row.map(|(content, revision, updated_at)| {
            Ok(Landing {
                content: content.0,
                revision: to_u32(revision, "revision")?,
                updated_at: Some(updated_at),
            })
        })
        .transpose()
    }

    async fn save(&self, landing: &Landing, by: Uuid) -> AppResult<bool> {
        // The first save inserts the row; if it exists by then, nothing is
        // changed, like any save from an old revision.
        let sql = if landing.revision == 1 {
            "INSERT INTO landing_page (content, revision, updated_at, updated_by)
             VALUES ($1, $2, $3, $4) ON CONFLICT DO NOTHING"
        } else {
            "UPDATE landing_page
             SET content = $1, revision = $2, updated_at = $3, updated_by = $4
             WHERE revision = $2 - 1"
        };
        let result = sqlx::query(sql)
            .bind(Json(&landing.content))
            .bind(to_i32(landing.revision, "revision")?)
            .bind(landing.updated_at)
            .bind(by)
            .execute(&self.pool)
            .await
            .map_err(db_error)?;
        Ok(result.rows_affected() == 1)
    }
}
