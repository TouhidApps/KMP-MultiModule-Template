use std::collections::HashMap;

use app_core::{
    error::{AppError, AppResult},
    locale::Localized,
    pagination::{Page, PageRequest},
};
use app_domain::{
    app_status::Platform,
    push::{
        Audience, AudienceUser, DeepLinkScreen, InboxItem, InboxReader, PUSH_PLATFORMS, Push,
        PushAction, PushCounts, PushEvent, PushEventKind, PushFilter, PushRepository, PushStats,
        PushStatus, Recipient, SendResult, TestDeviceCounts,
    },
};
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use sqlx::{FromRow, PgPool, types::Json};
use uuid::Uuid;

use super::{db_error, to_i32, to_u32};

#[derive(Debug, Clone)]
pub struct PgPushRepository {
    pool: PgPool,
}

impl PgPushRepository {
    #[must_use]
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

macro_rules! push_columns {
    () => {
        "id, title, body, image_url, action, target, target_param, url, platforms, locales,
         user_id, user_email, signed_in_only, status, scheduled_at, sent_at, finished_at,
         last_error, revision, created_at, created_by, updated_at, updated_by"
    };
}

/// The audience filter over `app_devices d`, with `$1` platforms, `$2`
/// locales, `$3` signed-in only, `$4` whether a user was chosen, `$5` the
/// user (NULL once deleted: then nobody matches).
macro_rules! audience_matches {
    () => {
        "d.push_token IS NOT NULL
         AND d.platform = ANY($1)
         AND (cardinality($2::text[]) = 0
              OR lower(split_part(replace(coalesce(d.locale, ''), '_', '-'), '-', 1)) = ANY($2))
         AND (NOT $3 OR d.user_id IS NOT NULL)
         AND (NOT $4 OR d.user_id = $5)"
    };
}

/// Ids of the recipient rows in a reader's list (the rule is on
/// [`InboxReader`]), with `$1` the user and `$2` the installation id.
macro_rules! inbox_rows {
    () => {
        "SELECT id FROM push_recipients WHERE user_id = $1 AND status = 'sent'
         UNION
         SELECT i.id FROM push_recipients i
         JOIN app_devices d ON d.id = i.device_id
         JOIN pushes ip ON ip.id = i.push_id
         WHERE d.installation_id = $2 AND i.status = 'sent' AND ip.user_email IS NULL"
    };
}

#[derive(FromRow)]
struct InboxRow {
    id: Uuid,
    title: Json<Localized>,
    body: Json<Localized>,
    image_url: Option<String>,
    action: String,
    target: Option<String>,
    target_param: Option<String>,
    url: Option<String>,
    sent_at: DateTime<Utc>,
    read_at: Option<DateTime<Utc>>,
}

impl InboxRow {
    fn into_item(self) -> AppResult<InboxItem> {
        let id = self.id;
        Ok(InboxItem {
            push_id: id,
            title: self.title.0,
            body: self.body.0,
            image_url: self.image_url,
            action: read_action(
                &self.action,
                self.target.as_deref(),
                self.target_param,
                self.url,
            )
            .map_err(|what| AppError::internal(format!("push {id}: bad {what}")))?,
            sent_at: self.sent_at,
            read_at: self.read_at,
        })
    }
}

#[derive(FromRow)]
struct PushRow {
    id: Uuid,
    title: Json<Localized>,
    body: Json<Localized>,
    image_url: Option<String>,
    action: String,
    target: Option<String>,
    target_param: Option<String>,
    url: Option<String>,
    platforms: Vec<String>,
    locales: Vec<String>,
    user_id: Option<Uuid>,
    user_email: Option<String>,
    signed_in_only: bool,
    status: String,
    scheduled_at: Option<DateTime<Utc>>,
    sent_at: Option<DateTime<Utc>>,
    finished_at: Option<DateTime<Utc>>,
    last_error: Option<String>,
    revision: i32,
    created_at: DateTime<Utc>,
    created_by: Option<Uuid>,
    updated_at: DateTime<Utc>,
    updated_by: Option<Uuid>,
}

/// The stored `action`, `target`, `target_param` and `url` columns (also
/// used by push templates); the bad column's name when they don't fit.
pub(super) fn read_action(
    action: &str,
    target: Option<&str>,
    target_param: Option<String>,
    url: Option<String>,
) -> Result<PushAction, &'static str> {
    Ok(match action {
        "default" => PushAction::Inbox,
        "app_update" => PushAction::AppUpdate,
        "web_url" => PushAction::WebUrl(url.ok_or("url")?),
        "deeplink" => PushAction::Screen {
            screen: target.and_then(DeepLinkScreen::from_key).ok_or("target")?,
            param: target_param,
        },
        _ => return Err("action"),
    })
}

