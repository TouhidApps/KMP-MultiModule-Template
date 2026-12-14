use app_core::error::{AppError, AppResult};
use app_domain::{
    access::{BuiltinRole, Role, RoleRepository, RoleSummary},
    shared::PermissionSet,
};
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use sqlx::{PgPool, Postgres, Transaction};
use uuid::Uuid;

use super::db_error;

#[derive(Debug, Clone)]
pub struct PgRoleRepository {
    pool: PgPool,
}

impl PgRoleRepository {
    #[must_use]
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

/// The stored columns of a role, also selected by the admin queries.
pub(super) struct RoleColumns {
    pub id: Uuid,
    pub builtin: Option<String>,
    pub name: String,
    pub description: String,
    pub created_at: DateTime<Utc>,
    pub permissions: Vec<String>,
}

impl RoleColumns {
    pub fn into_role(self) -> AppResult<Role> {
        let builtin = self
            .builtin
            .map(|key| {
                BuiltinRole::from_key(&key)
                    .ok_or_else(|| AppError::internal(format!("unknown built-in role `{key}`")))
            })
            .transpose()?;
        let permissions = if builtin == Some(BuiltinRole::Owner) {
            PermissionSet::All
        } else {
            PermissionSet::from_keys(self.permissions)
        };
        Ok(Role {
            id: self.id,
            builtin,
            name: self.name,
            description: self.description,
            permissions,
            created_at: self.created_at,
        })
    }
}

#[derive(sqlx::FromRow)]
struct RoleRow {
    id: Uuid,
    builtin: Option<String>,
    name: String,
    description: String,
    created_at: DateTime<Utc>,
    permissions: Vec<String>,
    admin_count: i64,
}

impl RoleRow {
    fn into_summary(self) -> AppResult<RoleSummary> {
        let admin_count = self.admin_count.unsigned_abs();
        let role = RoleColumns {
            id: self.id,
            builtin: self.builtin,
            name: self.name,
            description: self.description,
            created_at: self.created_at,
            permissions: self.permissions,
        }
        .into_role()?;
        Ok(RoleSummary { role, admin_count })
    }
}

macro_rules! select_role {
    ($rest:literal) => {
        concat!(
            "SELECT r.id, r.builtin, r.name, r.description, r.created_at,
                    ARRAY(SELECT p.permission FROM admin_role_permissions p
                          WHERE p.role_id = r.id ORDER BY p.permission) AS permissions,
                    (SELECT count(*) FROM admins a WHERE a.role_id = r.id) AS admin_count
             FROM admin_roles r ",
            $rest
        )
    };
}

/// Replaces the role's permission rows. The owner stores none: it has all.
async fn save_permissions(tx: &mut Transaction<'_, Postgres>, role: &Role) -> AppResult<()> {
    sqlx::query("DELETE FROM admin_role_permissions WHERE role_id = $1")
        .bind(role.id)
        .execute(&mut **tx)
        .await
        .map_err(db_error)?;
    let keys: Vec<&str> = role.permissions.keys().collect();
    sqlx::query(
        "INSERT INTO admin_role_permissions (role_id, permission)
         SELECT $1, unnest($2::text[])",
    )
    .bind(role.id)
    .bind(keys)
    .execute(&mut **tx)
    .await
    .map_err(db_error)?;
    Ok(())
}

#[async_trait]
impl RoleRepository for PgRoleRepository {
    async fn list(&self) -> AppResult<Vec<RoleSummary>> {
        let rows: Vec<RoleRow> = sqlx::query_as(select_role!(
            "ORDER BY CASE r.builtin WHEN 'owner' THEN 0 WHEN 'admin' THEN 1
                                     WHEN 'viewer' THEN 2 ELSE 3 END,
                      lower(r.name)"
        ))
        .fetch_all(&self.pool)
        .await
        .map_err(db_error)?;
        rows.into_iter().map(RoleRow::into_summary).collect()
    }

    async fn find(&self, id: Uuid) -> AppResult<Option<Role>> {
        let row: Option<RoleRow> = sqlx::query_as(select_role!("WHERE r.id = $1"))
            .bind(id)
            .fetch_optional(&self.pool)
            .await
            .map_err(db_error)?;
        row.map(|row| row.into_summary().map(|summary| summary.role))
            .transpose()
    }

    async fn insert(&self, role: &Role) -> AppResult<()> {
        let mut tx = self.pool.begin().await.map_err(db_error)?;
        sqlx::query(
            "INSERT INTO admin_roles (id, builtin, name, description, created_at)
             VALUES ($1, $2, $3, $4, $5)",
        )
        .bind(role.id)
        .bind(role.builtin.map(BuiltinRole::key))
        .bind(&role.name)
        .bind(&role.description)
        .bind(role.created_at)
        .execute(&mut *tx)
        .await
        .map_err(db_error)?;
        save_permissions(&mut tx, role).await?;
        tx.commit().await.map_err(db_error)
    }

    async fn update(&self, role: &Role) -> AppResult<bool> {
        let mut tx = self.pool.begin().await.map_err(db_error)?;
        let result =
            sqlx::query("UPDATE admin_roles SET name = $2, description = $3 WHERE id = $1")
                .bind(role.id)
                .bind(&role.name)
                .bind(&role.description)
                .execute(&mut *tx)
                .await
                .map_err(db_error)?;
        if result.rows_affected() != 1 {
            return Ok(false);
        }
        save_permissions(&mut tx, role).await?;
        tx.commit().await.map_err(db_error)?;
        Ok(true)
    }

    async fn delete(&self, id: Uuid) -> AppResult<bool> {
        let result = sqlx::query("DELETE FROM admin_roles WHERE id = $1 AND builtin IS NULL")
            .bind(id)
            .execute(&self.pool)
            .await
            .map_err(db_error)?;
        Ok(result.rows_affected() == 1)
    }

    async fn admin_count(&self, id: Uuid) -> AppResult<u64> {
        let count: i64 = sqlx::query_scalar("SELECT count(*) FROM admins WHERE role_id = $1")
            .bind(id)
            .fetch_one(&self.pool)
            .await
            .map_err(db_error)?;
        Ok(count.unsigned_abs())
    }
}
