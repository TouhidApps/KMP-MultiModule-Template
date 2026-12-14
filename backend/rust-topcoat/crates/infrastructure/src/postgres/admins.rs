use app_core::{
    error::{AppError, AppResult},
    pagination::{Page, PageRequest},
};
use app_domain::{
    auth::{Admin, AdminCredentials, AdminRepository, AdminStatus},
    shared::Email,
};
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use sqlx::PgPool;
use uuid::Uuid;

use super::db_error;

#[derive(Debug, Clone)]
pub struct PgAdminRepository {
    pool: PgPool,
}

impl PgAdminRepository {
    #[must_use]
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

#[derive(sqlx::FromRow)]
struct AdminRow {
    id: Uuid,
    email: String,
    name: String,
    role: String,
    status: String,
    password_hash: String,
    created_at: DateTime<Utc>,
}

impl AdminRow {
    fn into_credentials(self) -> AppResult<AdminCredentials> {
        let admin = Admin {
            id: self.id,
            email: Email::parse(&self.email)
                .map_err(|_| AppError::internal("stored admin email is invalid"))?,
            name: self.name,
            role: self.role.parse()?,
            status: self.status.parse()?,
            created_at: self.created_at,
        };
        Ok(AdminCredentials {
            admin,
            password_hash: self.password_hash,
        })
    }

    fn into_admin(self) -> AppResult<Admin> {
        self.into_credentials().map(|found| found.admin)
    }
}

#[async_trait]
impl AdminRepository for PgAdminRepository {
    async fn find(&self, id: Uuid) -> AppResult<Option<Admin>> {
        let row: Option<AdminRow> = sqlx::query_as(
            "SELECT id, email, name, role, status, password_hash, created_at
             FROM admins WHERE id = $1",
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await
        .map_err(db_error)?;
        row.map(AdminRow::into_admin).transpose()
    }

    async fn find_by_email(&self, email: &Email) -> AppResult<Option<Admin>> {
        Ok(self.find_credentials(email).await?.map(|found| found.admin))
    }

    async fn find_credentials(&self, email: &Email) -> AppResult<Option<AdminCredentials>> {
        let row: Option<AdminRow> = sqlx::query_as(
            "SELECT id, email, name, role, status, password_hash, created_at
             FROM admins WHERE email = $1",
        )
        .bind(email.as_str())
        .fetch_optional(&self.pool)
        .await
        .map_err(db_error)?;
        row.map(AdminRow::into_credentials).transpose()
    }

    async fn count(&self) -> AppResult<u64> {
        let count: i64 = sqlx::query_scalar("SELECT count(*) FROM admins")
            .fetch_one(&self.pool)
            .await
            .map_err(db_error)?;
        Ok(count.unsigned_abs())
    }

    async fn count_with_status(&self, status: AdminStatus) -> AppResult<u64> {
        let count: i64 = sqlx::query_scalar("SELECT count(*) FROM admins WHERE status = $1")
            .bind(status.as_str())
            .fetch_one(&self.pool)
            .await
            .map_err(db_error)?;
        Ok(count.unsigned_abs())
    }

    async fn list(&self, page: &PageRequest) -> AppResult<Page<Admin>> {
        let rows: Vec<AdminRow> = sqlx::query_as(
            "SELECT id, email, name, role, status, password_hash, created_at
             FROM admins
             WHERE ($1::timestamptz IS NULL OR (created_at, id) < ($1, $2))
             ORDER BY created_at DESC, id DESC
             LIMIT $3",
        )
        .bind(page.after.map(|cursor| cursor.created_at))
        .bind(page.after.map(|cursor| cursor.id))
        .bind(page.fetch_size())
        .fetch_all(&self.pool)
        .await
        .map_err(db_error)?;

        let admins = rows
            .into_iter()
            .map(AdminRow::into_admin)
            .collect::<AppResult<_>>()?;
        Ok(Page::from_rows(admins, page))
    }

    async fn insert(&self, admin: &Admin, password_hash: &str) -> AppResult<()> {
        sqlx::query(
            "INSERT INTO admins (id, email, name, role, status, password_hash, created_at)
             VALUES ($1, $2, $3, $4, $5, $6, $7)",
        )
        .bind(admin.id)
        .bind(admin.email.as_str())
        .bind(&admin.name)
        .bind(admin.role.as_str())
        .bind(admin.status.as_str())
        .bind(password_hash)
        .bind(admin.created_at)
        .execute(&self.pool)
        .await
        .map_err(db_error)?;
        Ok(())
    }

    async fn set_status(&self, id: Uuid, status: AdminStatus) -> AppResult<bool> {
        let result = sqlx::query("UPDATE admins SET status = $2 WHERE id = $1")
            .bind(id)
            .bind(status.as_str())
            .execute(&self.pool)
            .await
            .map_err(db_error)?;
        Ok(result.rows_affected() == 1)
    }

    async fn set_password_hash(&self, id: Uuid, password_hash: &str) -> AppResult<bool> {
        let result = sqlx::query("UPDATE admins SET password_hash = $2 WHERE id = $1")
            .bind(id)
            .bind(password_hash)
            .execute(&self.pool)
            .await
            .map_err(db_error)?;
        Ok(result.rows_affected() == 1)
    }
}