fn to_push(row: PushRow, stats: PushStats) -> AppResult<Push> {
    let id = row.id;
    let corrupt = |what: &str| AppError::internal(format!("push {id}: bad {what}"));
    let action = read_action(
        &row.action,
        row.target.as_deref(),
        row.target_param,
        row.url,
    )
    .map_err(corrupt)?;
    // A deleted user keeps the email and loses the id: nobody matches.
    let user = row.user_email.map(|email| AudienceUser {
        id: row.user_id.unwrap_or(Uuid::nil()),
        email,
    });
    Ok(Push {
        id,
        title: row.title.0,
        body: row.body.0,
        image_url: row.image_url,
        action,
        audience: Audience {
            platforms: row
                .platforms
                .iter()
                .map(|platform| platform.parse::<Platform>())
                .collect::<AppResult<_>>()?,
            locales: row.locales,
            user,
            signed_in_only: row.signed_in_only,
        },
        status: row.status.parse().map_err(|_| corrupt("status"))?,
        scheduled_at: row.scheduled_at,
        sent_at: row.sent_at,
        finished_at: row.finished_at,
        last_error: row.last_error,
        stats,
        revision: to_u32(row.revision, "revision")?,
        created_at: row.created_at,
        created_by: row.created_by,
        updated_at: row.updated_at,
        updated_by: row.updated_by,
    })
}

/// The values bound by [`audience_matches!`], in order.
struct AudienceBinds {
    platforms: Vec<String>,
    locales: Vec<String>,
    signed_in_only: bool,
    has_user: bool,
    user_id: Option<Uuid>,
}

fn audience_binds(audience: &Audience) -> AudienceBinds {
    let platforms = if audience.platforms.is_empty() {
        &PUSH_PLATFORMS[..]
    } else {
        &audience.platforms[..]
    };
    AudienceBinds {
        platforms: platforms.iter().map(|p| p.as_str().to_owned()).collect(),
        locales: audience.locales.clone(),
        signed_in_only: audience.signed_in_only,
        has_user: audience.user.is_some(),
        user_id: audience
            .user
            .as_ref()
            .map(|user| user.id)
            .filter(|id| !id.is_nil()),
    }
}

/// `(target, target_param, url)` columns of an action.
pub(super) fn action_columns(
    action: &PushAction,
) -> (Option<&'static str>, Option<String>, Option<String>) {
    match action {
        PushAction::Inbox | PushAction::AppUpdate => (None, None, None),
        PushAction::Screen { screen, param } => (Some(screen.key()), param.clone(), None),
        PushAction::WebUrl(url) => (None, None, Some(url.clone())),
    }
}

impl PgPushRepository {
    /// Counts per push and platform, for `ids`.
    async fn stats_for(&self, ids: &[Uuid]) -> AppResult<HashMap<Uuid, PushStats>> {
        let rows: Vec<(Uuid, String, i64, i64, i64, i64, i64)> = sqlx::query_as(
            "SELECT push_id, platform, count(*),
                    count(*) FILTER (WHERE status = 'sent'),
                    count(*) FILTER (WHERE status = 'failed'),
                    count(received_at), count(opened_at)
             FROM push_recipients WHERE push_id = ANY($1)
             GROUP BY push_id, platform ORDER BY platform",
        )
        .bind(ids)
        .fetch_all(&self.pool)
        .await
        .map_err(db_error)?;
        let mut stats: HashMap<Uuid, PushStats> = HashMap::new();
        let count = |value: i64| u64::try_from(value).unwrap_or_default();
        for (push_id, platform, targeted, sent, failed, received, opened) in rows {
            let counts = PushCounts {
                targeted: count(targeted),
                sent: count(sent),
                failed: count(failed),
                received: count(received),
                opened: count(opened),
            };
            let entry = stats.entry(push_id).or_default();
            entry.total.targeted += counts.targeted;
            entry.total.sent += counts.sent;
            entry.total.failed += counts.failed;
            entry.total.received += counts.received;
            entry.total.opened += counts.opened;
            entry.by_platform.push((platform.parse()?, counts));
        }
        Ok(stats)
    }

