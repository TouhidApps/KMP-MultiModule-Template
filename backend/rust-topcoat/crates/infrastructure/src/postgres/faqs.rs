use app_core::{error::AppResult, locale::Localized};
use app_domain::faqs::{Faq, FaqRepository, MAX_FAQS};
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use sqlx::{PgPool, Postgres, Transaction, types::Json};
use uuid::Uuid;

use super::{db_error, to_i32, to_u32};

#[derive(Debug, Clone)]
pub struct PgFaqRepository {
    pool: PgPool,
}

impl PgFaqRepository {
    #[must_use]
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

macro_rules! faq_columns {
    () => {
        "id, question, answer, active, position, revision, created_at, updated_at, updated_by"
    };
}

type FaqRow = (
    Uuid,
    Json<Localized>,
    Json<Localized>,
    bool,
    i32,
    i32,
    DateTime<Utc>,
    DateTime<Utc>,
    Option<Uuid>,
);

fn to_faq(row: FaqRow) -> AppResult<Faq> {
    let (id, question, answer, active, position, revision, created_at, updated_at, updated_by) =
        row;
    Ok(Faq {
        id,
        question: question.0,
        answer: answer.0,
        active,
        position: to_u32(position, "position")?,
        revision: to_u32(revision, "revision")?,
        created_at,
        updated_at,
        updated_by,
    })
}

async fn insert_in(tx: &mut Transaction<'_, Postgres>, faq: &Faq) -> AppResult<()> {
    sqlx::query(concat!(
        "INSERT INTO faqs (",
        faq_columns!(),
        ") VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)"
    ))
    .bind(faq.id)
    .bind(Json(&faq.question))
    .bind(Json(&faq.answer))
    .bind(faq.active)
    .bind(to_i32(faq.position, "position")?)
    .bind(to_i32(faq.revision, "revision")?)
    .bind(faq.created_at)
    .bind(faq.updated_at)
    .bind(faq.updated_by)
    .execute(&mut **tx)
    .await
    .map_err(db_error)?;
    Ok(())
}

#[async_trait]
impl FaqRepository for PgFaqRepository {
    async fn list(&self) -> AppResult<Vec<Faq>> {
        let rows: Vec<FaqRow> = sqlx::query_as(concat!(
            "SELECT ",
            faq_columns!(),
            " FROM faqs ORDER BY position, created_at, id LIMIT $1"
        ))
        .bind(i64::from(MAX_FAQS))
        .fetch_all(&self.pool)
        .await
        .map_err(db_error)?;
        rows.into_iter().map(to_faq).collect()
    }

    async fn get(&self, id: Uuid) -> AppResult<Option<Faq>> {
        let row: Option<FaqRow> = sqlx::query_as(concat!(
            "SELECT ",
            faq_columns!(),
            " FROM faqs WHERE id = $1"
        ))
        .bind(id)
        .fetch_optional(&self.pool)
        .await
        .map_err(db_error)?;
        row.map(to_faq).transpose()
    }

    async fn insert(&self, faq: &Faq) -> AppResult<()> {
        let mut tx = self.pool.begin().await.map_err(db_error)?;
        insert_in(&mut tx, faq).await?;
        tx.commit().await.map_err(db_error)
    }

    async fn update(&self, faq: &Faq) -> AppResult<bool> {
        let result = sqlx::query(
            "UPDATE faqs
             SET question = $2, answer = $3, active = $4, position = $5, revision = $6,
                 updated_at = $7, updated_by = $8
             WHERE id = $1 AND revision = $6 - 1",
        )
        .bind(faq.id)
        .bind(Json(&faq.question))
        .bind(Json(&faq.answer))
        .bind(faq.active)
        .bind(to_i32(faq.position, "position")?)
        .bind(to_i32(faq.revision, "revision")?)
        .bind(faq.updated_at)
        .bind(faq.updated_by)
        .execute(&self.pool)
        .await
        .map_err(db_error)?;
        Ok(result.rows_affected() == 1)
    }

    async fn delete(&self, id: Uuid) -> AppResult<bool> {
        let result = sqlx::query("DELETE FROM faqs WHERE id = $1")
            .bind(id)
            .execute(&self.pool)
            .await
            .map_err(db_error)?;
        Ok(result.rows_affected() == 1)
    }

    async fn set_positions(&self, positions: &[(Uuid, u32)]) -> AppResult<()> {
        let ids: Vec<Uuid> = positions.iter().map(|(id, _)| *id).collect();
        let values = positions
            .iter()
            .map(|(_, position)| to_i32(*position, "position"))
            .collect::<AppResult<Vec<i32>>>()?;
        sqlx::query(
            "UPDATE faqs SET position = moved.position
             FROM UNNEST($1::uuid[], $2::int[]) AS moved (id, position)
             WHERE faqs.id = moved.id",
        )
        .bind(ids)
        .bind(values)
        .execute(&self.pool)
        .await
        .map_err(db_error)?;
        Ok(())
    }

    async fn import(&self, faqs: &[Faq], replace: bool) -> AppResult<()> {
        let mut tx = self.pool.begin().await.map_err(db_error)?;
        if replace {
            sqlx::query("DELETE FROM faqs")
                .execute(&mut *tx)
                .await
                .map_err(db_error)?;
        }
        for faq in faqs {
            insert_in(&mut tx, faq).await?;
        }
        tx.commit().await.map_err(db_error)
    }
}
