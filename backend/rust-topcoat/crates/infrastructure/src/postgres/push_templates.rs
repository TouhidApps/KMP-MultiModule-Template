//! Push templates: named messages to start pushes from.

use app_core::{
    error::{AppError, AppResult},
    locale::Localized,
};
use app_domain::push::{PushTemplate, PushTemplateRepository};
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use sqlx::{FromRow, PgPool, types::Json};
use uuid::Uuid;

use super::{
    db_error, like_pattern,
    push::{action_columns, read_action},
    to_i32, to_u32,
};

#[derive(Debug, Clone)]
pub struct PgPushTemplateRepository {
    pool: PgPool,
}

impl PgPushTemplateRepository {
    #[must_use]
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

macro_rules! templates {
    ($rest:literal) => {
        concat!(
            "SELECT id, name, title, body, image_url, action, target, target_param, url,
                    use_count, last_used_at, revision, created_at, created_by, updated_at,
                    updated_by
             FROM push_templates ",
            $rest
        )
    };
}

#[derive(FromRow)]
struct TemplateRow {
    id: Uuid,
    name: String,
    title: Json<Localized>,
    body: Json<Localized>,
    image_url: Option<String>,
    action: String,
    target: Option<String>,
    target_param: Option<String>,
    url: Option<String>,
    use_count: i32,
    last_used_at: Option<DateTime<Utc>>,
    revision: i32,
    created_at: DateTime<Utc>,
    created_by: Option<Uuid>,
    updated_at: DateTime<Utc>,
    updated_by: Option<Uuid>,
}

impl TemplateRow {
    fn into_template(self) -> AppResult<PushTemplate> {
        let id = self.id;
        let action = read_action(
            &self.action,
            self.target.as_deref(),
            self.target_param,
            self.url,
        )
        .map_err(|what| AppError::internal(format!("push template {id}: bad {what}")))?;
        Ok(PushTemplate {
            id,
            name: self.name,
            title: self.title.0,
            body: self.body.0,
            image_url: self.image_url,
            action,
            use_count: to_u32(self.use_count, "use_count")?,
            last_used_at: self.last_used_at,
            revision: to_u32(self.revision, "revision")?,
            created_at: self.created_at,
            created_by: self.created_by,
            updated_at: self.updated_at,
            updated_by: self.updated_by,
        })
    }
}

#[async_trait]
impl PushTemplateRepository for PgPushTemplateRepository {
    async fn list(&self, search: Option<&str>, limit: usize) -> AppResult<Vec<PushTemplate>> {
        let rows: Vec<TemplateRow> = sqlx::query_as(templates!(
            "WHERE $1::text IS NULL OR name ILIKE $1
                OR EXISTS (SELECT 1 FROM jsonb_each_text(title) t WHERE t.value ILIKE $1)
             ORDER BY lower(name)
             LIMIT $2"
        ))
        .bind(search.map(like_pattern))
        .bind(i64::try_from(limit).unwrap_or(i64::MAX))
        .fetch_all(&self.pool)
        .await
        .map_err(db_error)?;
        rows.into_iter().map(TemplateRow::into_template).collect()
    }

    async fn get(&self, id: Uuid) -> AppResult<Option<PushTemplate>> {
        let row: Option<TemplateRow> = sqlx::query_as(templates!("WHERE id = $1"))
            .bind(id)
            .fetch_optional(&self.pool)
            .await
            .map_err(db_error)?;
        row.map(TemplateRow::into_template).transpose()
    }

    async fn insert(&self, template: &PushTemplate) -> AppResult<()> {
        let (target, target_param, url) = action_columns(&template.action);
        sqlx::query(
            "INSERT INTO push_templates (id, name, title, body, image_url, action, target,
                 target_param, url, revision, created_at, created_by, updated_at, updated_by)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14)",
        )
        .bind(template.id)
        .bind(&template.name)
        .bind(Json(&template.title))
        .bind(Json(&template.body))
        .bind(&template.image_url)
        .bind(template.action.kind())
        .bind(target)
        .bind(target_param)
        .bind(url)
        .bind(to_i32(template.revision, "revision")?)
        .bind(template.created_at)
        .bind(template.created_by)
        .bind(template.updated_at)
        .bind(template.updated_by)
        .execute(&self.pool)
        .await
        .map_err(db_error)?;
        Ok(())
    }

    async fn update(&self, template: &PushTemplate) -> AppResult<bool> {
        let (target, target_param, url) = action_columns(&template.action);
        let changed = sqlx::query(
            "UPDATE push_templates SET name = $2, title = $3, body = $4, image_url = $5,
                 action = $6, target = $7, target_param = $8, url = $9, revision = $10,
                 updated_at = $11, updated_by = $12
             WHERE id = $1 AND revision = $10 - 1",
        )
        .bind(template.id)
        .bind(&template.name)
        .bind(Json(&template.title))
        .bind(Json(&template.body))
        .bind(&template.image_url)
        .bind(template.action.kind())
        .bind(target)
        .bind(target_param)
        .bind(url)
        .bind(to_i32(template.revision, "revision")?)
        .bind(template.updated_at)
        .bind(template.updated_by)
        .execute(&self.pool)
        .await
        .map_err(db_error)?;
        Ok(changed.rows_affected() == 1)
    }

    async fn delete(&self, id: Uuid) -> AppResult<bool> {
        let deleted = sqlx::query("DELETE FROM push_templates WHERE id = $1")
            .bind(id)
            .execute(&self.pool)
            .await
            .map_err(db_error)?;
        Ok(deleted.rows_affected() == 1)
    }

    async fn mark_used(&self, id: Uuid, at: DateTime<Utc>) -> AppResult<()> {
        sqlx::query(
            "UPDATE push_templates SET use_count = use_count + 1, last_used_at = $2 WHERE id = $1",
        )
        .bind(id)
        .bind(at)
        .execute(&self.pool)
        .await
        .map_err(db_error)?;
        Ok(())
    }
}