    async fn insert_row(&self, push: &Push) -> AppResult<()> {
        let (target, target_param, url) = action_columns(&push.action);
        let platforms: Vec<&str> = push.audience.platforms.iter().map(|p| p.as_str()).collect();
        sqlx::query(
            "INSERT INTO pushes (id, title, body, image_url, action, target, target_param, url,
                 platforms, locales, user_id, user_email, signed_in_only, status, scheduled_at,
                 revision, created_at, created_by, updated_at, updated_by)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16,
                     $17, $18, $19, $20)",
        )
        .bind(push.id)
        .bind(Json(&push.title))
        .bind(Json(&push.body))
        .bind(&push.image_url)
        .bind(push.action.kind())
        .bind(target)
        .bind(target_param)
        .bind(url)
        .bind(platforms)
        .bind(&push.audience.locales)
        .bind(push.audience.user.as_ref().map(|user| user.id))
        .bind(push.audience.user.as_ref().map(|user| user.email.as_str()))
        .bind(push.audience.signed_in_only)
        .bind(push.status.as_str())
        .bind(push.scheduled_at)
        .bind(to_i32(push.revision, "revision")?)
        .bind(push.created_at)
        .bind(push.created_by)
        .bind(push.updated_at)
        .bind(push.updated_by)
        .execute(&self.pool)
        .await
        .map_err(db_error)?;
        Ok(())
    }
}

#[async_trait]
impl PushRepository for PgPushRepository {
    async fn list(&self, filter: &PushFilter, page: &PageRequest) -> AppResult<Page<Push>> {
        let rows: Vec<PushRow> = sqlx::query_as(concat!(
            "SELECT ",
            push_columns!(),
            " FROM pushes
             WHERE ($1::text IS NULL OR status = $1)
               AND ($2::timestamptz IS NULL OR (created_at, id) < ($2, $3))
             ORDER BY created_at DESC, id DESC
             LIMIT $4"
        ))
        .bind(filter.status.map(PushStatus::as_str))
        .bind(page.after.map(|cursor| cursor.created_at))
        .bind(page.after.map(|cursor| cursor.id))
        .bind(page.fetch_size())
        .fetch_all(&self.pool)
        .await
        .map_err(db_error)?;
        let ids: Vec<Uuid> = rows.iter().map(|row| row.id).collect();
        let mut stats = self.stats_for(&ids).await?;
        let pushes = rows
            .into_iter()
            .map(|row| {
                let push_stats = stats.remove(&row.id).unwrap_or_default();
                to_push(row, push_stats)
            })
            .collect::<AppResult<Vec<_>>>()?;
        Ok(Page::from_rows(pushes, page))
    }

    async fn get(&self, id: Uuid) -> AppResult<Option<Push>> {
        let row: Option<PushRow> = sqlx::query_as(concat!(
            "SELECT ",
            push_columns!(),
            " FROM pushes WHERE id = $1"
        ))
        .bind(id)
        .fetch_optional(&self.pool)
        .await
        .map_err(db_error)?;
        let Some(row) = row else {
            return Ok(None);
        };
        let stats = self.stats_for(&[id]).await?.remove(&id).unwrap_or_default();
        to_push(row, stats).map(Some)
    }

    async fn insert(&self, push: &Push) -> AppResult<()> {
        self.insert_row(push).await
    }

