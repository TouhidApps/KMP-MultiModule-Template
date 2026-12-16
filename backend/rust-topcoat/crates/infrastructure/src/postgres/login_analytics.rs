//! Login analytics: tries to sign in.

use app_core::{
    error::{AppError, AppResult},
    pagination::{Page, PageRequest},
};
use app_domain::{
    login_analytics::{
        Attempt, AttemptFilter, AttemptTally, Audience, Funnel, LoginAnalyticsRepository, Method,
        Outcome, ResultFilter,
    },
    shared::Email,
};
use async_trait::async_trait;
use chrono::{DateTime, NaiveDate, Utc};
use sqlx::PgPool;
use uuid::Uuid;

use super::db_error;

#[derive(Debug, Clone)]
pub struct PgLoginAnalyticsRepository {
    pool: PgPool,
}

impl PgLoginAnalyticsRepository {
    #[must_use]
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

#[derive(sqlx::FromRow)]
struct AttemptRow {
    id: Uuid,
    at: DateTime<Utc>,
    audience: String,
    method: String,
    outcome: String,
    device: String,
    email_hash: Option<Vec<u8>>,
    email_hint: Option<String>,
    user_id: Option<Uuid>,
    ip: Option<String>,
    user_agent: Option<String>,
}

impl AttemptRow {
    fn into_attempt(self) -> AppResult<Attempt> {
        let email_hash = self
            .email_hash
            .map(<[u8; 32]>::try_from)
            .transpose()
            .map_err(|_| AppError::internal("an email fingerprint has the wrong length"))?;
        Ok(Attempt {
            id: self.id,
            at: self.at,
            audience: self.audience.parse()?,
            method: self.method.parse()?,
            outcome: self.outcome.parse()?,
            device: self.device.parse()?,
            email_hash,
            email_hint: self.email_hint,
            user_id: self.user_id,
            ip: self.ip,
            user_agent: self.user_agent,
        })
    }
}

fn names(filter: ResultFilter) -> Vec<&'static str> {
    filter.outcomes().map(Outcome::as_str).collect()
}

#[async_trait]
impl LoginAnalyticsRepository for PgLoginAnalyticsRepository {
    async fn insert(&self, attempt: &Attempt, email: Option<&Email>) -> AppResult<()> {
        sqlx::query(
            "INSERT INTO sign_in_attempts \
                 (id, at, audience, method, outcome, device, email_hash, email_hint, \
                  ip, user_agent, user_id) \
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, \
                 (SELECT id FROM app_users WHERE email = $11 AND $3 = 'app'))",
        )
        .bind(attempt.id)
        .bind(attempt.at)
        .bind(attempt.audience.as_str())
        .bind(attempt.method.as_str())
        .bind(attempt.outcome.as_str())
        .bind(attempt.device.as_str())
        .bind(attempt.email_hash.as_ref().map(<[u8; 32]>::as_slice))
        .bind(attempt.email_hint.as_deref())
        .bind(attempt.ip.as_deref())
        .bind(attempt.user_agent.as_deref())
        .bind(email.map(Email::as_str))
        .execute(&self.pool)
        .await
        .map_err(db_error)?;
        Ok(())
    }

    async fn list(&self, filter: &AttemptFilter, page: &PageRequest) -> AppResult<Page<Attempt>> {
        let rows: Vec<AttemptRow> = sqlx::query_as(
            "SELECT id, at, audience, method, outcome, device, email_hash, email_hint, \
                    user_id, ip, user_agent \
             FROM sign_in_attempts \
             WHERE audience = $1 AND outcome = ANY($2) \
               AND ($3::bytea IS NULL OR email_hash = $3) \
               AND ($4::text IS NULL OR ip = $4) \
               AND ($5::timestamptz IS NULL OR (at, id) < ($5, $6)) \
             ORDER BY at DESC, id DESC \
             LIMIT $7",
        )
        .bind(filter.audience.as_str())
        .bind(names(filter.result))
        .bind(filter.email_hash.as_ref().map(<[u8; 32]>::as_slice))
        .bind(filter.ip.as_deref())
        .bind(page.after.map(|cursor| cursor.created_at))
        .bind(page.after.map(|cursor| cursor.id))
        .bind(page.fetch_size())
        .fetch_all(&self.pool)
        .await
        .map_err(db_error)?;
        let items = rows
            .into_iter()
            .map(AttemptRow::into_attempt)
            .collect::<AppResult<_>>()?;
        Ok(Page::from_rows(items, page))
    }

