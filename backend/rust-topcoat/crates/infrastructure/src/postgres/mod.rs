//! PostgreSQL repositories. Queries are checked at runtime (`sqlx::query_as`),
//! so building the project never needs a live database.

/// SQL for "this row has status `$1` as of `$2`" (`hidden`, `scheduled`,
/// `live`, `ended`; `NULL`: any), for tables with `active`, `starts_at` and
/// `ends_at`. Matches `app_domain::shared::ScheduleStatus::of`.
macro_rules! schedule_status_matches {
    () => {
        "(CASE $1::text
            WHEN 'hidden' THEN NOT active
            WHEN 'scheduled' THEN active AND starts_at > $2
            WHEN 'live' THEN active AND starts_at <= $2 AND (ends_at IS NULL OR ends_at > $2)
            WHEN 'ended' THEN active AND ends_at <= $2
            ELSE TRUE
          END)"
    };
}

mod accounts;
mod admins;
mod app_analytics;
mod app_errors;
mod app_status;
mod audit;
mod backups;
mod banners;
mod captcha;
mod devices;
mod email_templates;
mod faqs;
mod features;
mod feedback;
mod files;
mod jobs;
mod landing;
mod legal;
mod login_analytics;
mod media;
mod notices;
mod outgoing_calls;
mod pages;
mod push;
mod push_templates;
mod rate_limits;
mod roles;
mod server_errors;
mod sessions;
mod settings;
mod system_health;
mod tokens;
mod two_factor;
mod users;
mod web_analytics;

pub use accounts::{
    PgAccountRepository, PgAppCodeRepository, PgAppTokenRepository, PgSignInHistoryRepository,
};
pub use admins::PgAdminRepository;
pub use app_analytics::PgAppAnalyticsRepository;
pub use app_errors::PgAppErrorRepository;
pub use app_status::PgAppStatusRepository;
pub use audit::PgAuditRepository;
pub use backups::PgBackupRepository;
pub use banners::PgBannerRepository;
pub use captcha::PgUsedCaptchas;
pub use devices::PgDeviceRepository;
pub use email_templates::PgEmailTemplateRepository;
pub use faqs::PgFaqRepository;
pub use features::PgFeatureRepository;
pub use feedback::PgFeedbackRepository;
pub use files::PgFileRepository;
pub use jobs::PgJobRepository;
pub use landing::PgLandingRepository;
pub use legal::PgLegalRepository;
pub use login_analytics::PgLoginAnalyticsRepository;
pub use media::{PgMediaRepository, PgMediaUsage};
pub use notices::PgNoticeRepository;
pub use outgoing_calls::PgOutgoingCallRepository;
pub use pages::PgPageRepository;
pub use push::PgPushRepository;
pub use push_templates::PgPushTemplateRepository;
pub use rate_limits::PgRateLimitRepository;
pub use roles::PgRoleRepository;
pub use server_errors::PgServerErrorRepository;
pub use sessions::PgSessionRepository;
pub use settings::PgSettingsRepository;
pub use system_health::PgSystemHealthRepository;
pub use tokens::PgOneTimeTokenRepository;
pub use two_factor::PgTwoFactorRepository;
pub use users::PgUserRepository;
pub use web_analytics::PgWebAnalyticsRepository;

use app_core::error::AppError;

/// Maps a driver error to the domain error. Unique violations become `conflict`;
/// everything else is logged by the caller as `internal`.
fn db_error(error: sqlx::Error) -> AppError {
    if let sqlx::Error::Database(db) = &error
        && db.is_unique_violation()
    {
        return AppError::Conflict("This record already exists.".into());
    }
    AppError::internal(error)
}

/// Converts a stored INTEGER to the domain's unsigned value.
fn to_u32(value: i32, column: &str) -> Result<u32, AppError> {
    u32::try_from(value).map_err(|_| AppError::internal(format!("negative value in `{column}`")))
}

fn to_i32(value: u32, field: &str) -> Result<i32, AppError> {
    i32::try_from(value).map_err(|_| AppError::field(field, "The number is too large."))
}

/// Escapes `%`, `_` and `\` so user text is matched literally by `ILIKE`.
fn like_pattern(text: &str) -> String {
    let escaped = text
        .replace('\\', "\\\\")
        .replace('%', "\\%")
        .replace('_', "\\_");
    format!("%{escaped}%")
}

#[cfg(test)]
mod tests {
    use super::like_pattern;

    #[test]
    fn like_pattern_escapes_wildcards() {
        assert_eq!(like_pattern("50%_off"), "%50\\%\\_off%");
    }
}