    async fn update(&self, push: &Push) -> AppResult<bool> {
        let (target, target_param, url) = action_columns(&push.action);
        let platforms: Vec<&str> = push.audience.platforms.iter().map(|p| p.as_str()).collect();
        let result = sqlx::query(
            "UPDATE pushes SET title = $2, body = $3, image_url = $4, action = $5, target = $6,
                 target_param = $7, url = $8, platforms = $9, locales = $10, user_id = $11,
                 user_email = $12, signed_in_only = $13, status = $14, scheduled_at = $15,
                 revision = $16, updated_at = $17, updated_by = $18
             WHERE id = $1 AND revision = $16 - 1 AND status IN ('draft', 'scheduled')",
        )
        .bind(push.id)
        .bind(Json(&push.title))
        .bind(Json(&push.body))
        .bind(&push.image_url)
        .bind(push.action.kind())
        .bind(target)
        .bind(target_param)
        .bind(url)
        .bind(platforms)
        .bind(&push.audience.locales)
        .bind(push.audience.user.as_ref().map(|user| user.id))
        .bind(push.audience.user.as_ref().map(|user| user.email.as_str()))
        .bind(push.audience.signed_in_only)
        .bind(push.status.as_str())
        .bind(push.scheduled_at)
        .bind(to_i32(push.revision, "revision")?)
        .bind(push.updated_at)
        .bind(push.updated_by)
        .execute(&self.pool)
        .await
        .map_err(db_error)?;
        Ok(result.rows_affected() == 1)
    }

    async fn delete_draft(&self, id: Uuid) -> AppResult<bool> {
        let result = sqlx::query("DELETE FROM pushes WHERE id = $1 AND status = 'draft'")
            .bind(id)
            .execute(&self.pool)
            .await
            .map_err(db_error)?;
        Ok(result.rows_affected() == 1)
    }

    async fn set_status(
        &self,
        id: Uuid,
        from: &[PushStatus],
        to: PushStatus,
        at: DateTime<Utc>,
    ) -> AppResult<bool> {
        let from: Vec<&str> = from.iter().map(|status| status.as_str()).collect();
        let result = sqlx::query(
            "UPDATE pushes SET status = $3,
                 sent_at = CASE WHEN $3 = 'sending' THEN coalesce(sent_at, $4) ELSE sent_at END,
                 finished_at = CASE WHEN $3 IN ('sent', 'stopped') THEN $4 ELSE finished_at END
             WHERE id = $1 AND status = ANY($2)",
        )
        .bind(id)
        .bind(from)
        .bind(to.as_str())
        .bind(at)
        .execute(&self.pool)
        .await
        .map_err(db_error)?;
        Ok(result.rows_affected() == 1)
    }

    async fn set_error(&self, id: Uuid, error: Option<&str>) -> AppResult<()> {
        sqlx::query("UPDATE pushes SET last_error = $2 WHERE id = $1")
            .bind(id)
            .bind(error)
            .execute(&self.pool)
            .await
            .map_err(db_error)?;
        Ok(())
    }

    async fn find_user(&self, email: &str) -> AppResult<Option<AudienceUser>> {
        let row: Option<(Uuid, String)> =
            sqlx::query_as("SELECT id, email FROM app_users WHERE lower(email) = lower($1)")
                .bind(email)
                .fetch_optional(&self.pool)
                .await
                .map_err(db_error)?;
        Ok(row.map(|(id, email)| AudienceUser { id, email }))
    }

    async fn count_audience(&self, audience: &Audience) -> AppResult<u64> {
        let binds = audience_binds(audience);
        let count: i64 = sqlx::query_scalar(concat!(
            "SELECT count(*) FROM app_devices d WHERE ",
            audience_matches!()
        ))
        .bind(binds.platforms)
        .bind(binds.locales)
        .bind(binds.signed_in_only)
        .bind(binds.has_user)
        .bind(binds.user_id)
        .fetch_one(&self.pool)
        .await
        .map_err(db_error)?;
        Ok(u64::try_from(count).unwrap_or_default())
    }

