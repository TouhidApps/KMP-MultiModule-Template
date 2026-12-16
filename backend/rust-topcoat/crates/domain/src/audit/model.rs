use std::{fmt, str::FromStr};

use app_core::{
    error::AppError,
    pagination::{Cursor, Keyed},
};
use chrono::{DateTime, Utc};
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuditAction {
    AdminSignedIn,
    AdminSignedOut,
    UserSuspended,
    UserReactivated,
    MaintenanceUpdated,
    ReleasePolicyUpdated,
    AdminRegistered,
    AdminApproved,
    AdminDisabled,
    AdminEnabled,
    PasswordReset,
    AdminRoleChanged,
    RoleCreated,
    RoleUpdated,
    RoleDeleted,
    SettingsUpdated,
    JobRetried,
    JobCancelled,
    JobRunNow,
    ScheduleEnabled,
    ScheduleDisabled,
    ProfileUpdated,
    EmailChanged,
    PasswordChanged,
    OtherSessionsSignedOut,
    TwoFactorEnabled,
    TwoFactorDisabled,
    RecoveryCodesRegenerated,
    RecoveryCodeUsed,
    FeatureSwitchUpdated,
    UserSignedOutEverywhere,
    UsersExported,
    PageCreated,
    PageUpdated,
    PageDeleted,
    LegalDraftCreated,
    LegalDraftSaved,
    LegalDraftDeleted,
    LegalPublished,
    FaqCreated,
    FaqUpdated,
    FaqDeleted,
    FaqMoved,
    FaqsImported,
    NoticeCreated,
    NoticeUpdated,
    NoticeEnded,
    NoticeDeleted,
    BannerCreated,
    BannerUpdated,
    BannerEnded,
    BannerDeleted,
    MediaUploaded,
    MediaUpdated,
    MediaDeleted,
    PushCreated,
    PushUpdated,
    PushDeleted,
    PushTested,
    PushSent,
    PushScheduled,
    PushUnscheduled,
    PushStopped,
    DeviceTestMarked,
    DeviceTestUnmarked,
    PushTemplateCreated,
    PushTemplateUpdated,
    PushTemplateDeleted,
    EmailTemplateUpdated,
    EmailTemplateReset,
    FeedbackStatusChanged,
    FeedbackDeleted,
}

impl AuditAction {
    pub const ALL: [Self; 72] = [
        Self::AdminSignedIn,
        Self::AdminSignedOut,
        Self::UserSuspended,
        Self::UserReactivated,
        Self::MaintenanceUpdated,
        Self::ReleasePolicyUpdated,
        Self::AdminRegistered,
        Self::AdminApproved,
        Self::AdminDisabled,
        Self::AdminEnabled,
        Self::PasswordReset,
        Self::AdminRoleChanged,
        Self::RoleCreated,
        Self::RoleUpdated,
        Self::RoleDeleted,
        Self::SettingsUpdated,
        Self::JobRetried,
        Self::JobCancelled,
        Self::JobRunNow,
        Self::ScheduleEnabled,
        Self::ScheduleDisabled,
        Self::ProfileUpdated,
        Self::EmailChanged,
        Self::PasswordChanged,
        Self::OtherSessionsSignedOut,
        Self::TwoFactorEnabled,
        Self::TwoFactorDisabled,
        Self::RecoveryCodesRegenerated,
        Self::RecoveryCodeUsed,
        Self::FeatureSwitchUpdated,
        Self::UserSignedOutEverywhere,
        Self::UsersExported,
        Self::PageCreated,
        Self::PageUpdated,
        Self::PageDeleted,
        Self::LegalDraftCreated,
        Self::LegalDraftSaved,
        Self::LegalDraftDeleted,
        Self::LegalPublished,
        Self::FaqCreated,
        Self::FaqUpdated,
        Self::FaqDeleted,
        Self::FaqMoved,
        Self::FaqsImported,
        Self::NoticeCreated,
        Self::NoticeUpdated,
        Self::NoticeEnded,
        Self::NoticeDeleted,
        Self::BannerCreated,
        Self::BannerUpdated,
        Self::BannerEnded,
        Self::BannerDeleted,
        Self::MediaUploaded,
        Self::MediaUpdated,
        Self::MediaDeleted,
        Self::PushCreated,
        Self::PushUpdated,
        Self::PushDeleted,
        Self::PushTested,
        Self::PushSent,
        Self::PushScheduled,
        Self::PushUnscheduled,
        Self::PushStopped,
        Self::DeviceTestMarked,
        Self::DeviceTestUnmarked,
        Self::PushTemplateCreated,
        Self::PushTemplateUpdated,
        Self::PushTemplateDeleted,
        Self::EmailTemplateUpdated,
        Self::EmailTemplateReset,
        Self::FeedbackStatusChanged,
        Self::FeedbackDeleted,
    ];