    async fn sign_ins_per_day(
        &self,
        audience: Audience,
        since: DateTime<Utc>,
    ) -> AppResult<Vec<(NaiveDate, u64)>> {
        let days: Vec<(NaiveDate, i64)> = sqlx::query_as(
            "SELECT (at AT TIME ZONE 'UTC')::date AS day, count(*) FROM sign_in_attempts \
             WHERE audience = $1 AND at >= $2 AND outcome = ANY($3) \
             GROUP BY day ORDER BY day",
        )
        .bind(audience.as_str())
        .bind(since)
        .bind(names(ResultFilter::SignedIn))
        .fetch_all(&self.pool)
        .await
        .map_err(db_error)?;
        Ok(days
            .into_iter()
            .map(|(day, count)| (day, count.unsigned_abs()))
            .collect())
    }

    async fn tallies(
        &self,
        audience: Audience,
        since: DateTime<Utc>,
    ) -> AppResult<Vec<AttemptTally>> {
        let rows: Vec<(String, String, String, i64)> = sqlx::query_as(
            "SELECT method, outcome, device, count(*) FROM sign_in_attempts \
             WHERE audience = $1 AND at >= $2 GROUP BY method, outcome, device",
        )
        .bind(audience.as_str())
        .bind(since)
        .fetch_all(&self.pool)
        .await
        .map_err(db_error)?;
        rows.into_iter()
            .map(|(method, outcome, device, count)| {
                Ok(AttemptTally {
                    method: method.parse()?,
                    outcome: outcome.parse()?,
                    device: device.parse()?,
                    count: count.unsigned_abs(),
                })
            })
            .collect()
    }

    async fn failing_addresses(
        &self,
        audience: Audience,
        since: DateTime<Utc>,
        limit: u32,
    ) -> AppResult<Vec<(String, u64)>> {
        let rows: Vec<(String, i64)> = sqlx::query_as(
            "SELECT ip, count(*) AS failed FROM sign_in_attempts \
             WHERE audience = $1 AND at >= $2 AND outcome = ANY($3) AND ip IS NOT NULL \
             GROUP BY ip ORDER BY failed DESC, ip LIMIT $4",
        )
        .bind(audience.as_str())
        .bind(since)
        .bind(names(ResultFilter::Failed))
        .bind(i64::from(limit))
        .fetch_all(&self.pool)
        .await
        .map_err(db_error)?;
        Ok(rows
            .into_iter()
            .map(|(ip, failed)| (ip, failed.unsigned_abs()))
            .collect())
    }

    async fn funnel(&self, since: DateTime<Utc>) -> AppResult<Funnel> {
        let (started, entered, created): (i64, i64, i64) = sqlx::query_as(
            "SELECT count(DISTINCT email_hash), \
                    count(DISTINCT email_hash) FILTER (WHERE outcome <> $3), \
                    count(DISTINCT email_hash) FILTER (WHERE outcome = $4) \
             FROM sign_in_attempts \
             WHERE audience = 'app' AND at >= $1 AND method <> $2 \
               AND (user_id IS NULL OR outcome = $4)",
        )
        .bind(since)
        .bind(Method::Password.as_str())
        .bind(Outcome::CodeSent.as_str())
        .bind(Outcome::AccountCreated.as_str())
        .fetch_one(&self.pool)
        .await
        .map_err(db_error)?;
        Ok(Funnel {
            started: started.unsigned_abs(),
            entered: entered.unsigned_abs(),
            created: created.unsigned_abs(),
        })
    }

    async fn delete_app_email(&self, fingerprint: &[u8; 32]) -> AppResult<()> {
        sqlx::query("DELETE FROM sign_in_attempts WHERE audience = 'app' AND email_hash = $1")
            .bind(fingerprint.as_slice())
            .execute(&self.pool)
            .await
            .map_err(db_error)?;
        Ok(())
    }

    async fn delete_before(&self, cutoff: DateTime<Utc>) -> AppResult<u64> {
        sqlx::query("DELETE FROM sign_in_attempts WHERE at < $1")
            .bind(cutoff)
            .execute(&self.pool)
            .await
            .map(|done| done.rows_affected())
            .map_err(db_error)
    }
}