    async fn choose_recipients(&self, push: &Push, now: DateTime<Utc>) -> AppResult<u64> {
        let binds = audience_binds(&push.audience);
        let result = sqlx::query(concat!(
            "WITH claimed AS (
                 UPDATE pushes SET recipients_chosen_at = $7
                 WHERE id = $6 AND recipients_chosen_at IS NULL
                 RETURNING id
             )
             INSERT INTO push_recipients (id, push_id, device_id, user_id, platform, locale, token)
             SELECT gen_random_uuid(), claimed.id, d.id, d.user_id, d.platform, d.locale, d.push_token
             FROM claimed, app_devices d
             WHERE ",
            audience_matches!(),
            " ON CONFLICT (push_id, device_id) DO NOTHING"
        ))
        .bind(binds.platforms)
        .bind(binds.locales)
        .bind(binds.signed_in_only)
        .bind(binds.has_user)
        .bind(binds.user_id)
        .bind(push.id)
        .bind(now)
        .execute(&self.pool)
        .await
        .map_err(db_error)?;
        Ok(result.rows_affected())
    }

    async fn pending_recipients(&self, push_id: Uuid, limit: u32) -> AppResult<Vec<Recipient>> {
        let rows: Vec<(Uuid, Option<Uuid>, String, Option<String>, Option<String>)> =
            sqlx::query_as(
                "SELECT id, device_id, platform, locale, token FROM push_recipients
                 WHERE push_id = $1 AND status = 'pending'
                 ORDER BY id LIMIT $2",
            )
            .bind(push_id)
            .bind(i64::from(limit))
            .fetch_all(&self.pool)
            .await
            .map_err(db_error)?;
        rows.into_iter()
            .map(|(id, device_id, platform, locale, token)| {
                Ok(Recipient {
                    id: Some(id),
                    device_id: device_id.unwrap_or(Uuid::nil()),
                    platform: platform.parse()?,
                    locale,
                    token: token.unwrap_or_default(),
                })
            })
            .collect()
    }

    async fn record_results(
        &self,
        results: &[(Recipient, SendResult)],
        now: DateTime<Utc>,
    ) -> AppResult<()> {
        let mut tx = self.pool.begin().await.map_err(db_error)?;
        for (recipient, result) in results {
            let (status, error) = match result {
                SendResult::Sent => ("sent", None),
                SendResult::InvalidToken => ("failed", Some("The token is no longer valid.")),
                SendResult::Rejected(reason) | SendResult::Unavailable(reason) => {
                    ("failed", Some(reason.as_str()))
                }
            };
            if let Some(id) = recipient.id {
                // The token is not needed once tried.
                sqlx::query(
                    "UPDATE push_recipients SET status = $2, error = $3, tried_at = $4, token = NULL
                     WHERE id = $1 AND status = 'pending'",
                )
                .bind(id)
                .bind(status)
                .bind(error)
                .bind(now)
                .execute(&mut *tx)
                .await
                .map_err(db_error)?;
            }
            if *result == SendResult::InvalidToken {
                sqlx::query(
                    "UPDATE app_devices SET push_token = NULL WHERE id = $1 AND push_token = $2",
                )
                .bind(recipient.device_id)
                .bind(&recipient.token)
                .execute(&mut *tx)
                .await
                .map_err(db_error)?;
            }
        }
        tx.commit().await.map_err(db_error)?;
        Ok(())
    }

    async fn devices_of(&self, user_id: Uuid, limit: usize) -> AppResult<Vec<Recipient>> {
        let rows: Vec<(Uuid, String, Option<String>, String)> = sqlx::query_as(
            "SELECT id, platform, locale, push_token FROM app_devices
             WHERE user_id = $1 AND push_token IS NOT NULL AND platform IN ('android', 'ios')
             ORDER BY last_seen_at DESC LIMIT $2",
        )
        .bind(user_id)
        .bind(i64::try_from(limit).unwrap_or(i64::MAX))
        .fetch_all(&self.pool)
        .await
        .map_err(db_error)?;
        rows.into_iter()
            .map(|(device_id, platform, locale, token)| {
                Ok(Recipient {
                    id: None,
                    device_id,
                    platform: platform.parse()?,
                    locale,
                    token,
                })
            })
            .collect()
    }

    async fn test_devices(
        &self,
        platform: Option<Platform>,
        limit: usize,
    ) -> AppResult<Vec<Recipient>> {
        let rows: Vec<(Uuid, String, Option<String>, String)> = sqlx::query_as(
            "SELECT id, platform, locale, push_token FROM app_devices
             WHERE (test_build OR test_marked) AND push_token IS NOT NULL
               AND platform IN ('android', 'ios')
               AND ($1::text IS NULL OR platform = $1)
             ORDER BY last_seen_at DESC LIMIT $2",
        )
        .bind(platform.map(Platform::as_str))
        .bind(i64::try_from(limit).unwrap_or(i64::MAX))
        .fetch_all(&self.pool)
        .await
        .map_err(db_error)?;
        rows.into_iter()
            .map(|(device_id, platform, locale, token)| {
                Ok(Recipient {
                    id: None,
                    device_id,
                    platform: platform.parse()?,
                    locale,
                    token,
                })
            })
            .collect()
    }

    async fn test_device_counts(&self) -> AppResult<TestDeviceCounts> {
        let (android, ios): (i64, i64) = sqlx::query_as(
            "SELECT count(*) FILTER (WHERE platform = 'android'),
                    count(*) FILTER (WHERE platform = 'ios')
             FROM app_devices
             WHERE (test_build OR test_marked) AND push_token IS NOT NULL",
        )
        .fetch_one(&self.pool)
        .await
        .map_err(db_error)?;
        Ok(TestDeviceCounts {
            android: android.unsigned_abs(),
            ios: ios.unsigned_abs(),
        })
    }

    async fn record_event(&self, installation_id: Uuid, event: &PushEvent) -> AppResult<bool> {
        let column = match event.kind {
            PushEventKind::Received => "received",
            PushEventKind::Opened | PushEventKind::ListOpened => "opened",
        };
        let result = sqlx::query(
            "UPDATE push_recipients r SET
                 received_at = CASE WHEN $3 = 'received' THEN coalesce(r.received_at, $4) ELSE r.received_at END,
                 opened_at = CASE WHEN $3 = 'opened' THEN coalesce(r.opened_at, $4) ELSE r.opened_at END,
                 read_at = CASE WHEN $3 = 'opened' THEN coalesce(r.read_at, $4) ELSE r.read_at END
             FROM app_devices d
             WHERE r.device_id = d.id AND d.installation_id = $1 AND r.push_id = $2
               AND r.status = 'sent'",
        )
        .bind(installation_id)
        .bind(event.push_id)
        .bind(column)
        .bind(event.at)
        .execute(&self.pool)
        .await
        .map_err(db_error)?;
        Ok(result.rows_affected() > 0)
    }

    async fn inbox(&self, reader: &InboxReader, limit: usize) -> AppResult<Vec<InboxItem>> {
        let rows: Vec<InboxRow> = sqlx::query_as(concat!(
            "SELECT p.id, p.title, p.body, p.image_url, p.action, p.target, p.target_param, p.url,
                    mine.sent_at, mine.read_at
             FROM (SELECT r.push_id, min(r.tried_at) AS sent_at, min(r.read_at) AS read_at
                   FROM push_recipients r
                   WHERE r.id IN (",
            inbox_rows!(),
            ")
                   GROUP BY r.push_id
                   ORDER BY sent_at DESC, r.push_id DESC
                   LIMIT $3) mine
             JOIN pushes p ON p.id = mine.push_id
             ORDER BY mine.sent_at DESC, p.id DESC"
        ))
        .bind(reader.user_id)
        .bind(reader.installation_id)
        .bind(i64::try_from(limit).unwrap_or(i64::MAX))
        .fetch_all(&self.pool)
        .await
        .map_err(db_error)?;
        rows.into_iter().map(InboxRow::into_item).collect()
    }

    async fn mark_read(
        &self,
        reader: &InboxReader,
        push_ids: Option<&[Uuid]>,
        at: DateTime<Utc>,
    ) -> AppResult<()> {
        sqlx::query(concat!(
            "UPDATE push_recipients SET read_at = $3
             WHERE read_at IS NULL AND ($4::uuid[] IS NULL OR push_id = ANY($4))
               AND id IN (",
            inbox_rows!(),
            ")"
        ))
        .bind(reader.user_id)
        .bind(reader.installation_id)
        .bind(at)
        .bind(push_ids)
        .execute(&self.pool)
        .await
        .map_err(db_error)?;
        Ok(())
    }
}