    /// The value stored in the database and used in filters.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::AdminSignedIn => "admin.signed_in",
            Self::AdminSignedOut => "admin.signed_out",
            Self::UserSuspended => "user.suspended",
            Self::UserReactivated => "user.reactivated",
            Self::MaintenanceUpdated => "app_status.maintenance_updated",
            Self::ReleasePolicyUpdated => "app_status.release_policy_updated",
            Self::AdminRegistered => "admin.registered",
            Self::AdminApproved => "admin.approved",
            Self::AdminDisabled => "admin.disabled",
            Self::AdminEnabled => "admin.enabled",
            Self::PasswordReset => "admin.password_reset",
            Self::AdminRoleChanged => "admin.role_changed",
            Self::RoleCreated => "role.created",
            Self::RoleUpdated => "role.updated",
            Self::RoleDeleted => "role.deleted",
            Self::SettingsUpdated => "settings.updated",
            Self::JobRetried => "job.retried",
            Self::JobCancelled => "job.cancelled",
            Self::JobRunNow => "job.run_now",
            Self::ScheduleEnabled => "schedule.enabled",
            Self::ScheduleDisabled => "schedule.disabled",
            Self::ProfileUpdated => "admin.profile_updated",
            Self::EmailChanged => "admin.email_changed",
            Self::PasswordChanged => "admin.password_changed",
            Self::OtherSessionsSignedOut => "admin.other_sessions_signed_out",
            Self::TwoFactorEnabled => "admin.two_factor_enabled",
            Self::TwoFactorDisabled => "admin.two_factor_disabled",
            Self::RecoveryCodesRegenerated => "admin.recovery_codes_regenerated",
            Self::RecoveryCodeUsed => "admin.recovery_code_used",
            Self::FeatureSwitchUpdated => "features.updated",
            Self::UserSignedOutEverywhere => "user.signed_out_everywhere",
            Self::UsersExported => "user.exported",
            Self::PageCreated => "page.created",
            Self::PageUpdated => "page.updated",
            Self::PageDeleted => "page.deleted",
            Self::LegalDraftCreated => "legal.draft_created",
            Self::LegalDraftSaved => "legal.draft_saved",
            Self::LegalDraftDeleted => "legal.draft_deleted",
            Self::LegalPublished => "legal.published",
            Self::FaqCreated => "faq.created",
            Self::FaqUpdated => "faq.updated",
            Self::FaqDeleted => "faq.deleted",
            Self::FaqMoved => "faq.moved",
            Self::FaqsImported => "faq.imported",
            Self::NoticeCreated => "notice.created",
            Self::NoticeUpdated => "notice.updated",
            Self::NoticeEnded => "notice.ended",
            Self::NoticeDeleted => "notice.deleted",
            Self::BannerCreated => "banner.created",
            Self::BannerUpdated => "banner.updated",
            Self::BannerEnded => "banner.ended",
            Self::BannerDeleted => "banner.deleted",
            Self::MediaUploaded => "media.uploaded",
            Self::MediaUpdated => "media.updated",
            Self::MediaDeleted => "media.deleted",
            Self::PushCreated => "push.created",
            Self::PushUpdated => "push.updated",
            Self::PushDeleted => "push.deleted",
            Self::PushTested => "push.tested",
            Self::PushSent => "push.sent",
            Self::PushScheduled => "push.scheduled",
            Self::PushUnscheduled => "push.unscheduled",
            Self::PushStopped => "push.stopped",
            Self::DeviceTestMarked => "device.test_marked",
            Self::DeviceTestUnmarked => "device.test_unmarked",
            Self::PushTemplateCreated => "push_template.created",
            Self::PushTemplateUpdated => "push_template.updated",
            Self::PushTemplateDeleted => "push_template.deleted",
            Self::EmailTemplateUpdated => "email_template.updated",
            Self::EmailTemplateReset => "email_template.reset",
            Self::FeedbackStatusChanged => "feedback.status_changed",
            Self::FeedbackDeleted => "feedback.deleted",
        }
    }

    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::AdminSignedIn => "Signed in",
            Self::AdminSignedOut => "Signed out",
            Self::UserSuspended => "Suspended user",
            Self::UserReactivated => "Reactivated user",
            Self::MaintenanceUpdated => "Updated maintenance",
            Self::ReleasePolicyUpdated => "Updated release policy",
            Self::AdminRegistered => "Requested an account",
            Self::AdminApproved => "Approved admin",
            Self::AdminDisabled => "Disabled admin",
            Self::AdminEnabled => "Enabled admin",
            Self::PasswordReset => "Reset password",
            Self::AdminRoleChanged => "Changed admin role",
            Self::RoleCreated => "Created role",
            Self::RoleUpdated => "Updated role",
            Self::RoleDeleted => "Deleted role",
            Self::SettingsUpdated => "Changed settings",
            Self::JobRetried => "Retried job",
            Self::JobCancelled => "Cancelled job",
            Self::JobRunNow => "Started job",
            Self::ScheduleEnabled => "Resumed schedule",
            Self::ScheduleDisabled => "Paused schedule",
            Self::ProfileUpdated => "Changed own name",
            Self::EmailChanged => "Changed own email",
            Self::PasswordChanged => "Changed own password",
            Self::OtherSessionsSignedOut => "Signed out other sessions",
            Self::TwoFactorEnabled => "Turned on two-step sign-in",
            Self::TwoFactorDisabled => "Turned off two-step sign-in",
            Self::RecoveryCodesRegenerated => "Made new recovery codes",
            Self::RecoveryCodeUsed => "Signed in with a recovery code",
            Self::FeatureSwitchUpdated => "Changed a feature switch",
            Self::UserSignedOutEverywhere => "Signed a user out everywhere",
            Self::UsersExported => "Exported users",
            Self::PageCreated => "Created a page",
            Self::PageUpdated => "Changed a page",
            Self::PageDeleted => "Deleted a page",
            Self::LegalDraftCreated => "Started a legal draft",
            Self::LegalDraftSaved => "Saved a legal draft",
            Self::LegalDraftDeleted => "Deleted a legal draft",
            Self::LegalPublished => "Published a legal version",
            Self::FaqCreated => "Added a FAQ",
            Self::FaqUpdated => "Changed a FAQ",
            Self::FaqDeleted => "Deleted a FAQ",
            Self::FaqMoved => "Moved a FAQ",
            Self::FaqsImported => "Imported FAQs",
            Self::NoticeCreated => "Created a notice",
            Self::NoticeUpdated => "Changed a notice",
            Self::NoticeEnded => "Ended a notice",
            Self::NoticeDeleted => "Deleted a notice",
            Self::BannerCreated => "Created a banner",
            Self::BannerUpdated => "Changed a banner",
            Self::BannerEnded => "Ended a banner",
            Self::BannerDeleted => "Deleted a banner",
            Self::MediaUploaded => "Uploaded an image",
            Self::MediaUpdated => "Changed an image",
            Self::MediaDeleted => "Deleted an image",
            Self::PushCreated => "Wrote a push",
            Self::PushUpdated => "Changed a push",
            Self::PushDeleted => "Deleted a push draft",
            Self::PushTested => "Sent a test push",
            Self::PushSent => "Sent a push",
            Self::PushScheduled => "Scheduled a push",
            Self::PushUnscheduled => "Unscheduled a push",
            Self::PushStopped => "Stopped a push",
            Self::DeviceTestMarked => "Marked a test device",
            Self::DeviceTestUnmarked => "Unmarked a test device",
            Self::PushTemplateCreated => "Created a push template",
            Self::PushTemplateUpdated => "Edited a push template",
            Self::PushTemplateDeleted => "Deleted a push template",
            Self::EmailTemplateUpdated => "Edited an email",
            Self::EmailTemplateReset => "Reset an email to its built-in text",
            Self::FeedbackStatusChanged => "Changed the status of feedback",
            Self::FeedbackDeleted => "Deleted feedback",
        }
    }
}

impl FromStr for AuditAction {
    type Err = AppError;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        Self::ALL
            .into_iter()
            .find(|action| action.as_str() == value)
            .ok_or_else(|| AppError::field("action", "Unknown audit action."))
    }
}

impl fmt::Display for AuditAction {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// One immutable audit record.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditEntry {
    pub id: Uuid,
    pub actor_admin_id: Uuid,
    /// Copied at write time, so the entry still reads well if the admin is removed.
    pub actor_email: String,
    pub action: AuditAction,
    /// What was acted on, e.g. `user:0190…` or `platform:android`.
    pub target: Option<String>,
    pub created_at: DateTime<Utc>,
}

impl Keyed for AuditEntry {
    fn cursor(&self) -> Cursor {
        Cursor {
            created_at: self.created_at,
            id: self.id,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AuditFilter {
    pub action: Option<AuditAction>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_action_round_trips_through_its_stored_value() {
        for action in AuditAction::ALL {
            assert_eq!(action.as_str().parse::<AuditAction>().unwrap(), action);
        }
    }
}
