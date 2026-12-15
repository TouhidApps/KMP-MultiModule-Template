use app_core::{
    error::{AppError, AppResult},
    locale::Localized,
};
use app_domain::legal::{
    AcceptanceCount, AcceptanceSource, LegalAcceptance, LegalDocType, LegalRepository, LegalVersion,
};
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use sqlx::{PgPool, types::Json};
use uuid::Uuid;

use super::{db_error, to_i32, to_u32};

#[derive(Debug, Clone)]
pub struct PgLegalRepository {
    pool: PgPool,
}

impl PgLegalRepository {
    #[must_use]
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

macro_rules! version_columns {
    () => {
        "id, doc_type, version, title, body, change_summary, requires_acceptance, effective_at,
         published_at, published_by, revision, created_at, updated_at"
    };
}

type VersionRow = (
    Uuid,
    String,
    i32,
    Json<Localized>,
    Json<Localized>,
    Json<Localized>,
    bool,
    Option<DateTime<Utc>>,
    Option<DateTime<Utc>>,
    Option<Uuid>,
    i32,
    DateTime<Utc>,
    DateTime<Utc>,
);

fn to_version(row: VersionRow) -> AppResult<LegalVersion> {
    let (
        id,
        doc_type,
        version,
        title,
        body,
        change_summary,
        requires_acceptance,
        effective_at,
        published_at,
        published_by,
        revision,
        created_at,
        updated_at,
    ) = row;
    Ok(LegalVersion {
        id,
        doc_type: doc_type
            .parse()
            .map_err(|_| AppError::internal(format!("unknown legal document `{doc_type}`")))?,
        version: to_u32(version, "version")?,
        title: title.0,
        body: body.0,
        change_summary: change_summary.0,
        requires_acceptance,
        effective_at,
        published_at,
        published_by,
        revision: to_u32(revision, "revision")?,
        created_at,
        updated_at,
    })
}

#[async_trait]
impl LegalRepository for PgLegalRepository {
    async fn versions(&self, doc_type: LegalDocType) -> AppResult<Vec<LegalVersion>> {
        let rows: Vec<VersionRow> = sqlx::query_as(concat!(
            "SELECT ",
            version_columns!(),
            " FROM legal_versions WHERE doc_type = $1 ORDER BY version DESC"
        ))
        .bind(doc_type.as_str())
        .fetch_all(&self.pool)
        .await
        .map_err(db_error)?;
        rows.into_iter().map(to_version).collect()
    }

    async fn get(&self, id: Uuid) -> AppResult<Option<LegalVersion>> {
        let row: Option<VersionRow> = sqlx::query_as(concat!(
            "SELECT ",
            version_columns!(),
            " FROM legal_versions WHERE id = $1"
        ))
        .bind(id)
        .fetch_optional(&self.pool)
        .await
        .map_err(db_error)?;
        row.map(to_version).transpose()
    }

    async fn insert(&self, version: &LegalVersion) -> AppResult<()> {
        sqlx::query(concat!(
            "INSERT INTO legal_versions (",
            version_columns!(),
            ") VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13)"
        ))
        .bind(version.id)
        .bind(version.doc_type.as_str())
        .bind(to_i32(version.version, "version")?)
        .bind(Json(&version.title))
        .bind(Json(&version.body))
        .bind(Json(&version.change_summary))
        .bind(version.requires_acceptance)
        .bind(version.effective_at)
        .bind(version.published_at)
        .bind(version.published_by)
        .bind(to_i32(version.revision, "revision")?)
        .bind(version.created_at)
        .bind(version.updated_at)
        .execute(&self.pool)
        .await
        .map_err(db_error)?;
        Ok(())
    }

    async fn save_draft(&self, version: &LegalVersion) -> AppResult<bool> {
        let result = sqlx::query(
            "UPDATE legal_versions
             SET title = $2, body = $3, change_summary = $4, requires_acceptance = $5,
                 effective_at = $6, published_at = $7, published_by = $8, revision = $9,
                 updated_at = $10
             WHERE id = $1 AND published_at IS NULL AND revision = $9 - 1",
        )
        .bind(version.id)
        .bind(Json(&version.title))
        .bind(Json(&version.body))
        .bind(Json(&version.change_summary))
        .bind(version.requires_acceptance)
        .bind(version.effective_at)
        .bind(version.published_at)
        .bind(version.published_by)
        .bind(to_i32(version.revision, "revision")?)
        .bind(version.updated_at)
        .execute(&self.pool)
        .await
        .map_err(db_error)?;
        Ok(result.rows_affected() == 1)
    }

    async fn delete_draft(&self, id: Uuid) -> AppResult<bool> {
        let result =
            sqlx::query("DELETE FROM legal_versions WHERE id = $1 AND published_at IS NULL")
                .bind(id)
                .execute(&self.pool)
                .await
                .map_err(db_error)?;
        Ok(result.rows_affected() == 1)
    }

    async fn accepted_versions(&self, user_id: Uuid) -> AppResult<Vec<(LegalDocType, u32)>> {
        let rows: Vec<(String, i32)> = sqlx::query_as(
            "SELECT doc_type, max(version) FROM legal_acceptances
             WHERE user_id = $1 GROUP BY doc_type",
        )
        .bind(user_id)
        .fetch_all(&self.pool)
        .await
        .map_err(db_error)?;
        rows.into_iter()
            .filter_map(|(doc_type, version)| {
                // A document type this build no longer knows is ignored.
                let doc_type = doc_type.parse::<LegalDocType>().ok()?;
                Some(to_u32(version, "version").map(|version| (doc_type, version)))
            })
            .collect()
    }

    async fn record_acceptance(&self, acceptance: &LegalAcceptance) -> AppResult<bool> {
        let app_build = acceptance
            .app_build
            .map(|build| to_i32(build, "appBuild"))
            .transpose()?;
        let result = sqlx::query(
            "INSERT INTO legal_acceptances
                 (id, user_id, version_id, doc_type, version, locale, body_sha256, source,
                  platform, app_build, accepted_at)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11)
             ON CONFLICT (user_id, version_id) DO NOTHING",
        )
        .bind(acceptance.id)
        .bind(acceptance.user_id)
        .bind(acceptance.version_id)
        .bind(acceptance.doc_type.as_str())
        .bind(to_i32(acceptance.version, "version")?)
        .bind(&acceptance.locale)
        .bind(&acceptance.body_sha256)
        .bind(acceptance.source.as_str())
        .bind(acceptance.platform.as_str())
        .bind(app_build)
        .bind(acceptance.accepted_at)
        .execute(&self.pool)
        .await
        .map_err(db_error)?;
        Ok(result.rows_affected() == 1)
    }

    async fn acceptance_counts(&self, doc_type: LegalDocType) -> AppResult<Vec<AcceptanceCount>> {
        let rows: Vec<(Uuid, String, i64)> = sqlx::query_as(
            "SELECT version_id, source, count(*) FROM legal_acceptances
             WHERE doc_type = $1 GROUP BY version_id, source ORDER BY version_id, source",
        )
        .bind(doc_type.as_str())
        .fetch_all(&self.pool)
        .await
        .map_err(db_error)?;
        rows.into_iter()
            .map(|(version_id, source, count)| {
                Ok(AcceptanceCount {
                    version_id,
                    source: source.parse::<AcceptanceSource>()?,
                    count: u64::try_from(count).unwrap_or_default(),
                })
            })
            .collect()
    }
}
