use app_core::{
    error::AppResult,
    pagination::{Page, PageRequest},
};
use app_domain::users::{AppUser, UserFilter, UserRepository, UserStats, UserStatus};
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use sqlx::PgPool;
use uuid::Uuid;

use super::{db_error, like_pattern};

#[derive(Debug, Clone)]
pub struct PgUserRepository {
    pool: PgPool,
}

impl PgUserRepository {
    #[must_use]
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

#[derive(sqlx::FromRow)]
struct UserRow {
    id: Uuid,
    email: String,
    name: Option<String>,
    status: String,
    created_at: DateTime<Utc>,
    last_sign_in_at: Option<DateTime<Utc>>,
}

impl UserRow {
    fn into_user(self) -> AppResult<AppUser> {
        Ok(AppUser {
            id: self.id,
            email: self.email,
            name: self.name,
            status: self.status.parse()?,
            created_at: self.created_at,
            last_sign_in_at: self.last_sign_in_at,
        })
    }
}

#[async_trait]
impl UserRepository for PgUserRepository {
    async fn list(&self, filter: &UserFilter, page: &PageRequest) -> AppResult<Page<AppUser>> {
        let rows: Vec<UserRow> = sqlx::query_as(
            "SELECT id, email, name, status, created_at, last_sign_in_at
             FROM app_users
             WHERE ($1::text IS NULL OR email ILIKE $1 OR name ILIKE $1)
               AND ($2::text IS NULL OR status = $2)
               AND ($3::timestamptz IS NULL OR (created_at, id) < ($3, $4))
             ORDER BY created_at DESC, id DESC
             LIMIT $5",
        )
        .bind(filter.search.as_deref().map(like_pattern))
        .bind(filter.status.map(UserStatus::as_str))
        .bind(page.after.map(|cursor| cursor.created_at))
        .bind(page.after.map(|cursor| cursor.id))
        .bind(page.fetch_size())
        .fetch_all(&self.pool)
        .await
        .map_err(db_error)?;

        let users = rows
            .into_iter()
            .map(UserRow::into_user)
            .collect::<AppResult<_>>()?;
        Ok(Page::from_rows(users, page))
    }

    async fn find(&self, id: Uuid) -> AppResult<Option<AppUser>> {
        let row: Option<UserRow> = sqlx::query_as(
            "SELECT id, email, name, status, created_at, last_sign_in_at FROM app_users WHERE id = $1",
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await
        .map_err(db_error)?;
        row.map(UserRow::into_user).transpose()
    }

    async fn set_status(&self, id: Uuid, status: UserStatus) -> AppResult<bool> {
        let result = sqlx::query("UPDATE app_users SET status = $2 WHERE id = $1")
            .bind(id)
            .bind(status.as_str())
            .execute(&self.pool)
            .await
            .map_err(db_error)?;
        Ok(result.rows_affected() == 1)
    }

    async fn stats(&self) -> AppResult<UserStats> {
        let (total, active, suspended): (i64, i64, i64) = sqlx::query_as(
            "SELECT count(*),
                    count(*) FILTER (WHERE status = 'active'),
                    count(*) FILTER (WHERE status = 'suspended')
             FROM app_users",
        )
        .fetch_one(&self.pool)
        .await
        .map_err(db_error)?;
        Ok(UserStats {
            total: total.unsigned_abs(),
            active: active.unsigned_abs(),
            suspended: suspended.unsigned_abs(),
        })
    }
}
