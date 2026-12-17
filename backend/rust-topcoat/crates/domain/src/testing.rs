//! In-memory repositories and fakes.
//!
//! Used by this crate's unit tests and, through the `testing` feature, by the
//! web crate's HTTP tests, so most tests run without a database.

use std::{
    collections::HashMap,
    sync::{
        Arc, Mutex, OnceLock,
        atomic::{AtomicBool, AtomicUsize, Ordering},
    },
};

use app_core::{
    clock::{Clock, FixedClock},
    config::SiteConfig,
    error::{AppError, AppResult},
    pagination::{Page, PageRequest},
};
use async_trait::async_trait;
use chrono::{DateTime, Duration, NaiveDate, Utc};
use uuid::Uuid;

use crate::{
    access::{BuiltinRole, PermissionCatalog, Role, RoleRepository, RoleSummary, RolesService},
    admins::AdminsService,
    app_analytics::{
        AppAnalyticsRepository, AppAnalyticsService, EventBatch, EventCount, EventKey, EventKind,
        VersionCount,
    },
    app_errors::{
        AppErrorRepository, AppErrorsService, ErrorCount, ErrorFilter, ErrorGroup, ErrorReport,
        ErrorSample, ErrorStatus, ErrorTotals, MAX_SAMPLES, SpikeQuery, hour_of,
    },
    app_status::{AppStatusRepository, AppStatusService, Maintenance, Platform, ReleasePolicy},
    audit::{AuditEntry, AuditFilter, AuditRepository, AuditService},
    auth::{
        Admin, AdminCredentials, AdminRepository, AdminSession, AdminStatus, AuthDeps, AuthService,
        EmailCodeService, OneTimeToken, OneTimeTokenRepository, PasswordHasher,
        PasswordResetService, RegistrationService, SessionKey, SessionRepository, TokenPurpose,
    },
    backups::{Backup, BackupRepository, BackupState, BackupStore, BackupsService},
    banners::{Banner, BannerFilter, BannerRepository, BannerStatus, BannersService},
    captcha::{SumCaptcha, UsedCaptchas},
    devices::{Device, DeviceCheckIn, DeviceFilter, DeviceRepository, DeviceStats, DevicesService},
    emails::{EmailService, EmailTemplateRepository, SavedEmail},
    faqs::{self, FaqRepository, FaqsService},
    features::{FeatureRepository, FeatureRule, FeatureSwitchService, StoredFeature},
    feedback::{
        Feedback, FeedbackFilter, FeedbackNote, FeedbackRepository, FeedbackService, FeedbackStatus,
    },
    files::{FileRepository, FileStorage, FilesService, StoredFile, UrlSigner},
    jobs::{
        Job, JobCatalog, JobFilter, JobHandlers, JobRepository, JobRunner, JobStatus, JobsService,
        ScheduleState, Scheduler,
    },
    landing::{Landing, LandingRepository, LandingService},
    legal::{
        AcceptanceCount, LegalAcceptance, LegalDocType, LegalRepository, LegalService, LegalVersion,
    },
    login_analytics::{
        Attempt, AttemptFilter, AttemptTally, Audience as LoginAudience, Funnel,
        LoginAnalyticsRepository, LoginAnalyticsService, Method as LoginMethod, Outcome,
    },
    media::{MediaFilter, MediaItem, MediaRepository, MediaService, MediaUsage, MediaUse},
    notices::{Notice, NoticeFilter, NoticeRepository, NoticeStatus, NoticesService},
    outgoing_calls::{
        CallBatch, CallFilter, CallRecorder, CallStats, OutgoingCall, OutgoingCallRepository,
        OutgoingCallsService,
    },
    pages::{self, PageRepository, PageSummary, PagesService},
    push::{
        Audience, AudienceUser, OutgoingPush, PUSH_PLATFORMS, Push, PushCounts, PushEvent,
        PushEventKind, PushFilter, PushRepository, PushSender, PushService, PushStats, PushStatus,
        Recipient, SendResult, SenderMode, TestDeviceCounts,
    },
    rate_limits::{
        BlockedCall, CallCounts, CallTally, Caller, CallerKind, RateLimitRepository,
        RateLimitsService,
    },
    registry::{feature_catalog, permission_catalog, settings_catalog},
    server_errors::{
        MAX_SAMPLES as MAX_SERVER_SAMPLES, ServerErrorFilter, ServerErrorGroup, ServerErrorReport,
        ServerErrorRepository, ServerErrorSample, ServerErrorTotals, ServerErrorsService,
    },
    settings::{SettingsRepository, SettingsService, StoredSettings},
    shared::{
        Email, Mailer, OutgoingEmail, PermissionSet, SecretGenerator, ServiceCheck, ServiceState,
    },
    system_health::{
        BackupHealth, CheckedService, CheckedServices, DatabaseHealth, PoolHealth, QueueHealth,
        ServerInfo, ServiceChecks, SystemHealthRepository, SystemHealthService, TableSize,
    },
    users::{
        AppUser, UserFilter, UserRepository, UserStats, UserStatus, UsersService,
        account::{
            AccountCredentials, AccountDeps, AccountRepository, AccountService, AppCodeRepository,
            AppTokenRepository, EmailCode, IdTokenVerifier, IdentityProvider, SignInEvent,
            SignInHistoryRepository, TokenPair, VerifiedIdentity,
        },
    },
    web_analytics::{WebAnalyticsRepository, WebAnalyticsService, WebCounts, WebKind},
};

/// The password of every admin made by [`InMemory::add_admin`].
pub const TEST_PASSWORD: &str = "test password 123";

/// A full set of in-memory dependencies sharing one fixed clock.
pub struct InMemory {
    pub clock: Arc<FixedClock>,
    pub admins: Arc<InMemoryAdmins>,
    pub roles: Arc<InMemoryRoles>,
    pub catalog: Arc<PermissionCatalog>,
    pub sessions: Arc<InMemorySessions>,
    pub tokens: Arc<InMemoryTokens>,
    pub users: Arc<InMemoryUsers>,
    pub audit: Arc<InMemoryAudit>,
    pub app_status: Arc<InMemoryAppStatus>,
    pub settings: Arc<InMemorySettings>,
    pub features: Arc<InMemoryFeatures>,
    pub pages: Arc<InMemoryPages>,
    pub faqs: Arc<InMemoryFaqs>,
    pub landing: Arc<InMemoryLanding>,
    pub notices: Arc<InMemoryNotices>,
    pub banners: Arc<InMemoryBanners>,
    pub media: Arc<InMemoryMedia>,
    pub pushes: Arc<InMemoryPushes>,
    pub push_sender: Arc<InMemoryPushSender>,
    pub push_templates: Arc<InMemoryPushTemplates>,
    pub email_templates: Arc<InMemoryEmailTemplates>,
    pub feedback: Arc<InMemoryFeedback>,
    pub app_analytics: Arc<InMemoryAppAnalytics>,
    pub web_analytics: Arc<InMemoryWebAnalytics>,
    pub login_analytics: Arc<InMemoryLoginAnalytics>,
    pub used_captchas: Arc<InMemoryUsedCaptchas>,
    pub app_errors: Arc<InMemoryAppErrors>,
    pub server_errors: Arc<InMemoryServerErrors>,
    /// What the adapters would fill.
    pub calls: Arc<CallRecorder>,
    pub outgoing_calls: Arc<InMemoryOutgoingCalls>,
    pub rate_limits: Arc<InMemoryRateLimits>,
    pub system: Arc<InMemorySystem>,
    pub backups: Arc<InMemoryBackups>,
    pub media_usage: Arc<InMemoryMediaUsage>,
    pub legal: Arc<InMemoryLegal>,
    /// One switch service for the account service and the web state, so an
    /// admin's change applies to sign-up at once.
    shared_features: OnceLock<Arc<FeatureSwitchService>>,
    pub storage: Arc<InMemoryStorage>,
    pub files: Arc<InMemoryFiles>,
    pub jobs: Arc<InMemoryJobs>,
    pub two_factor: Arc<InMemoryTwoFactor>,
    /// App user accounts; shares its rows with `users`.
    pub accounts: Arc<InMemoryAccounts>,
    pub app_tokens: Arc<InMemoryAppTokens>,
    pub devices: Arc<InMemoryDevices>,
    pub app_codes: Arc<InMemoryAppCodes>,
    pub sign_ins: Arc<InMemorySignIns>,
    pub hasher: Arc<PlainTextHasher>,
    pub mailer: Arc<RecordingMailer>,
    pub secrets: Arc<CountingSecrets>,
    pub site: SiteConfig,
}

impl InMemory {
    #[must_use]
    pub fn new() -> Self {
        let start = DateTime::from_timestamp(1_767_225_600, 0).expect("valid timestamp");
        let catalog = Arc::new(permission_catalog());
        let admin_rows = AdminRows::default();
        let roles = Arc::new(InMemoryRoles::seeded(&catalog, start, admin_rows.clone()));
        let users = Arc::<InMemoryUsers>::default();
        Self {
            clock: Arc::new(FixedClock::at(start)),
            admins: Arc::new(InMemoryAdmins {
                rows: admin_rows,
                roles: roles.clone(),
            }),
            roles,
            catalog,
            sessions: Arc::default(),
            tokens: Arc::default(),
            accounts: Arc::new(InMemoryAccounts {
                users: users.clone(),
                passwords: Mutex::default(),
                identities: Mutex::default(),
                photos: Mutex::default(),
            }),
            app_tokens: Arc::default(),
            devices: Arc::new(InMemoryDevices {
                users: users.clone(),
                rows: Mutex::default(),
            }),
            app_codes: Arc::default(),
            sign_ins: Arc::default(),
            users: users.clone(),
            audit: Arc::default(),
            app_status: Arc::default(),
            settings: Arc::default(),
            features: Arc::default(),
            pages: Arc::default(),
            faqs: Arc::default(),
            landing: Arc::default(),
            notices: Arc::default(),
            banners: Arc::default(),
            media: Arc::default(),
            pushes: Arc::default(),
            push_sender: Arc::default(),
            push_templates: Arc::default(),
            email_templates: Arc::default(),
            feedback: Arc::new(InMemoryFeedback {
                users: users.clone(),
                rows: Mutex::default(),
                notes: Mutex::default(),
            }),
            app_analytics: Arc::default(),
            web_analytics: Arc::default(),
            login_analytics: Arc::new(InMemoryLoginAnalytics {
                users: users.clone(),
                rows: Mutex::default(),
            }),
            used_captchas: Arc::default(),
            app_errors: Arc::default(),
            server_errors: Arc::default(),
            calls: Arc::default(),
            outgoing_calls: Arc::default(),
            rate_limits: Arc::default(),
            system: Arc::default(),
            backups: Arc::default(),
            media_usage: Arc::default(),
            legal: Arc::default(),
            shared_features: OnceLock::new(),
            storage: Arc::default(),
            files: Arc::default(),
            jobs: Arc::default(),
            two_factor: Arc::default(),
            hasher: Arc::new(PlainTextHasher),
            mailer: Arc::default(),
            secrets: Arc::default(),
            site: SiteConfig {
                app_name: "Test".into(),
                base_url: "http://localhost:3000".into(),
                registration_enabled: true,
                locales: app_core::locale::Locales::default(),
            },
        }
    }

    #[must_use]
    pub fn with_registration(mut self, enabled: bool) -> Self {
        self.site.registration_enabled = enabled;
        self
    }

    #[must_use]
    pub fn clock(&self) -> Arc<dyn Clock> {
        self.clock.clone()
    }

    #[must_use]
    pub fn audit_service(&self) -> AuditService {
        AuditService::new(self.audit.clone(), self.clock())
    }

    #[must_use]
    pub fn auth_deps(&self) -> AuthDeps {
        AuthDeps {
            admins: self.admins.clone(),
            roles: self.roles.clone(),
            sessions: self.sessions.clone(),
            tokens: self.tokens.clone(),
            hasher: self.hasher.clone(),
            emails: Arc::new(self.email_service()),
            secrets: self.secrets.clone(),
            audit: Arc::new(self.audit_service()),
            clock: self.clock(),
            site: self.site.clone(),
        }
    }

    #[must_use]
    pub fn auth_service(&self) -> AuthService {
        AuthService::new(self.auth_deps()).expect("the fake hasher never fails")
    }

    #[must_use]
    pub fn email_code_service(&self) -> EmailCodeService {
        EmailCodeService::new(self.auth_deps())
    }

    #[must_use]
    pub fn password_reset_service(&self) -> PasswordResetService {
        PasswordResetService::new(self.auth_deps())
    }

    #[must_use]
    pub fn registration_service(&self) -> RegistrationService {
        RegistrationService::new(self.auth_deps())
    }

    #[must_use]
    pub fn admins_service(&self) -> AdminsService {
        AdminsService::new(self.auth_deps())
    }

    #[must_use]
    pub fn devices_service(&self) -> DevicesService {
        DevicesService::new(
            self.devices.clone(),
            Arc::new(self.audit_service()),
            self.clock(),
        )
    }

    #[must_use]
    pub fn account_deps(&self) -> AccountDeps {
        AccountDeps {
            accounts: self.accounts.clone(),
            tokens: self.app_tokens.clone(),
            codes: self.app_codes.clone(),
            sign_ins: self.sign_ins.clone(),
            audit: Arc::new(self.audit_service()),
            hasher: self.hasher.clone(),
            emails: Arc::new(self.email_service()),
            secrets: self.secrets.clone(),
            id_tokens: Arc::new(FakeIdTokens),
            features: self.shared_feature_service(),
            clock: self.clock(),
            site: self.site.clone(),
        }
    }

    #[must_use]
    pub fn account_service(&self) -> AccountService {
        AccountService::new(self.account_deps()).expect("the fake hasher never fails")
    }

    #[must_use]
    pub fn two_factor_service(&self) -> crate::auth::TwoFactorService {
        crate::auth::TwoFactorService::new(self.auth_deps(), self.two_factor.clone())
    }

    /// Jobs for the declared catalog.
    #[must_use]
    pub fn jobs_service(&self) -> JobsService {
        self.jobs_service_with(Arc::new(crate::registry::job_catalog()))
    }

    #[must_use]
    pub fn jobs_service_with(&self, catalog: Arc<JobCatalog>) -> JobsService {
        JobsService::new(
            self.jobs.clone(),
            Arc::new(self.audit_service()),
            catalog,
            self.clock(),
        )
    }

    #[must_use]
    pub fn job_runner(&self, handlers: JobHandlers) -> JobRunner {
        JobRunner::new(self.jobs.clone(), handlers, self.clock())
    }

    #[must_use]
    pub fn scheduler(&self, catalog: Arc<JobCatalog>) -> Scheduler {
        Scheduler::new(self.jobs.clone(), catalog, self.clock())
    }

    #[must_use]
    pub fn files_service(&self) -> FilesService {
        FilesService::new(
            self.storage.clone(),
            self.files.clone(),
            UrlSigner::new(b"test signing key, never used outside tests"),
            self.clock(),
        )
    }

    #[must_use]
    pub fn feature_service(&self) -> FeatureSwitchService {
        FeatureSwitchService::new(
            self.features.clone(),
            Arc::new(self.audit_service()),
            Arc::new(feature_catalog()),
            self.clock(),
        )
    }

    /// The switch service the account service uses; give the same one to the
    /// web state.
    #[must_use]
    pub fn shared_feature_service(&self) -> Arc<FeatureSwitchService> {
        self.shared_features
            .get_or_init(|| Arc::new(self.feature_service()))
            .clone()
    }

    #[must_use]
    pub fn pages_service(&self) -> PagesService {
        PagesService::new(
            self.pages.clone(),
            Arc::new(self.audit_service()),
            self.clock(),
            self.site.locales.clone(),
        )
    }

    #[must_use]
    pub fn faqs_service(&self) -> FaqsService {
        FaqsService::new(
            self.faqs.clone(),
            Arc::new(self.audit_service()),
            self.clock(),
            self.site.locales.clone(),
        )
    }

    #[must_use]
    pub fn landing_service(&self) -> LandingService {
        LandingService::new(
            self.landing.clone(),
            Arc::new(self.audit_service()),
            self.clock(),
            self.site.locales.clone(),
            self.site.app_name.clone(),
        )
    }

    /// The library over [`Self::files_service`]'s fakes.
    #[must_use]
    pub fn media_service(&self) -> MediaService {
        MediaService::new(
            Arc::new(InMemoryMediaRows {
                rows: self.media.clone(),
                files: self.files.clone(),
            }),
            self.media_usage.clone(),
            Arc::new(self.files_service()),
            Arc::new(self.audit_service()),
            self.clock(),
        )
    }

    #[must_use]
    pub fn banners_service(&self) -> BannersService {
        BannersService::new(
            self.banners.clone(),
            Arc::new(self.audit_service()),
            self.clock(),
            self.site.locales.clone(),
        )
    }

    /// Pushes over the user and device fakes, sending with
    /// [`InMemoryPushSender`].
    #[must_use]
    pub fn push_service(&self) -> PushService {
        PushService::new(
            Arc::new(InMemoryPushRows {
                pushes: self.pushes.clone(),
                users: self.users.clone(),
                devices: self.devices.clone(),
            }),
            self.push_sender.clone(),
            Arc::new(self.jobs_service()),
            Arc::new(self.audit_service()),
            self.clock(),
            self.site.locales.clone(),
            &self.site.base_url,
        )
    }

    #[must_use]
    pub fn feedback_service(&self) -> FeedbackService {
        FeedbackService::new(
            self.feedback.clone(),
            Arc::new(self.files_service()),
            Arc::new(self.audit_service()),
            self.clock(),
        )
    }

    #[must_use]
    pub fn backups_service(&self, settings: Arc<SettingsService>) -> BackupsService {
        BackupsService::new(
            self.backups.clone(),
            self.backups.clone(),
            Arc::new(self.jobs_service()),
            settings,
            Arc::new(self.audit_service()),
            self.clock(),
        )
    }

    #[must_use]
    pub fn system_health_service(&self) -> SystemHealthService {
        let server = ServerInfo {
            version: env!("CARGO_PKG_VERSION"),
            commit: Some("2ed2b12"),
            started_at: self.clock.now(),
        };
        SystemHealthService::new(
            server,
            self.system.clone(),
            self.system.clone(),
            self.clock(),
        )
    }

    /// Pass the settings service the test changes: each one has its own cache.
    #[must_use]
    pub fn app_analytics_service(&self, settings: Arc<SettingsService>) -> AppAnalyticsService {
        AppAnalyticsService::new(self.app_analytics.clone(), settings, self.clock())
    }

    /// Pass the settings service the test changes: each one has its own cache.
    #[must_use]
    pub fn web_analytics_service(&self, settings: Arc<SettingsService>) -> WebAnalyticsService {
        WebAnalyticsService::new(self.web_analytics.clone(), settings, self.clock())
    }

    /// Pass the settings service the test changes: each one has its own cache.
    #[must_use]
    pub fn login_analytics_service(&self, settings: Arc<SettingsService>) -> LoginAnalyticsService {
        LoginAnalyticsService::new(self.login_analytics.clone(), settings, self.clock())
    }

    /// Pass the settings service the test changes: each one has its own cache.
    #[must_use]
    pub fn app_errors_service(&self, settings: Arc<SettingsService>) -> AppErrorsService {
        AppErrorsService::new(
            self.app_errors.clone(),
            settings,
            Arc::new(self.email_service()),
            Arc::new(self.audit_service()),
            self.clock(),
            &self.site.base_url,
        )
    }

    /// Pass the settings service the test changes: each one has its own cache.
    #[must_use]
    pub fn server_errors_service(&self, settings: Arc<SettingsService>) -> ServerErrorsService {
        ServerErrorsService::new(
            self.server_errors.clone(),
            settings,
            Arc::new(self.audit_service()),
            self.clock(),
        )
    }

    /// Pass the settings service the test changes: each one has its own cache.
    #[must_use]
    pub fn outgoing_calls_service(&self, settings: Arc<SettingsService>) -> OutgoingCallsService {
        OutgoingCallsService::new(
            self.calls.clone(),
            self.outgoing_calls.clone(),
            settings,
            self.clock(),
        )
    }

    /// Pass the settings service the test changes: each one has its own cache.
    #[must_use]
    pub fn rate_limits_service(&self, settings: Arc<SettingsService>) -> RateLimitsService {
        RateLimitsService::new(self.rate_limits.clone(), settings, self.clock())
    }

    #[must_use]
    pub fn captcha_service(&self) -> SumCaptcha {
        SumCaptcha::new(
            b"test captcha key, never used outside tests",
            self.used_captchas.clone(),
            self.clock(),
        )
    }

    /// Every email, sent to [`RecordingMailer`].
    #[must_use]
    pub fn email_service(&self) -> EmailService {
        self.email_service_with(self.mailer.clone())
    }

    #[must_use]
    pub fn email_service_with(&self, mailer: Arc<dyn Mailer>) -> EmailService {
        EmailService::new(
            self.email_templates.clone(),
            mailer,
            Arc::new(self.audit_service()),
            self.clock(),
            self.site.clone(),
        )
    }

    #[must_use]
    pub fn push_template_service(&self) -> crate::push::PushTemplateService {
        crate::push::PushTemplateService::new(
            self.push_templates.clone(),
            Arc::new(self.audit_service()),
            self.clock(),
            self.site.locales.clone(),
        )
    }

    #[must_use]
    pub fn notices_service(&self) -> NoticesService {
        NoticesService::new(
            self.notices.clone(),
            Arc::new(self.audit_service()),
            self.clock(),
            self.site.locales.clone(),
        )
    }

    #[must_use]
    pub fn legal_service(&self) -> LegalService {
        LegalService::new(
            self.legal.clone(),
            Arc::new(self.audit_service()),
            self.clock(),
            self.site.locales.clone(),
        )
    }

    #[must_use]
    pub fn settings_service(&self) -> SettingsService {
        SettingsService::new(
            self.settings.clone(),
            Arc::new(self.audit_service()),
            Arc::new(settings_catalog()),
            self.clock(),
            app_core::locale::Locales::default(),
        )
    }

    #[must_use]
    pub fn roles_service(&self) -> RolesService {
        RolesService::new(
            self.roles.clone(),
            Arc::new(self.audit_service()),
            self.catalog.clone(),
            self.clock(),
        )
    }

    /// Adds an **owner** with [`TEST_PASSWORD`], one second after the previous admin.
    pub async fn add_admin(&self, email: &str, status: AdminStatus) -> Admin {
        let role = self.roles.get(BuiltinRole::Owner.id());
        self.insert_admin(email, status, role).await
    }

    /// Adds an active admin with a built-in role.
    pub async fn add_admin_with_role(&self, email: &str, role: BuiltinRole) -> Admin {
        let role = self.roles.get(role.id());
        self.insert_admin(email, AdminStatus::Active, role).await
    }

    /// Adds an active admin with a new custom role holding exactly `permissions`.
    pub async fn add_admin_with_permissions(&self, email: &str, permissions: &[&str]) -> Admin {
        let role = Role {
            id: Uuid::now_v7(),
            builtin: None,
            name: format!("Custom for {email}"),
            description: String::new(),
            permissions: PermissionSet::from_keys(permissions.iter().copied()),
            created_at: self.clock.now(),
        };
        self.roles.insert(&role).await.expect("unique role name");
        self.insert_admin(email, AdminStatus::Active, role).await
    }

    async fn insert_admin(&self, email: &str, status: AdminStatus, role: Role) -> Admin {
        let offset = i64::try_from(self.admins.rows.lock().expect("lock").len()).expect("small");
        let admin = Admin {
            id: Uuid::now_v7(),
            email: Email::parse(email).expect("valid test email"),
            name: email.split('@').next().unwrap_or(email).to_owned(),
            role,
            status,
            created_at: self.clock.now() + Duration::seconds(offset),
        };
        let hash = self.hasher.hash(TEST_PASSWORD).expect("fake hasher");
        self.admins
            .insert(&admin, &hash)
            .await
            .expect("unique email");
        admin
    }

    #[must_use]
    pub fn admin_by_email(&self, email: &Email) -> Option<Admin> {
        let found = self
            .admins
            .rows
            .lock()
            .expect("lock")
            .iter()
            .find(|(admin, _)| &admin.email == email)
            .map(|(admin, _)| admin.clone());
        found.map(|admin| self.admins.with_current_role(admin))
    }

    #[must_use]
    pub fn users_service(&self) -> UsersService {
        UsersService::new(self.users.clone(), Arc::new(self.audit_service()))
    }

    #[must_use]
    pub fn app_status_service(&self) -> AppStatusService {
        AppStatusService::new(
            self.app_status.clone(),
            Arc::new(self.audit_service()),
            self.clock(),
        )
    }

    /// Adds an app user one second after the previous one, so order is stable.
    pub fn add_user(&self, email: &str, name: Option<&str>) -> AppUser {
        let mut users = self.users.0.lock().expect("lock");
        let offset = i64::try_from(users.len()).expect("small test data");
        let user = AppUser {
            id: Uuid::now_v7(),
            email: email.to_owned(),
            name: name.map(str::to_owned),
            status: UserStatus::Active,
            created_at: self.clock.now() + Duration::seconds(offset),
            last_sign_in_at: None,
        };
        users.push(user.clone());
        user
    }
}

impl Default for InMemory {
    fn default() -> Self {
        Self::new()
    }
}

/// Stores `plain:<password>`. Fast and obvious; never use outside tests.
#[derive(Debug, Default)]
pub struct PlainTextHasher;

impl PasswordHasher for PlainTextHasher {
    fn hash(&self, password: &str) -> AppResult<String> {
        Ok(format!("plain:{password}"))
    }

    fn verify(&self, password: &str, hash: &str) -> bool {
        hash.strip_prefix("plain:") == Some(password)
    }
}

/// Keeps rows newest first and applies the cursor like the SQL does.
fn paginate<T: app_core::pagination::Keyed + Clone>(
    mut rows: Vec<T>,
    page: &PageRequest,
) -> Page<T> {
    rows.sort_by(|a, b| {
        let (a, b) = (a.cursor(), b.cursor());
        (b.created_at, b.id).cmp(&(a.created_at, a.id))
    });
    let rows = rows
        .into_iter()
        .filter(|row| {
            page.after.is_none_or(|after| {
                let at = row.cursor();
                (at.created_at, at.id) < (after.created_at, after.id)
            })
        })
        .take(usize::try_from(page.fetch_size()).expect("small page"))
        .collect();
    Page::from_rows(rows, page)
}

/// Admin rows shared by [`InMemoryAdmins`] and [`InMemoryRoles`], so role
/// changes and admin counts stay consistent.
pub type AdminRows = Arc<Mutex<Vec<(Admin, String)>>>;

/// Like the SQL join: every read returns the admin with the role as stored now.
#[derive(Debug)]
pub struct InMemoryAdmins {
    rows: AdminRows,
    roles: Arc<InMemoryRoles>,
}

impl InMemoryAdmins {
    fn with_current_role(&self, mut admin: Admin) -> Admin {
        admin.role = self.roles.get(admin.role.id);
        admin
    }

    fn read(&self, matches: impl Fn(&Admin) -> bool) -> Option<(Admin, String)> {
        let found = self
            .rows
            .lock()
            .expect("lock")
            .iter()
            .find(|(admin, _)| matches(admin))
            .cloned();
        found.map(|(admin, hash)| (self.with_current_role(admin), hash))
    }

    /// Moves an admin to another role, bypassing the service rules.
    pub fn assign_role(&self, admin_id: Uuid, role_id: Uuid) {
        let mut rows = self.rows.lock().expect("lock");
        if let Some((admin, _)) = rows.iter_mut().find(|(admin, _)| admin.id == admin_id) {
            admin.role.id = role_id;
        }
    }
}

#[async_trait]
impl AdminRepository for InMemoryAdmins {
    async fn find(&self, id: Uuid) -> AppResult<Option<Admin>> {
        Ok(self.read(|admin| admin.id == id).map(|(admin, _)| admin))
    }

    async fn find_credentials(&self, email: &Email) -> AppResult<Option<AdminCredentials>> {
        Ok(self
            .read(|admin| &admin.email == email)
            .map(|(admin, password_hash)| AdminCredentials {
                admin,
                password_hash,
            }))
    }

    async fn find_by_email(&self, email: &Email) -> AppResult<Option<Admin>> {
        Ok(self
            .read(|admin| &admin.email == email)
            .map(|(admin, _)| admin))
    }

    async fn count(&self) -> AppResult<u64> {
        Ok(self.rows.lock().expect("lock").len() as u64)
    }

    async fn count_with_status(&self, status: AdminStatus) -> AppResult<u64> {
        let rows = self.rows.lock().expect("lock");
        Ok(rows
            .iter()
            .filter(|(admin, _)| admin.status == status)
            .count() as u64)
    }

    async fn list(&self, page: &PageRequest) -> AppResult<Page<Admin>> {
        let rows: Vec<Admin> = self
            .rows
            .lock()
            .expect("lock")
            .iter()
            .map(|(admin, _)| admin.clone())
            .collect();
        let rows = rows
            .into_iter()
            .map(|admin| self.with_current_role(admin))
            .collect();
        Ok(paginate(rows, page))
    }

    async fn set_status(&self, id: Uuid, status: AdminStatus) -> AppResult<bool> {
        let mut rows = self.rows.lock().expect("lock");
        let Some((admin, _)) = rows.iter_mut().find(|(admin, _)| admin.id == id) else {
            return Ok(false);
        };
        admin.status = status;
        Ok(true)
    }

    async fn set_password_hash(&self, id: Uuid, password_hash: &str) -> AppResult<bool> {
        let mut rows = self.rows.lock().expect("lock");
        let Some((_, hash)) = rows.iter_mut().find(|(admin, _)| admin.id == id) else {
            return Ok(false);
        };
        password_hash.clone_into(hash);
        Ok(true)
    }

    async fn set_name(&self, id: Uuid, name: &str) -> AppResult<bool> {
        let mut rows = self.rows.lock().expect("lock");
        let Some((admin, _)) = rows.iter_mut().find(|(admin, _)| admin.id == id) else {
            return Ok(false);
        };
        name.clone_into(&mut admin.name);
        Ok(true)
    }

    async fn set_email(&self, id: Uuid, email: &Email) -> AppResult<bool> {
        let mut rows = self.rows.lock().expect("lock");
        if rows
            .iter()
            .any(|(admin, _)| admin.id != id && &admin.email == email)
        {
            return Err(AppError::Conflict("This record already exists.".into()));
        }
        let Some((admin, _)) = rows.iter_mut().find(|(admin, _)| admin.id == id) else {
            return Ok(false);
        };
        admin.email = email.clone();
        Ok(true)
    }

    async fn set_role(&self, id: Uuid, role_id: Uuid) -> AppResult<bool> {
        let mut rows = self.rows.lock().expect("lock");
        let Some((admin, _)) = rows.iter_mut().find(|(admin, _)| admin.id == id) else {
            return Ok(false);
        };
        admin.role.id = role_id;
        Ok(true)
    }

    async fn insert(&self, admin: &Admin, password_hash: &str) -> AppResult<()> {
        let mut rows = self.rows.lock().expect("lock");
        if rows
            .iter()
            .any(|(existing, _)| existing.email == admin.email)
        {
            return Err(AppError::Conflict(
                "An admin with this email already exists.".into(),
            ));
        }
        rows.push((admin.clone(), password_hash.to_owned()));
        Ok(())
    }
}

/// Roles, seeded with the built-in ones like the SQL migration.
#[derive(Debug)]
pub struct InMemoryRoles {
    roles: Mutex<Vec<Role>>,
    admins: AdminRows,
}

impl InMemoryRoles {
    #[must_use]
    pub fn seeded(catalog: &PermissionCatalog, at: DateTime<Utc>, admins: AdminRows) -> Self {
        Self {
            roles: Mutex::new(
                BuiltinRole::ALL
                    .into_iter()
                    .map(|role| role.seed(catalog, at))
                    .collect(),
            ),
            admins,
        }
    }

    /// # Panics
    ///
    /// Panics when the role does not exist: a broken test.
    #[must_use]
    pub fn get(&self, id: Uuid) -> Role {
        self.roles
            .lock()
            .expect("lock")
            .iter()
            .find(|role| role.id == id)
            .cloned()
            .expect("the role exists")
    }

    fn name_taken(roles: &[Role], role: &Role) -> bool {
        roles
            .iter()
            .any(|other| other.id != role.id && other.name.eq_ignore_ascii_case(&role.name))
    }
}

#[async_trait]
impl RoleRepository for InMemoryRoles {
    async fn list(&self) -> AppResult<Vec<RoleSummary>> {
        let mut roles = self.roles.lock().expect("lock").clone();
        roles.sort_by_key(|role| {
            let builtin_order = role
                .builtin
                .and_then(|builtin| BuiltinRole::ALL.iter().position(|b| *b == builtin));
            (
                builtin_order.is_none(),
                builtin_order,
                role.name.to_lowercase(),
            )
        });
        let admins = self.admins.lock().expect("lock");
        Ok(roles
            .into_iter()
            .map(|role| RoleSummary {
                admin_count: admins
                    .iter()
                    .filter(|(admin, _)| admin.role.id == role.id)
                    .count() as u64,
                role,
            })
            .collect())
    }

    async fn find(&self, id: Uuid) -> AppResult<Option<Role>> {
        Ok(self
            .roles
            .lock()
            .expect("lock")
            .iter()
            .find(|role| role.id == id)
            .cloned())
    }

    async fn insert(&self, role: &Role) -> AppResult<()> {
        let mut roles = self.roles.lock().expect("lock");
        if Self::name_taken(&roles, role) {
            return Err(AppError::Conflict("This record already exists.".into()));
        }
        roles.push(role.clone());
        Ok(())
    }

    async fn update(&self, role: &Role) -> AppResult<bool> {
        let mut roles = self.roles.lock().expect("lock");
        if Self::name_taken(&roles, role) {
            return Err(AppError::Conflict("This record already exists.".into()));
        }
        let Some(stored) = roles.iter_mut().find(|stored| stored.id == role.id) else {
            return Ok(false);
        };
        role.clone_into(stored);
        Ok(true)
    }

    async fn delete(&self, id: Uuid) -> AppResult<bool> {
        let mut roles = self.roles.lock().expect("lock");
        let before = roles.len();
        roles.retain(|role| role.id != id);
        Ok(roles.len() < before)
    }

    async fn admin_count(&self, id: Uuid) -> AppResult<u64> {
        let admins = self.admins.lock().expect("lock");
        Ok(admins
            .iter()
            .filter(|(admin, _)| admin.role.id == id)
            .count() as u64)
    }
}

#[derive(Debug, Default)]
pub struct InMemorySessions(Mutex<HashMap<SessionKey, AdminSession>>);

#[async_trait]
impl SessionRepository for InMemorySessions {
    async fn insert(&self, session: &AdminSession) -> AppResult<()> {
        self.0
            .lock()
            .expect("lock")
            .insert(session.key, session.clone());
        Ok(())
    }

    async fn find(&self, key: &SessionKey) -> AppResult<Option<AdminSession>> {
        Ok(self.0.lock().expect("lock").get(key).cloned())
    }

    async fn delete(&self, key: &SessionKey) -> AppResult<()> {
        self.0.lock().expect("lock").remove(key);
        Ok(())
    }

    async fn delete_expired(&self, now: DateTime<Utc>) -> AppResult<u64> {
        let mut sessions = self.0.lock().expect("lock");
        let before = sessions.len();
        sessions.retain(|_, session| session.expires_at >= now);
        Ok((before - sessions.len()) as u64)
    }

    async fn delete_others(&self, admin_id: Uuid, keep: &SessionKey) -> AppResult<u64> {
        let mut sessions = self.0.lock().expect("lock");
        let before = sessions.len();
        sessions.retain(|key, session| session.admin_id != admin_id || key == keep);
        Ok((before - sessions.len()) as u64)
    }

    async fn count_active(&self, admin_id: Uuid, now: DateTime<Utc>) -> AppResult<u64> {
        let sessions = self.0.lock().expect("lock");
        Ok(sessions
            .values()
            .filter(|session| session.admin_id == admin_id && session.expires_at > now)
            .count() as u64)
    }

    async fn delete_for_admin(&self, admin_id: Uuid) -> AppResult<()> {
        self.0
            .lock()
            .expect("lock")
            .retain(|_, session| session.admin_id != admin_id);
        Ok(())
    }
}

/// One-time tokens with the `used_at` time kept beside each row.
#[derive(Debug, Default)]
pub struct InMemoryTokens(Mutex<Vec<(OneTimeToken, Option<DateTime<Utc>>)>>);

impl InMemoryTokens {
    fn active(
        &self,
        now: DateTime<Utc>,
        matches: impl Fn(&OneTimeToken) -> bool,
    ) -> Option<OneTimeToken> {
        self.0
            .lock()
            .expect("lock")
            .iter()
            .rev()
            .find(|(token, used)| used.is_none() && token.expires_at > now && matches(token))
            .map(|(token, _)| token.clone())
    }
}

#[async_trait]
impl OneTimeTokenRepository for InMemoryTokens {
    async fn insert(&self, token: &OneTimeToken) -> AppResult<()> {
        self.0.lock().expect("lock").push((token.clone(), None));
        Ok(())
    }

    async fn latest_active(
        &self,
        admin_id: Uuid,
        purpose: TokenPurpose,
        now: DateTime<Utc>,
    ) -> AppResult<Option<OneTimeToken>> {
        Ok(self.active(now, |token| {
            token.admin_id == admin_id && token.purpose == purpose
        }))
    }

    async fn find_active_by_hash(
        &self,
        purpose: TokenPurpose,
        hash: &[u8; 32],
        now: DateTime<Utc>,
    ) -> AppResult<Option<OneTimeToken>> {
        Ok(self.active(now, |token| token.purpose == purpose && &token.hash == hash))
    }

    async fn record_failed_attempt(&self, id: Uuid) -> AppResult<()> {
        let mut tokens = self.0.lock().expect("lock");
        if let Some((token, _)) = tokens.iter_mut().find(|(token, _)| token.id == id) {
            token.failed_attempts += 1;
        }
        Ok(())
    }

    async fn consume(&self, id: Uuid, now: DateTime<Utc>) -> AppResult<bool> {
        let mut tokens = self.0.lock().expect("lock");
        match tokens.iter_mut().find(|(token, _)| token.id == id) {
            Some((_, used @ None)) => {
                *used = Some(now);
                Ok(true)
            }
            _ => Ok(false),
        }
    }

    async fn delete_expired(&self, before: DateTime<Utc>) -> AppResult<u64> {
        let mut tokens = self.0.lock().expect("lock");
        let count = tokens.len();
        tokens.retain(|(token, _)| token.expires_at >= before);
        Ok((count - tokens.len()) as u64)
    }

    async fn revoke_all(&self, admin_id: Uuid, purpose: TokenPurpose) -> AppResult<()> {
        let mut tokens = self.0.lock().expect("lock");
        for (token, used) in tokens.iter_mut() {
            if token.admin_id == admin_id && token.purpose == purpose && used.is_none() {
                *used = Some(DateTime::<Utc>::MIN_UTC);
            }
        }
        Ok(())
    }
}

/// Keeps every email instead of sending it.
#[derive(Debug, Default)]
pub struct RecordingMailer(Mutex<Vec<OutgoingEmail>>);

impl RecordingMailer {
    #[must_use]
    pub fn sent(&self) -> Vec<OutgoingEmail> {
        self.0.lock().expect("lock").clone()
    }

    /// The code from the newest sign-in code email.
    #[must_use]
    pub fn last_code(&self) -> Option<String> {
        self.sent().iter().rev().find_map(|email| {
            let (code, _) = email.subject.split_once(" is your ")?;
            Some(code.to_owned())
        })
    }

    /// The token from the newest password reset email.
    #[must_use]
    pub fn last_reset_token(&self) -> Option<String> {
        self.sent().iter().rev().find_map(|email| {
            let (_, rest) = email.body.split_once("reset-password?token=")?;
            Some(rest.split_whitespace().next()?.to_owned())
        })
    }
}

#[async_trait]
impl ServiceCheck for RecordingMailer {
    async fn check(&self) -> ServiceState {
        ServiceState::Off("Emails are recorded.".to_owned())
    }
}

#[async_trait]
impl Mailer for RecordingMailer {
    async fn send(&self, email: OutgoingEmail) -> AppResult<()> {
        self.0.lock().expect("lock").push(email);
        Ok(())
    }
}

/// Predictable secrets: every call returns a new value.
#[derive(Debug, Default)]
pub struct CountingSecrets(Mutex<u32>);

impl CountingSecrets {
    fn next(&self) -> u32 {
        let mut counter = self.0.lock().expect("lock");
        *counter += 1;
        *counter
    }
}

impl SecretGenerator for CountingSecrets {
    fn url_token(&self) -> String {
        format!("test-token-{}", self.next())
    }

    fn numeric_code(&self, digits: u32) -> String {
        let width = usize::try_from(digits).expect("small");
        format!("{:0width$}", 482_000 + self.next())
    }
}

#[derive(Debug, Default)]
pub struct InMemoryUsers(Mutex<Vec<AppUser>>);

#[async_trait]
impl UserRepository for InMemoryUsers {
    async fn list(&self, filter: &UserFilter, page: &PageRequest) -> AppResult<Page<AppUser>> {
        let search = filter.search.as_deref().map(str::to_lowercase);
        let rows: Vec<AppUser> = self
            .0
            .lock()
            .expect("lock")
            .iter()
            .filter(|user| filter.status.is_none_or(|status| user.status == status))
            .filter(|user| {
                search.as_deref().is_none_or(|text| {
                    user.email.to_lowercase().contains(text)
                        || user
                            .name
                            .as_deref()
                            .is_some_and(|name| name.to_lowercase().contains(text))
                })
            })
            .cloned()
            .collect();
        Ok(paginate(rows, page))
    }

    async fn find(&self, id: Uuid) -> AppResult<Option<AppUser>> {
        Ok(self
            .0
            .lock()
            .expect("lock")
            .iter()
            .find(|user| user.id == id)
            .cloned())
    }

    async fn set_status(&self, id: Uuid, status: UserStatus) -> AppResult<bool> {
        let mut users = self.0.lock().expect("lock");
        let Some(user) = users.iter_mut().find(|user| user.id == id) else {
            return Ok(false);
        };
        user.status = status;
        Ok(true)
    }

    async fn stats(&self) -> AppResult<UserStats> {
        let users = self.0.lock().expect("lock");
        let count = |status| users.iter().filter(|user| user.status == status).count() as u64;
        Ok(UserStats {
            total: users.len() as u64,
            active: count(UserStatus::Active),
            suspended: count(UserStatus::Suspended),
        })
    }
}

#[derive(Debug, Default)]
pub struct InMemoryAudit(Mutex<Vec<AuditEntry>>);

impl InMemoryAudit {
    /// Oldest first.
    #[must_use]
    pub fn entries(&self) -> Vec<AuditEntry> {
        self.0.lock().expect("lock").clone()
    }
}

#[async_trait]
impl AuditRepository for InMemoryAudit {
    async fn insert(&self, entry: &AuditEntry) -> AppResult<()> {
        self.0.lock().expect("lock").push(entry.clone());
        Ok(())
    }

    async fn list(&self, filter: &AuditFilter, page: &PageRequest) -> AppResult<Page<AuditEntry>> {
        let rows: Vec<AuditEntry> = self
            .0
            .lock()
            .expect("lock")
            .iter()
            .filter(|entry| filter.action.is_none_or(|action| entry.action == action))
            .cloned()
            .collect();
        Ok(paginate(rows, page))
    }
}

#[derive(Debug, Default)]
pub struct InMemoryAppStatus {
    policies: Mutex<HashMap<Platform, ReleasePolicy>>,
    maintenance: Mutex<Maintenance>,
}

#[async_trait]
impl AppStatusRepository for InMemoryAppStatus {
    async fn release_policy(&self, platform: Platform) -> AppResult<Option<ReleasePolicy>> {
        Ok(self.policies.lock().expect("lock").get(&platform).cloned())
    }

    async fn release_policies(&self) -> AppResult<Vec<ReleasePolicy>> {
        let policies = self.policies.lock().expect("lock");
        Ok(Platform::ALL
            .iter()
            .filter_map(|platform| policies.get(platform).cloned())
            .collect())
    }

    async fn save_release_policy(&self, policy: &ReleasePolicy) -> AppResult<()> {
        self.policies
            .lock()
            .expect("lock")
            .insert(policy.platform, policy.clone());
        Ok(())
    }

    async fn maintenance(&self) -> AppResult<Maintenance> {
        Ok(self.maintenance.lock().expect("lock").clone())
    }

    async fn save_maintenance(&self, maintenance: &Maintenance) -> AppResult<()> {
        *self.maintenance.lock().expect("lock") = maintenance.clone();
        Ok(())
    }
}

/// Feature switch rules by key, like the SQL table.
#[derive(Debug, Default)]
pub struct InMemoryFeatures(Mutex<Vec<StoredFeature>>);

#[async_trait]
impl FeatureRepository for InMemoryFeatures {
    async fn load(&self) -> AppResult<Vec<StoredFeature>> {
        Ok(self.0.lock().expect("lock").clone())
    }

    async fn save(
        &self,
        key: &str,
        rule: &FeatureRule,
        _admin_id: Uuid,
        at: DateTime<Utc>,
    ) -> AppResult<()> {
        let mut rows = self.0.lock().expect("lock");
        rows.retain(|row| row.key != key);
        rows.push(StoredFeature {
            key: key.to_owned(),
            rule: rule.clone(),
            updated_at: at,
        });
        Ok(())
    }
}

/// Pages, like the SQL table (unique slug, revision check on update).
#[derive(Debug, Default)]
pub struct InMemoryPages(Mutex<Vec<pages::Page>>);

#[async_trait]
impl PageRepository for InMemoryPages {
    async fn list(&self) -> AppResult<Vec<PageSummary>> {
        let mut rows: Vec<PageSummary> = self
            .0
            .lock()
            .expect("lock")
            .iter()
            .map(PageSummary::from)
            .collect();
        rows.sort_by(|a, b| a.slug.cmp(&b.slug));
        Ok(rows)
    }

    async fn count(&self) -> AppResult<u32> {
        Ok(u32::try_from(self.0.lock().expect("lock").len()).expect("few pages"))
    }

    async fn get(&self, id: Uuid) -> AppResult<Option<pages::Page>> {
        Ok(self
            .0
            .lock()
            .expect("lock")
            .iter()
            .find(|page| page.id == id)
            .cloned())
    }

    async fn by_slug(&self, slug: &str) -> AppResult<Option<pages::Page>> {
        Ok(self
            .0
            .lock()
            .expect("lock")
            .iter()
            .find(|page| page.slug == slug)
            .cloned())
    }

    async fn insert(&self, page: &pages::Page) -> AppResult<()> {
        let mut rows = self.0.lock().expect("lock");
        if rows.iter().any(|row| row.slug == page.slug) {
            return Err(AppError::Conflict("This record already exists.".into()));
        }
        rows.push(page.clone());
        Ok(())
    }

    async fn update(&self, page: &pages::Page) -> AppResult<bool> {
        let mut rows = self.0.lock().expect("lock");
        let Some(row) = rows
            .iter_mut()
            .find(|row| row.id == page.id && row.revision + 1 == page.revision)
        else {
            return Ok(false);
        };
        *row = page.clone();
        Ok(true)
    }

    async fn delete(&self, id: Uuid) -> AppResult<bool> {
        let mut rows = self.0.lock().expect("lock");
        let before = rows.len();
        rows.retain(|row| row.id != id);
        Ok(rows.len() < before)
    }
}

/// The one landing page row, with the revision check of the real one.
#[derive(Debug, Default)]
pub struct InMemoryLanding {
    row: Mutex<Option<Landing>>,
    /// Reads so far, to check what a visit costs.
    pub reads: AtomicUsize,
    /// While set, reads fail like a database that is down.
    pub down: AtomicBool,
}

#[async_trait]
impl LandingRepository for InMemoryLanding {
    async fn get(&self) -> AppResult<Option<Landing>> {
        self.reads.fetch_add(1, Ordering::SeqCst);
        if self.down.load(Ordering::SeqCst) {
            return Err(AppError::internal("the database is down"));
        }
        Ok(self.row.lock().expect("lock").clone())
    }

    async fn save(&self, landing: &Landing, _by: Uuid) -> AppResult<bool> {
        let mut row = self.row.lock().expect("lock");
        let stored = row.as_ref().map_or(0, |row| row.revision);
        if stored + 1 != landing.revision {
            return Ok(false);
        }
        *row = Some(landing.clone());
        Ok(true)
    }
}

/// FAQs, like the SQL table (ordered by position, then creation; revision
/// check on update; import all or nothing).
#[derive(Debug, Default)]
pub struct InMemoryFaqs(Mutex<Vec<faqs::Faq>>);

#[async_trait]
impl FaqRepository for InMemoryFaqs {
    async fn list(&self) -> AppResult<Vec<faqs::Faq>> {
        let mut rows = self.0.lock().expect("lock").clone();
        rows.sort_by_key(|faq| (faq.position, faq.created_at, faq.id));
        Ok(rows)
    }

    async fn get(&self, id: Uuid) -> AppResult<Option<faqs::Faq>> {
        Ok(self
            .0
            .lock()
            .expect("lock")
            .iter()
            .find(|faq| faq.id == id)
            .cloned())
    }

    async fn insert(&self, faq: &faqs::Faq) -> AppResult<()> {
        self.0.lock().expect("lock").push(faq.clone());
        Ok(())
    }

    async fn update(&self, faq: &faqs::Faq) -> AppResult<bool> {
        let mut rows = self.0.lock().expect("lock");
        let Some(row) = rows
            .iter_mut()
            .find(|row| row.id == faq.id && row.revision + 1 == faq.revision)
        else {
            return Ok(false);
        };
        *row = faq.clone();
        Ok(true)
    }

    async fn delete(&self, id: Uuid) -> AppResult<bool> {
        let mut rows = self.0.lock().expect("lock");
        let before = rows.len();
        rows.retain(|row| row.id != id);
        Ok(rows.len() < before)
    }

    async fn set_positions(&self, positions: &[(Uuid, u32)]) -> AppResult<()> {
        let mut rows = self.0.lock().expect("lock");
        for (id, position) in positions {
            if let Some(row) = rows.iter_mut().find(|row| row.id == *id) {
                row.position = *position;
            }
        }
        Ok(())
    }

    async fn import(&self, faqs: &[faqs::Faq], replace: bool) -> AppResult<()> {
        let mut rows = self.0.lock().expect("lock");
        if replace {
            rows.clear();
        }
        rows.extend_from_slice(faqs);
        Ok(())
    }
}

/// The `pushes` and `push_recipients` tables.
#[derive(Debug, Default)]
pub struct InMemoryPushes {
    rows: Mutex<Vec<Push>>,
    recipients: Mutex<Vec<FakeRecipient>>,
}

#[derive(Debug, Clone)]
struct FakeRecipient {
    id: Uuid,
    push_id: Uuid,
    device_id: Uuid,
    installation_id: Uuid,
    platform: crate::app_status::Platform,
    locale: Option<String>,
    token: String,
    /// Who was signed in when it was chosen.
    user_id: Option<Uuid>,
    /// `None` until tried; then whether FCM took it.
    sent: Option<bool>,
    tried_at: Option<DateTime<Utc>>,
    read_at: Option<DateTime<Utc>>,
    received: bool,
    opened: bool,
}

impl InMemoryPushes {
    fn with_stats(&self, mut push: Push) -> Push {
        let recipients = self.recipients.lock().expect("lock");
        let mut total = PushCounts::default();
        let mut by_platform: Vec<(crate::app_status::Platform, PushCounts)> = Vec::new();
        for recipient in recipients.iter().filter(|r| r.push_id == push.id) {
            let add = |counts: &mut PushCounts| {
                counts.targeted += 1;
                counts.sent += u64::from(recipient.sent == Some(true));
                counts.failed += u64::from(recipient.sent == Some(false));
                counts.received += u64::from(recipient.received);
                counts.opened += u64::from(recipient.opened);
            };
            add(&mut total);
            if !by_platform.iter().any(|(p, _)| *p == recipient.platform) {
                by_platform.push((recipient.platform, PushCounts::default()));
            }
            if let Some((_, counts)) = by_platform
                .iter_mut()
                .find(|(p, _)| *p == recipient.platform)
            {
                add(counts);
            }
        }
        by_platform.sort_by_key(|(platform, _)| platform.as_str());
        push.stats = PushStats { total, by_platform };
        push
    }
}

/// [`InMemoryPushes`] joined with the user and device fakes.
struct InMemoryPushRows {
    pushes: Arc<InMemoryPushes>,
    users: Arc<InMemoryUsers>,
    devices: Arc<InMemoryDevices>,
}

impl InMemoryPushRows {
    fn reachable(&self, audience: &Audience) -> Vec<Device> {
        self.devices
            .all()
            .into_iter()
            .filter(|device| {
                device.push_token.is_some()
                    && audience.includes(device.platform, device.locale.as_deref(), device.user_id)
            })
            .collect()
    }
}

#[async_trait]
impl PushRepository for InMemoryPushRows {
    async fn list(&self, filter: &PushFilter, page: &PageRequest) -> AppResult<Page<Push>> {
        let rows: Vec<Push> = self
            .pushes
            .rows
            .lock()
            .expect("lock")
            .iter()
            .filter(|push| filter.status.is_none_or(|status| push.status == status))
            .cloned()
            .collect();
        let rows = rows
            .into_iter()
            .map(|push| self.pushes.with_stats(push))
            .collect();
        Ok(paginate(rows, page))
    }

    async fn get(&self, id: Uuid) -> AppResult<Option<Push>> {
        let push = self
            .pushes
            .rows
            .lock()
            .expect("lock")
            .iter()
            .find(|push| push.id == id)
            .cloned();
        Ok(push.map(|push| self.pushes.with_stats(push)))
    }

    async fn insert(&self, push: &Push) -> AppResult<()> {
        self.pushes.rows.lock().expect("lock").push(push.clone());
        Ok(())
    }

    async fn update(&self, push: &Push) -> AppResult<bool> {
        let mut rows = self.pushes.rows.lock().expect("lock");
        let Some(row) = rows.iter_mut().find(|row| {
            row.id == push.id && row.revision + 1 == push.revision && row.status.is_editable()
        }) else {
            return Ok(false);
        };
        *row = push.clone();
        Ok(true)
    }

    async fn delete_draft(&self, id: Uuid) -> AppResult<bool> {
        let mut rows = self.pushes.rows.lock().expect("lock");
        let before = rows.len();
        rows.retain(|row| !(row.id == id && row.status == PushStatus::Draft));
        Ok(rows.len() < before)
    }

    async fn set_status(
        &self,
        id: Uuid,
        from: &[PushStatus],
        to: PushStatus,
        at: DateTime<Utc>,
    ) -> AppResult<bool> {
        let mut rows = self.pushes.rows.lock().expect("lock");
        let Some(row) = rows
            .iter_mut()
            .find(|row| row.id == id && from.contains(&row.status))
        else {
            return Ok(false);
        };
        row.status = to;
        match to {
            PushStatus::Sending => row.sent_at = row.sent_at.or(Some(at)),
            PushStatus::Sent | PushStatus::Stopped => row.finished_at = Some(at),
            PushStatus::Draft | PushStatus::Scheduled => {}
        }
        Ok(true)
    }

    async fn set_error(&self, id: Uuid, error: Option<&str>) -> AppResult<()> {
        if let Some(row) = self
            .pushes
            .rows
            .lock()
            .expect("lock")
            .iter_mut()
            .find(|row| row.id == id)
        {
            row.last_error = error.map(str::to_owned);
        }
        Ok(())
    }

    async fn find_user(&self, email: &str) -> AppResult<Option<AudienceUser>> {
        Ok(self
            .users
            .0
            .lock()
            .expect("lock")
            .iter()
            .find(|user| user.email.eq_ignore_ascii_case(email))
            .map(|user| AudienceUser {
                id: user.id,
                email: user.email.clone(),
            }))
    }

    async fn count_audience(&self, audience: &Audience) -> AppResult<u64> {
        Ok(self.reachable(audience).len() as u64)
    }

    async fn choose_recipients(&self, push: &Push, _now: DateTime<Utc>) -> AppResult<u64> {
        let mut recipients = self.pushes.recipients.lock().expect("lock");
        if recipients.iter().any(|r| r.push_id == push.id) {
            return Ok(0);
        }
        let chosen: Vec<FakeRecipient> = self
            .reachable(&push.audience)
            .into_iter()
            .map(|device| FakeRecipient {
                id: Uuid::now_v7(),
                push_id: push.id,
                device_id: device.id,
                installation_id: device.installation_id,
                platform: device.platform,
                locale: device.locale.clone(),
                token: device.push_token.clone().unwrap_or_default(),
                user_id: device.user_id,
                sent: None,
                tried_at: None,
                read_at: None,
                received: false,
                opened: false,
            })
            .collect();
        let count = chosen.len() as u64;
        recipients.extend(chosen);
        Ok(count)
    }

    async fn pending_recipients(&self, push_id: Uuid, limit: u32) -> AppResult<Vec<Recipient>> {
        Ok(self
            .pushes
            .recipients
            .lock()
            .expect("lock")
            .iter()
            .filter(|r| r.push_id == push_id && r.sent.is_none())
            .take(limit as usize)
            .map(|r| Recipient {
                id: Some(r.id),
                device_id: r.device_id,
                platform: r.platform,
                locale: r.locale.clone(),
                token: r.token.clone(),
            })
            .collect())
    }

    async fn record_results(
        &self,
        results: &[(Recipient, SendResult)],
        now: DateTime<Utc>,
    ) -> AppResult<()> {
        let mut recipients = self.pushes.recipients.lock().expect("lock");
        let mut devices = self.devices.rows.lock().expect("lock");
        for (recipient, result) in results {
            if let Some(row) = recipient
                .id
                .and_then(|id| recipients.iter_mut().find(|r| r.id == id))
            {
                row.sent = Some(*result == SendResult::Sent);
                row.tried_at = Some(now);
            }
            if *result == SendResult::InvalidToken
                && let Some(device) = devices.iter_mut().find(|d| {
                    d.id == recipient.device_id && d.push_token.as_deref() == Some(&recipient.token)
                })
            {
                device.push_token = None;
            }
        }
        Ok(())
    }

    async fn devices_of(&self, user_id: Uuid, limit: usize) -> AppResult<Vec<Recipient>> {
        let audience = Audience {
            user: Some(AudienceUser {
                id: user_id,
                email: String::new(),
            }),
            ..Audience::default()
        };
        Ok(self
            .reachable(&audience)
            .into_iter()
            .take(limit)
            .map(|device| Recipient {
                id: None,
                device_id: device.id,
                platform: device.platform,
                locale: device.locale,
                token: device.push_token.unwrap_or_default(),
            })
            .collect())
    }

    async fn test_devices(
        &self,
        platform: Option<Platform>,
        limit: usize,
    ) -> AppResult<Vec<Recipient>> {
        let mut devices: Vec<Device> = self
            .devices
            .all()
            .into_iter()
            .filter(|device| {
                device.is_test()
                    && device.push_token.is_some()
                    && PUSH_PLATFORMS.contains(&device.platform)
                    && platform.is_none_or(|p| device.platform == p)
            })
            .collect();
        devices.sort_by_key(|device| std::cmp::Reverse(device.last_seen_at));
        Ok(devices
            .into_iter()
            .take(limit)
            .map(|device| Recipient {
                id: None,
                device_id: device.id,
                platform: device.platform,
                locale: device.locale,
                token: device.push_token.unwrap_or_default(),
            })
            .collect())
    }

    async fn test_device_counts(&self) -> AppResult<TestDeviceCounts> {
        let all = self.test_devices(None, usize::MAX).await?;
        let count = |platform| all.iter().filter(|d| d.platform == platform).count() as u64;
        Ok(TestDeviceCounts {
            android: count(Platform::Android),
            ios: count(Platform::Ios),
        })
    }

    async fn record_event(&self, installation_id: Uuid, event: &PushEvent) -> AppResult<bool> {
        let mut recipients = self.pushes.recipients.lock().expect("lock");
        let Some(row) = recipients.iter_mut().find(|r| {
            r.push_id == event.push_id
                && r.installation_id == installation_id
                && r.sent == Some(true)
        }) else {
            return Ok(false);
        };
        match event.kind {
            PushEventKind::Received => row.received = true,
            PushEventKind::Opened | PushEventKind::ListOpened => {
                row.opened = true;
                row.read_at = row.read_at.or(Some(event.at));
            }
        }
        Ok(true)
    }

    async fn inbox(
        &self,
        reader: &crate::push::InboxReader,
        limit: usize,
    ) -> AppResult<Vec<crate::push::InboxItem>> {
        let pushes = self.pushes.rows.lock().expect("lock").clone();
        let recipients = self.pushes.recipients.lock().expect("lock");
        let mut items: Vec<_> = pushes
            .into_iter()
            .filter_map(|push| {
                let rows: Vec<_> = recipients
                    .iter()
                    .filter(|row| in_inbox(reader, &push, row))
                    .collect();
                Some(crate::push::InboxItem {
                    push_id: push.id,
                    sent_at: rows.iter().filter_map(|row| row.tried_at).min()?,
                    read_at: rows.iter().filter_map(|row| row.read_at).min(),
                    title: push.title,
                    body: push.body,
                    image_url: push.image_url,
                    action: push.action,
                })
            })
            .collect();
        items.sort_by_key(|item| std::cmp::Reverse((item.sent_at, item.push_id)));
        items.truncate(limit);
        Ok(items)
    }

    async fn mark_read(
        &self,
        reader: &crate::push::InboxReader,
        push_ids: Option<&[Uuid]>,
        at: DateTime<Utc>,
    ) -> AppResult<()> {
        let pushes = self.pushes.rows.lock().expect("lock").clone();
        let mut recipients = self.pushes.recipients.lock().expect("lock");
        for row in recipients.iter_mut() {
            let mine = pushes.iter().any(|push| in_inbox(reader, push, row));
            if mine && push_ids.is_none_or(|ids| ids.contains(&row.push_id)) {
                row.read_at = row.read_at.or(Some(at));
            }
        }
        Ok(())
    }
}

/// The rule of [`crate::push::InboxReader`], as the SQL has it.
fn in_inbox(reader: &crate::push::InboxReader, push: &Push, row: &FakeRecipient) -> bool {
    let theirs = reader.user_id.is_some() && row.user_id == reader.user_id;
    let here = reader.installation_id == Some(row.installation_id) && push.audience.user.is_none();
    row.push_id == push.id && row.sent == Some(true) && (theirs || here)
}

/// Records every message; tokens can be set to fail.
#[derive(Debug)]
pub struct InMemoryPushSender {
    sent: Mutex<Vec<OutgoingPush>>,
    mode: Mutex<SenderMode>,
    invalid_tokens: Mutex<Vec<String>>,
    /// While set, every send answers [`SendResult::Unavailable`].
    down: Mutex<Option<String>>,
}

impl Default for InMemoryPushSender {
    fn default() -> Self {
        Self {
            sent: Mutex::default(),
            mode: Mutex::new(SenderMode::Live {
                project_id: "test-project".into(),
            }),
            invalid_tokens: Mutex::default(),
            down: Mutex::default(),
        }
    }
}

impl InMemoryPushSender {
    #[must_use]
    pub fn sent(&self) -> Vec<OutgoingPush> {
        self.sent.lock().expect("lock").clone()
    }

    pub fn set_mode(&self, mode: SenderMode) {
        *self.mode.lock().expect("lock") = mode;
    }

    pub fn expire_token(&self, token: &str) {
        self.invalid_tokens
            .lock()
            .expect("lock")
            .push(token.to_owned());
    }

    pub fn set_down(&self, reason: Option<&str>) {
        *self.down.lock().expect("lock") = reason.map(str::to_owned);
    }
}

#[async_trait]
impl ServiceCheck for InMemoryPushSender {
    async fn check(&self) -> ServiceState {
        ServiceState::Off("Pushes are recorded.".to_owned())
    }
}

#[async_trait]
impl PushSender for InMemoryPushSender {
    fn mode(&self) -> SenderMode {
        self.mode.lock().expect("lock").clone()
    }

    async fn send(&self, message: &OutgoingPush) -> SendResult {
        if let Some(reason) = self.down.lock().expect("lock").clone() {
            return SendResult::Unavailable(reason);
        }
        if self
            .invalid_tokens
            .lock()
            .expect("lock")
            .contains(&message.token)
        {
            return SendResult::InvalidToken;
        }
        self.sent.lock().expect("lock").push(message.clone());
        SendResult::Sent
    }
}

/// The `media_items` table: title, alt text and revision per file id.
#[derive(Debug, Default)]
pub struct InMemoryMedia(Mutex<Vec<MediaItem>>);

/// [`InMemoryMedia`] joined with the files fake, as the SQL join does: a
/// row whose file is gone is not listed.
struct InMemoryMediaRows {
    rows: Arc<InMemoryMedia>,
    files: Arc<InMemoryFiles>,
}

impl InMemoryMediaRows {
    async fn joined(&self) -> AppResult<Vec<MediaItem>> {
        let rows = self.rows.0.lock().expect("lock").clone();
        let mut items = Vec::new();
        for row in rows {
            if let Some(file) = self.files.find(row.file.id).await? {
                items.push(MediaItem { file, ..row });
            }
        }
        Ok(items)
    }
}

#[async_trait]
impl MediaRepository for InMemoryMediaRows {
    async fn list(&self, filter: &MediaFilter, page: &PageRequest) -> AppResult<Page<MediaItem>> {
        let rows = self
            .joined()
            .await?
            .into_iter()
            .filter(|item| filter.matches(item))
            .collect();
        Ok(paginate(rows, page))
    }

    async fn get(&self, id: Uuid) -> AppResult<Option<MediaItem>> {
        Ok(self
            .joined()
            .await?
            .into_iter()
            .find(|item| item.id() == id))
    }

    async fn find_by_hash(&self, sha256: &str) -> AppResult<Option<MediaItem>> {
        Ok(self
            .joined()
            .await?
            .into_iter()
            .find(|item| item.file.sha256 == sha256))
    }

    async fn insert(&self, item: &MediaItem) -> AppResult<()> {
        self.rows.0.lock().expect("lock").push(item.clone());
        Ok(())
    }

    async fn update(&self, item: &MediaItem) -> AppResult<bool> {
        let mut rows = self.rows.0.lock().expect("lock");
        let Some(row) = rows
            .iter_mut()
            .find(|row| row.id() == item.id() && row.revision + 1 == item.revision)
        else {
            return Ok(false);
        };
        *row = item.clone();
        Ok(true)
    }

    async fn delete(&self, id: Uuid) -> AppResult<bool> {
        let mut rows = self.rows.0.lock().expect("lock");
        let before = rows.len();
        rows.retain(|row| row.id() != id);
        Ok(rows.len() < before)
    }
}

/// Uses set by a test, by library path; none by default.
#[derive(Debug, Default)]
pub struct InMemoryMediaUsage(Mutex<HashMap<String, Vec<MediaUse>>>);

impl InMemoryMediaUsage {
    pub fn set(&self, path: &str, uses: Vec<MediaUse>) {
        self.0.lock().expect("lock").insert(path.to_owned(), uses);
    }
}

#[async_trait]
impl MediaUsage for InMemoryMediaUsage {
    async fn uses_of(&self, path: &str) -> AppResult<Vec<MediaUse>> {
        Ok(self
            .0
            .lock()
            .expect("lock")
            .get(path)
            .cloned()
            .unwrap_or_default())
    }
}

/// Banners, like the SQL table (filters as of `now`, revision check,
/// clicks kept apart from saves).
#[derive(Debug, Default)]
pub struct InMemoryBanners(Mutex<Vec<Banner>>);

#[async_trait]
impl BannerRepository for InMemoryBanners {
    async fn list(
        &self,
        filter: &BannerFilter,
        now: DateTime<Utc>,
        page: &PageRequest,
    ) -> AppResult<Page<Banner>> {
        let rows: Vec<Banner> = self
            .0
            .lock()
            .expect("lock")
            .iter()
            .filter(|banner| {
                filter
                    .status
                    .is_none_or(|status| banner.status(now) == status)
            })
            .filter(|banner| {
                filter
                    .placement
                    .is_none_or(|placement| banner.placement == placement)
            })
            .cloned()
            .collect();
        Ok(paginate(rows, page))
    }

    async fn live(&self, now: DateTime<Utc>) -> AppResult<Vec<Banner>> {
        Ok(self
            .0
            .lock()
            .expect("lock")
            .iter()
            .filter(|banner| banner.status(now) == BannerStatus::Live)
            .cloned()
            .collect())
    }

    async fn get(&self, id: Uuid) -> AppResult<Option<Banner>> {
        Ok(self
            .0
            .lock()
            .expect("lock")
            .iter()
            .find(|banner| banner.id == id)
            .cloned())
    }

    async fn insert(&self, banner: &Banner) -> AppResult<()> {
        self.0.lock().expect("lock").push(banner.clone());
        Ok(())
    }

    async fn update(&self, banner: &Banner) -> AppResult<bool> {
        let mut rows = self.0.lock().expect("lock");
        let Some(row) = rows
            .iter_mut()
            .find(|row| row.id == banner.id && row.revision + 1 == banner.revision)
        else {
            return Ok(false);
        };
        let clicks = row.clicks;
        *row = Banner {
            clicks,
            ..banner.clone()
        };
        Ok(true)
    }

    async fn delete(&self, id: Uuid) -> AppResult<bool> {
        let mut rows = self.0.lock().expect("lock");
        let before = rows.len();
        rows.retain(|row| row.id != id);
        Ok(rows.len() < before)
    }

    async fn add_click(&self, id: Uuid, now: DateTime<Utc>) -> AppResult<bool> {
        let mut rows = self.0.lock().expect("lock");
        let Some(row) = rows
            .iter_mut()
            .find(|row| row.id == id && row.status(now) == BannerStatus::Live)
        else {
            return Ok(false);
        };
        row.clicks += 1;
        Ok(true)
    }
}

/// Notices, like the SQL table (status filter as of `now`, revision check).
#[derive(Debug, Default)]
pub struct InMemoryNotices(Mutex<Vec<Notice>>);

#[async_trait]
impl NoticeRepository for InMemoryNotices {
    async fn list(
        &self,
        filter: &NoticeFilter,
        now: DateTime<Utc>,
        page: &PageRequest,
    ) -> AppResult<Page<Notice>> {
        let rows: Vec<Notice> = self
            .0
            .lock()
            .expect("lock")
            .iter()
            .filter(|notice| {
                filter
                    .status
                    .is_none_or(|status| notice.status(now) == status)
            })
            .cloned()
            .collect();
        Ok(paginate(rows, page))
    }

    async fn live(&self, now: DateTime<Utc>) -> AppResult<Vec<Notice>> {
        Ok(self
            .0
            .lock()
            .expect("lock")
            .iter()
            .filter(|notice| notice.status(now) == NoticeStatus::Live)
            .cloned()
            .collect())
    }

    async fn get(&self, id: Uuid) -> AppResult<Option<Notice>> {
        Ok(self
            .0
            .lock()
            .expect("lock")
            .iter()
            .find(|notice| notice.id == id)
            .cloned())
    }

    async fn insert(&self, notice: &Notice) -> AppResult<()> {
        self.0.lock().expect("lock").push(notice.clone());
        Ok(())
    }

    async fn update(&self, notice: &Notice) -> AppResult<bool> {
        let mut rows = self.0.lock().expect("lock");
        let Some(row) = rows
            .iter_mut()
            .find(|row| row.id == notice.id && row.revision + 1 == notice.revision)
        else {
            return Ok(false);
        };
        *row = notice.clone();
        Ok(true)
    }

    async fn delete(&self, id: Uuid) -> AppResult<bool> {
        let mut rows = self.0.lock().expect("lock");
        let before = rows.len();
        rows.retain(|row| row.id != id);
        Ok(rows.len() < before)
    }
}

/// Legal versions and acceptances, like the two SQL tables (one draft per
/// document, published rows never change, one acceptance per user and version).
#[derive(Debug, Default)]
pub struct InMemoryLegal {
    versions: Mutex<Vec<LegalVersion>>,
    acceptances: Mutex<Vec<LegalAcceptance>>,
}

impl InMemoryLegal {
    /// Every recorded acceptance, oldest first.
    #[must_use]
    pub fn acceptances(&self) -> Vec<LegalAcceptance> {
        self.acceptances.lock().expect("lock").clone()
    }
}

#[async_trait]
impl LegalRepository for InMemoryLegal {
    async fn versions(&self, doc_type: LegalDocType) -> AppResult<Vec<LegalVersion>> {
        Ok(self
            .versions
            .lock()
            .expect("lock")
            .iter()
            .filter(|version| version.doc_type == doc_type)
            .cloned()
            .collect())
    }

    async fn get(&self, id: Uuid) -> AppResult<Option<LegalVersion>> {
        Ok(self
            .versions
            .lock()
            .expect("lock")
            .iter()
            .find(|version| version.id == id)
            .cloned())
    }

    async fn insert(&self, version: &LegalVersion) -> AppResult<()> {
        let mut rows = self.versions.lock().expect("lock");
        let clash = rows.iter().any(|row| {
            row.doc_type == version.doc_type
                && (row.version == version.version
                    || (!row.is_published() && !version.is_published()))
        });
        if clash {
            return Err(AppError::Conflict("This record already exists.".into()));
        }
        rows.push(version.clone());
        Ok(())
    }

    async fn save_draft(&self, version: &LegalVersion) -> AppResult<bool> {
        let mut rows = self.versions.lock().expect("lock");
        let Some(row) = rows.iter_mut().find(|row| {
            row.id == version.id && !row.is_published() && row.revision + 1 == version.revision
        }) else {
            return Ok(false);
        };
        *row = version.clone();
        Ok(true)
    }

    async fn delete_draft(&self, id: Uuid) -> AppResult<bool> {
        let mut rows = self.versions.lock().expect("lock");
        let before = rows.len();
        rows.retain(|row| row.id != id || row.is_published());
        Ok(rows.len() < before)
    }

    async fn accepted_versions(&self, user_id: Uuid) -> AppResult<Vec<(LegalDocType, u32)>> {
        let rows = self.acceptances.lock().expect("lock");
        let mut best: Vec<(LegalDocType, u32)> = Vec::new();
        for row in rows.iter().filter(|row| row.user_id == user_id) {
            match best
                .iter_mut()
                .find(|(doc_type, _)| *doc_type == row.doc_type)
            {
                Some(entry) => entry.1 = entry.1.max(row.version),
                None => best.push((row.doc_type, row.version)),
            }
        }
        Ok(best)
    }

    async fn record_acceptance(&self, acceptance: &LegalAcceptance) -> AppResult<bool> {
        let mut rows = self.acceptances.lock().expect("lock");
        if rows
            .iter()
            .any(|row| row.user_id == acceptance.user_id && row.version_id == acceptance.version_id)
        {
            return Ok(false);
        }
        rows.push(acceptance.clone());
        Ok(true)
    }

    async fn acceptance_counts(&self, doc_type: LegalDocType) -> AppResult<Vec<AcceptanceCount>> {
        let rows = self.acceptances.lock().expect("lock");
        let mut counts: Vec<AcceptanceCount> = Vec::new();
        for row in rows.iter().filter(|row| row.doc_type == doc_type) {
            match counts
                .iter_mut()
                .find(|count| count.version_id == row.version_id && count.source == row.source)
            {
                Some(count) => count.count += 1,
                None => counts.push(AcceptanceCount {
                    version_id: row.version_id,
                    source: row.source,
                    count: 1,
                }),
            }
        }
        Ok(counts)
    }
}

/// Settings rows and the version, like the two SQL tables.
#[derive(Debug, Default)]
pub struct InMemorySettings(Mutex<StoredSettings>);

impl InMemorySettings {
    #[must_use]
    pub fn stored(&self) -> StoredSettings {
        self.0.lock().expect("lock").clone()
    }
}

#[async_trait]
impl SettingsRepository for InMemorySettings {
    async fn load(&self) -> AppResult<StoredSettings> {
        Ok(self.stored())
    }

    async fn save(
        &self,
        changes: &[(String, String)],
        _admin_id: Uuid,
        _at: DateTime<Utc>,
    ) -> AppResult<i64> {
        let mut stored = self.0.lock().expect("lock");
        for (key, value) in changes {
            match stored
                .values
                .iter_mut()
                .find(|(existing, _)| existing == key)
            {
                Some((_, old)) => value.clone_into(old),
                None => stored.values.push((key.clone(), value.clone())),
            }
        }
        stored.version += 1;
        Ok(stored.version)
    }
}

/// Objects by key, like a bucket.
#[derive(Debug, Default)]
pub struct InMemoryStorage(Mutex<std::collections::BTreeMap<String, Vec<u8>>>);

impl InMemoryStorage {
    #[must_use]
    pub fn contains(&self, key: &str) -> bool {
        self.0.lock().expect("lock").contains_key(key)
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.0.lock().expect("lock").is_empty()
    }
}

#[async_trait]
impl FileStorage for InMemoryStorage {
    async fn put(&self, key: &str, bytes: Vec<u8>, _content_type: &str) -> AppResult<()> {
        self.0.lock().expect("lock").insert(key.to_owned(), bytes);
        Ok(())
    }

    async fn get(&self, key: &str) -> AppResult<Option<Vec<u8>>> {
        Ok(self.0.lock().expect("lock").get(key).cloned())
    }

    async fn delete(&self, key: &str) -> AppResult<()> {
        self.0.lock().expect("lock").remove(key);
        Ok(())
    }
}

/// The `files` table.
#[derive(Debug, Default)]
pub struct InMemoryFiles(Mutex<Vec<StoredFile>>);

#[async_trait]
impl FileRepository for InMemoryFiles {
    async fn insert(&self, file: &StoredFile) -> AppResult<()> {
        self.0.lock().expect("lock").push(file.clone());
        Ok(())
    }

    async fn find(&self, id: Uuid) -> AppResult<Option<StoredFile>> {
        Ok(self
            .0
            .lock()
            .expect("lock")
            .iter()
            .find(|file| file.id == id)
            .cloned())
    }

    async fn find_by_key(&self, key: &str) -> AppResult<Option<StoredFile>> {
        Ok(self
            .0
            .lock()
            .expect("lock")
            .iter()
            .find(|file| file.key == key)
            .cloned())
    }

    async fn delete(&self, id: Uuid) -> AppResult<()> {
        self.0.lock().expect("lock").retain(|file| file.id != id);
        Ok(())
    }
}

/// The `jobs` and `job_schedules` tables.
impl InMemoryJobs {
    /// Every job, as stored.
    #[must_use]
    pub fn all(&self) -> Vec<Job> {
        self.jobs.lock().expect("lock").clone()
    }
}

#[derive(Debug, Default)]
pub struct InMemoryJobs {
    jobs: Mutex<Vec<Job>>,
    schedules: Mutex<Vec<ScheduleState>>,
}

#[async_trait]
impl JobRepository for InMemoryJobs {
    async fn insert(&self, job: &Job) -> AppResult<bool> {
        let mut jobs = self.jobs.lock().expect("lock");
        let duplicate = job.unique_key.is_some()
            && jobs.iter().any(|other| {
                other.unique_key == job.unique_key
                    && matches!(other.status, JobStatus::Queued | JobStatus::Running)
            });
        if !duplicate {
            jobs.push(job.clone());
        }
        Ok(!duplicate)
    }

    async fn claim(
        &self,
        now: DateTime<Utc>,
        locked_until: DateTime<Utc>,
        limit: i64,
    ) -> AppResult<Vec<Job>> {
        let mut jobs = self.jobs.lock().expect("lock");
        let mut due: Vec<&mut Job> = jobs
            .iter_mut()
            .filter(|job| match job.status {
                JobStatus::Queued => job.run_at <= now,
                JobStatus::Running => job.locked_until.is_some_and(|until| until <= now),
                _ => false,
            })
            .collect();
        due.sort_by_key(|job| job.run_at);
        Ok(due
            .into_iter()
            .take(usize::try_from(limit).unwrap_or(0))
            .map(|job| {
                job.status = JobStatus::Running;
                job.attempts += 1;
                job.locked_until = Some(locked_until);
                job.clone()
            })
            .collect())
    }

    async fn succeed(&self, id: Uuid, at: DateTime<Utc>) -> AppResult<()> {
        if let Some(job) = self
            .jobs
            .lock()
            .expect("lock")
            .iter_mut()
            .find(|job| job.id == id)
        {
            job.status = JobStatus::Succeeded;
            job.locked_until = None;
            job.finished_at = Some(at);
        }
        Ok(())
    }

    async fn fail(
        &self,
        id: Uuid,
        at: DateTime<Utc>,
        error: &str,
        retry_at: Option<DateTime<Utc>>,
    ) -> AppResult<()> {
        if let Some(job) = self
            .jobs
            .lock()
            .expect("lock")
            .iter_mut()
            .find(|job| job.id == id)
        {
            job.last_error = Some(error.to_owned());
            job.locked_until = None;
            if let Some(retry_at) = retry_at {
                job.status = JobStatus::Queued;
                job.run_at = retry_at;
            } else {
                job.status = JobStatus::Dead;
                job.finished_at = Some(at);
            }
        }
        Ok(())
    }

    async fn find(&self, id: Uuid) -> AppResult<Option<Job>> {
        Ok(self
            .jobs
            .lock()
            .expect("lock")
            .iter()
            .find(|job| job.id == id)
            .cloned())
    }

    async fn list(&self, filter: &JobFilter, page: &PageRequest) -> AppResult<Page<Job>> {
        let mut jobs: Vec<Job> = self
            .jobs
            .lock()
            .expect("lock")
            .iter()
            .filter(|job| filter.status.is_none_or(|status| job.status == status))
            .filter(|job| filter.kind.as_ref().is_none_or(|kind| &job.kind == kind))
            .filter(|job| {
                page.after
                    .is_none_or(|after| (job.created_at, job.id) < (after.created_at, after.id))
            })
            .cloned()
            .collect();
        jobs.sort_by_key(|job| std::cmp::Reverse((job.created_at, job.id)));
        jobs.truncate(usize::try_from(page.fetch_size()).unwrap_or(0));
        Ok(Page::from_rows(jobs, page))
    }

    async fn counts(&self) -> AppResult<Vec<(JobStatus, i64)>> {
        let jobs = self.jobs.lock().expect("lock");
        Ok(JobStatus::ALL
            .into_iter()
            .map(|status| {
                let count = jobs.iter().filter(|job| job.status == status).count();
                (status, i64::try_from(count).unwrap_or(i64::MAX))
            })
            .filter(|(_, count)| *count > 0)
            .collect())
    }

    async fn requeue(&self, id: Uuid, at: DateTime<Utc>) -> AppResult<bool> {
        let mut jobs = self.jobs.lock().expect("lock");
        let Some(job) = jobs.iter_mut().find(|job| {
            job.id == id && matches!(job.status, JobStatus::Dead | JobStatus::Cancelled)
        }) else {
            return Ok(false);
        };
        job.status = JobStatus::Queued;
        job.attempts = 0;
        job.run_at = at;
        job.finished_at = None;
        Ok(true)
    }

    async fn cancel(&self, id: Uuid, at: DateTime<Utc>) -> AppResult<bool> {
        let mut jobs = self.jobs.lock().expect("lock");
        let Some(job) = jobs
            .iter_mut()
            .find(|job| job.id == id && job.status == JobStatus::Queued)
        else {
            return Ok(false);
        };
        job.status = JobStatus::Cancelled;
        job.finished_at = Some(at);
        Ok(true)
    }

    async fn delete_finished(&self, status: JobStatus, before: DateTime<Utc>) -> AppResult<u64> {
        let mut jobs = self.jobs.lock().expect("lock");
        let count = jobs.len();
        jobs.retain(|job| !(job.status == status && job.finished_at.is_some_and(|at| at < before)));
        Ok((count - jobs.len()) as u64)
    }

    async fn schedules(&self) -> AppResult<Vec<ScheduleState>> {
        Ok(self.schedules.lock().expect("lock").clone())
    }

    async fn ensure_schedule(&self, kind: &str, next_run_at: DateTime<Utc>) -> AppResult<()> {
        let mut schedules = self.schedules.lock().expect("lock");
        if !schedules.iter().any(|state| state.kind == kind) {
            schedules.push(ScheduleState {
                kind: kind.to_owned(),
                enabled: true,
                next_run_at,
                last_run_at: None,
            });
        }
        Ok(())
    }

    async fn advance_schedule(
        &self,
        kind: &str,
        due: DateTime<Utc>,
        next: DateTime<Utc>,
    ) -> AppResult<bool> {
        let mut schedules = self.schedules.lock().expect("lock");
        let Some(state) = schedules
            .iter_mut()
            .find(|state| state.kind == kind && state.next_run_at == due)
        else {
            return Ok(false);
        };
        state.last_run_at = Some(due);
        state.next_run_at = next;
        Ok(true)
    }

    async fn set_schedule_enabled(
        &self,
        kind: &str,
        enabled: bool,
        next_run_at: DateTime<Utc>,
    ) -> AppResult<()> {
        let mut schedules = self.schedules.lock().expect("lock");
        match schedules.iter_mut().find(|state| state.kind == kind) {
            Some(state) => {
                state.enabled = enabled;
                state.next_run_at = next_run_at;
            }
            None => schedules.push(ScheduleState {
                kind: kind.to_owned(),
                enabled,
                next_run_at,
                last_run_at: None,
            }),
        }
        Ok(())
    }
}

/// The `admin_two_factor` and `admin_recovery_codes` tables.
#[derive(Debug, Default)]
pub struct InMemoryTwoFactor {
    secrets: Mutex<Vec<crate::auth::TwoFactor>>,
    /// (admin, hash, used)
    codes: Mutex<Vec<(Uuid, [u8; 32], bool)>>,
}

#[async_trait]
impl crate::auth::TwoFactorRepository for InMemoryTwoFactor {
    async fn find(&self, admin_id: Uuid) -> AppResult<Option<crate::auth::TwoFactor>> {
        Ok(self
            .secrets
            .lock()
            .expect("lock")
            .iter()
            .find(|found| found.admin_id == admin_id)
            .cloned())
    }

    async fn save_pending(&self, two_factor: &crate::auth::TwoFactor) -> AppResult<bool> {
        let mut secrets = self.secrets.lock().expect("lock");
        if secrets
            .iter()
            .any(|found| found.admin_id == two_factor.admin_id && found.enabled_at.is_some())
        {
            return Ok(false);
        }
        secrets.retain(|found| found.admin_id != two_factor.admin_id);
        secrets.push(two_factor.clone());
        Ok(true)
    }

    async fn enable(&self, admin_id: Uuid, at: DateTime<Utc>, step: i64) -> AppResult<bool> {
        let mut secrets = self.secrets.lock().expect("lock");
        let Some(found) = secrets
            .iter_mut()
            .find(|found| found.admin_id == admin_id && found.enabled_at.is_none())
        else {
            return Ok(false);
        };
        found.enabled_at = Some(at);
        found.last_used_step = Some(step);
        Ok(true)
    }

    async fn use_step(&self, admin_id: Uuid, step: i64) -> AppResult<bool> {
        let mut secrets = self.secrets.lock().expect("lock");
        let Some(found) = secrets.iter_mut().find(|found| {
            found.admin_id == admin_id && found.last_used_step.is_none_or(|used| used < step)
        }) else {
            return Ok(false);
        };
        found.last_used_step = Some(step);
        Ok(true)
    }

    async fn delete(&self, admin_id: Uuid) -> AppResult<()> {
        self.secrets
            .lock()
            .expect("lock")
            .retain(|found| found.admin_id != admin_id);
        self.codes
            .lock()
            .expect("lock")
            .retain(|(owner, _, _)| *owner != admin_id);
        Ok(())
    }

    async fn replace_recovery_codes(&self, admin_id: Uuid, hashes: &[[u8; 32]]) -> AppResult<()> {
        let mut codes = self.codes.lock().expect("lock");
        codes.retain(|(owner, _, _)| *owner != admin_id);
        codes.extend(hashes.iter().map(|hash| (admin_id, *hash, false)));
        Ok(())
    }

    async fn use_recovery_code(
        &self,
        admin_id: Uuid,
        hash: &[u8; 32],
        _at: DateTime<Utc>,
    ) -> AppResult<bool> {
        let mut codes = self.codes.lock().expect("lock");
        let Some(code) = codes
            .iter_mut()
            .find(|(owner, stored, used)| *owner == admin_id && stored == hash && !used)
        else {
            return Ok(false);
        };
        code.2 = true;
        Ok(true)
    }

    async fn recovery_codes_left(&self, admin_id: Uuid) -> AppResult<u64> {
        Ok(self
            .codes
            .lock()
            .expect("lock")
            .iter()
            .filter(|(owner, _, used)| *owner == admin_id && !used)
            .count() as u64)
    }
}

/// App user accounts over [`InMemoryUsers`], with password hashes beside them.
#[derive(Default)]
pub struct InMemoryAccounts {
    users: Arc<InMemoryUsers>,
    passwords: Mutex<HashMap<Uuid, String>>,
    identities: Mutex<Vec<(IdentityProvider, String, Uuid)>>,
    photos: Mutex<HashMap<Uuid, Uuid>>,
}

impl InMemoryAccounts {
    /// `(provider, subject, user id)` of every linked identity.
    #[must_use]
    pub fn identities(&self) -> Vec<(IdentityProvider, String, Uuid)> {
        self.identities.lock().expect("lock").clone()
    }

    fn credentials(&self, user: AppUser) -> AccountCredentials {
        let password_hash = self.passwords.lock().expect("lock").get(&user.id).cloned();
        AccountCredentials {
            user,
            password_hash,
        }
    }
}

#[async_trait]
impl AccountRepository for InMemoryAccounts {
    async fn find_credentials(&self, email: &str) -> AppResult<Option<AccountCredentials>> {
        let user = self
            .users
            .0
            .lock()
            .expect("lock")
            .iter()
            .find(|user| user.email == email)
            .cloned();
        Ok(user.map(|user| self.credentials(user)))
    }

    async fn find_credentials_by_id(&self, id: Uuid) -> AppResult<Option<AccountCredentials>> {
        let user = self.users.find(id).await?;
        Ok(user.map(|user| self.credentials(user)))
    }

    async fn create(&self, user: &AppUser, password_hash: Option<&str>) -> AppResult<()> {
        let mut users = self.users.0.lock().expect("lock");
        if users.iter().any(|existing| existing.email == user.email) {
            return Err(AppError::Conflict("email taken".into()));
        }
        users.push(user.clone());
        if let Some(hash) = password_hash {
            self.passwords
                .lock()
                .expect("lock")
                .insert(user.id, hash.to_owned());
        }
        Ok(())
    }

    async fn find_by_identity(
        &self,
        provider: IdentityProvider,
        subject: &str,
    ) -> AppResult<Option<AccountCredentials>> {
        let user_id = self
            .identities
            .lock()
            .expect("lock")
            .iter()
            .find(|(p, s, _)| *p == provider && s == subject)
            .map(|(_, _, id)| *id);
        match user_id {
            Some(id) => self.find_credentials_by_id(id).await,
            None => Ok(None),
        }
    }

    async fn link_identity(
        &self,
        user_id: Uuid,
        provider: IdentityProvider,
        subject: &str,
        _at: DateTime<Utc>,
    ) -> AppResult<()> {
        let mut identities = self.identities.lock().expect("lock");
        if !identities
            .iter()
            .any(|(p, s, _)| *p == provider && s == subject)
        {
            identities.push((provider, subject.to_owned(), user_id));
        }
        Ok(())
    }

    async fn identities(&self, user_id: Uuid) -> AppResult<Vec<IdentityProvider>> {
        let linked = self.identities.lock().expect("lock");
        Ok(IdentityProvider::ALL
            .into_iter()
            .filter(|provider| {
                linked
                    .iter()
                    .any(|(p, _, user)| p == provider && *user == user_id)
            })
            .collect())
    }

    async fn record_sign_in(&self, id: Uuid, at: DateTime<Utc>) -> AppResult<()> {
        if let Some(user) = self
            .users
            .0
            .lock()
            .expect("lock")
            .iter_mut()
            .find(|user| user.id == id)
        {
            user.last_sign_in_at = Some(at);
        }
        Ok(())
    }

    async fn delete(&self, id: Uuid) -> AppResult<bool> {
        let mut users = self.users.0.lock().expect("lock");
        let before = users.len();
        users.retain(|user| user.id != id);
        self.passwords.lock().expect("lock").remove(&id);
        self.identities
            .lock()
            .expect("lock")
            .retain(|(_, _, user)| *user != id);
        self.photos.lock().expect("lock").remove(&id);
        Ok(users.len() < before)
    }

    async fn update_name(&self, id: Uuid, name: Option<&str>) -> AppResult<()> {
        if let Some(user) = self
            .users
            .0
            .lock()
            .expect("lock")
            .iter_mut()
            .find(|user| user.id == id)
        {
            user.name = name.map(str::to_owned);
        }
        Ok(())
    }

    async fn update_password(&self, id: Uuid, password_hash: &str) -> AppResult<()> {
        self.passwords
            .lock()
            .expect("lock")
            .insert(id, password_hash.to_owned());
        Ok(())
    }

    async fn update_email(&self, id: Uuid, email: &str) -> AppResult<()> {
        let mut users = self.users.0.lock().expect("lock");
        if users
            .iter()
            .any(|user| user.email == email && user.id != id)
        {
            return Err(AppError::Conflict("email taken".into()));
        }
        if let Some(user) = users.iter_mut().find(|user| user.id == id) {
            email.clone_into(&mut user.email);
        }
        Ok(())
    }

    async fn photo(&self, id: Uuid) -> AppResult<Option<Uuid>> {
        Ok(self.photos.lock().expect("lock").get(&id).copied())
    }

    async fn set_photo(&self, id: Uuid, file_id: Option<Uuid>) -> AppResult<Option<Uuid>> {
        let mut photos = self.photos.lock().expect("lock");
        Ok(match file_id {
            Some(file_id) => photos.insert(id, file_id),
            None => photos.remove(&id),
        })
    }
}

#[derive(Default)]
pub struct InMemoryAppTokens(Mutex<Vec<TokenPair>>);

/// Sign-in history rows, like the SQL table.
#[derive(Debug, Default)]
pub struct InMemorySignIns(Mutex<Vec<SignInEvent>>);

impl InMemorySignIns {
    /// Every row, oldest first.
    #[must_use]
    pub fn all(&self) -> Vec<SignInEvent> {
        self.0.lock().expect("lock").clone()
    }
}

#[async_trait]
impl SignInHistoryRepository for InMemorySignIns {
    async fn record(&self, event: &SignInEvent) -> AppResult<()> {
        self.0.lock().expect("lock").push(event.clone());
        Ok(())
    }

    async fn for_user(&self, user_id: Uuid, limit: u32) -> AppResult<Vec<SignInEvent>> {
        let mut rows: Vec<SignInEvent> = self
            .all()
            .into_iter()
            .filter(|event| event.user_id == user_id)
            .collect();
        rows.sort_by(|a, b| b.at.cmp(&a.at).then(b.id.cmp(&a.id)));
        rows.truncate(limit as usize);
        Ok(rows)
    }

    async fn delete_before(&self, before: DateTime<Utc>) -> AppResult<u64> {
        let mut rows = self.0.lock().expect("lock");
        let count = rows.len();
        rows.retain(|event| event.at >= before);
        Ok((count - rows.len()) as u64)
    }
}

impl InMemoryAppTokens {
    #[must_use]
    pub fn all(&self) -> Vec<TokenPair> {
        self.0.lock().expect("lock").clone()
    }
}

#[async_trait]
impl AppTokenRepository for InMemoryAppTokens {
    async fn insert(&self, pair: &TokenPair) -> AppResult<()> {
        self.0.lock().expect("lock").push(pair.clone());
        Ok(())
    }

    async fn find_by_access(
        &self,
        hash: &[u8; 32],
        now: DateTime<Utc>,
    ) -> AppResult<Option<TokenPair>> {
        Ok(self
            .0
            .lock()
            .expect("lock")
            .iter()
            .find(|pair| {
                &pair.access_hash == hash
                    && pair.access_expires_at > now
                    && pair.revoked_at.is_none()
            })
            .cloned())
    }

    async fn find_by_refresh(&self, hash: &[u8; 32]) -> AppResult<Option<TokenPair>> {
        Ok(self
            .0
            .lock()
            .expect("lock")
            .iter()
            .find(|pair| &pair.refresh_hash == hash)
            .cloned())
    }

    async fn mark_used(&self, id: Uuid, at: DateTime<Utc>) -> AppResult<bool> {
        let mut pairs = self.0.lock().expect("lock");
        let Some(pair) = pairs
            .iter_mut()
            .find(|pair| pair.id == id && pair.used_at.is_none() && pair.revoked_at.is_none())
        else {
            return Ok(false);
        };
        pair.used_at = Some(at);
        Ok(true)
    }

    async fn revoke_family(&self, family_id: Uuid, at: DateTime<Utc>) -> AppResult<()> {
        for pair in self.0.lock().expect("lock").iter_mut() {
            if pair.family_id == family_id && pair.revoked_at.is_none() {
                pair.revoked_at = Some(at);
            }
        }
        Ok(())
    }

    async fn count_active_families(&self, user_id: Uuid, now: DateTime<Utc>) -> AppResult<u64> {
        let families: std::collections::BTreeSet<Uuid> = self
            .0
            .lock()
            .expect("lock")
            .iter()
            .filter(|pair| {
                pair.user_id == user_id
                    && pair.used_at.is_none()
                    && pair.revoked_at.is_none()
                    && pair.refresh_expires_at > now
            })
            .map(|pair| pair.family_id)
            .collect();
        Ok(families.len() as u64)
    }

    async fn revoke_user(&self, user_id: Uuid, at: DateTime<Utc>) -> AppResult<()> {
        for pair in self.0.lock().expect("lock").iter_mut() {
            if pair.user_id == user_id && pair.revoked_at.is_none() {
                pair.revoked_at = Some(at);
            }
        }
        Ok(())
    }

    async fn revoke_user_except(
        &self,
        user_id: Uuid,
        keep: Uuid,
        at: DateTime<Utc>,
    ) -> AppResult<()> {
        for pair in self.0.lock().expect("lock").iter_mut() {
            if pair.user_id == user_id && pair.family_id != keep && pair.revoked_at.is_none() {
                pair.revoked_at = Some(at);
            }
        }
        Ok(())
    }

    async fn delete_expired(&self, before: DateTime<Utc>) -> AppResult<u64> {
        let mut pairs = self.0.lock().expect("lock");
        let count = pairs.len();
        pairs.retain(|pair| pair.refresh_expires_at >= before);
        Ok((count - pairs.len()) as u64)
    }
}

#[derive(Default)]
pub struct InMemoryAppCodes(Mutex<Vec<(EmailCode, Option<DateTime<Utc>>)>>);

#[async_trait]
impl AppCodeRepository for InMemoryAppCodes {
    async fn insert(&self, code: &EmailCode) -> AppResult<()> {
        self.0.lock().expect("lock").push((code.clone(), None));
        Ok(())
    }

    async fn latest_active(&self, email: &str, now: DateTime<Utc>) -> AppResult<Option<EmailCode>> {
        Ok(self
            .0
            .lock()
            .expect("lock")
            .iter()
            .rev()
            .find(|(code, used)| code.email == email && used.is_none() && code.expires_at > now)
            .map(|(code, _)| code.clone()))
    }

    async fn record_failed_attempt(&self, id: Uuid) -> AppResult<()> {
        if let Some((code, _)) = self
            .0
            .lock()
            .expect("lock")
            .iter_mut()
            .find(|(code, _)| code.id == id)
        {
            code.failed_attempts += 1;
        }
        Ok(())
    }

    async fn consume(&self, id: Uuid, at: DateTime<Utc>) -> AppResult<bool> {
        let mut codes = self.0.lock().expect("lock");
        let Some((_, used)) = codes
            .iter_mut()
            .find(|(code, used)| code.id == id && used.is_none())
        else {
            return Ok(false);
        };
        *used = Some(at);
        Ok(true)
    }

    async fn revoke_all(&self, email: &str, at: DateTime<Utc>) -> AppResult<()> {
        for (code, used) in self.0.lock().expect("lock").iter_mut() {
            if code.email == email && used.is_none() {
                *used = Some(at);
            }
        }
        Ok(())
    }

    async fn delete_expired(&self, before: DateTime<Utc>) -> AppResult<u64> {
        let mut codes = self.0.lock().expect("lock");
        let count = codes.len();
        codes.retain(|(code, _)| code.expires_at >= before);
        Ok((count - codes.len()) as u64)
    }
}

/// Accepts tokens made by [`FakeIdTokens::token`]; refuses everything else.
pub struct FakeIdTokens;

impl FakeIdTokens {
    /// `fake:<provider>:<subject>:<email>:<verified>`.
    #[must_use]
    pub fn token(provider: IdentityProvider, subject: &str, email: &str, verified: bool) -> String {
        format!("fake:{provider}:{subject}:{email}:{verified}")
    }
}

#[async_trait]
impl IdTokenVerifier for FakeIdTokens {
    fn is_enabled(&self, _provider: IdentityProvider) -> bool {
        true
    }

    async fn verify(
        &self,
        provider: IdentityProvider,
        id_token: &str,
        _nonce: Option<&str>,
    ) -> AppResult<VerifiedIdentity> {
        let parts: Vec<&str> = id_token.split(':').collect();
        match parts.as_slice() {
            ["fake", p, subject, email, verified] if *p == provider.as_str() => {
                Ok(VerifiedIdentity {
                    provider,
                    subject: (*subject).to_owned(),
                    email: Some(email.to_lowercase()),
                    email_verified: *verified == "true",
                    name: None,
                })
            }
            _ => Err(AppError::Unauthorized),
        }
    }
}

/// Devices; the user's email comes from [`InMemoryUsers`], like a join.
pub struct InMemoryDevices {
    users: Arc<InMemoryUsers>,
    rows: Mutex<Vec<Device>>,
}

impl InMemoryDevices {
    /// Every device, as stored.
    #[must_use]
    pub fn all(&self) -> Vec<Device> {
        self.rows.lock().expect("lock").clone()
    }

    fn with_email(&self, mut device: Device) -> Device {
        device.user_email = device.user_id.and_then(|id| {
            self.users
                .0
                .lock()
                .expect("lock")
                .iter()
                .find(|user| user.id == id)
                .map(|user| user.email.clone())
        });
        device
    }
}

#[async_trait]
impl DeviceRepository for InMemoryDevices {
    async fn check_in(
        &self,
        check_in: &DeviceCheckIn,
        user_id: Option<Uuid>,
        now: DateTime<Utc>,
    ) -> AppResult<Device> {
        let mut rows = self.rows.lock().expect("lock");
        if let Some(token) = &check_in.push_token {
            for other in rows.iter_mut() {
                if other.installation_id != check_in.installation_id
                    && other.push_token.as_ref() == Some(token)
                {
                    other.push_token = None;
                }
            }
        }
        let fresh = |id, created_at| Device {
            id,
            installation_id: check_in.installation_id,
            user_id,
            user_email: None,
            platform: check_in.platform,
            app_version: check_in.app_version.clone(),
            build: check_in.build,
            os_version: check_in.os_version.clone(),
            model: check_in.model.clone(),
            locale: check_in.locale.clone(),
            push_token: check_in.push_token.clone(),
            test_build: check_in.test_build,
            test_marked: false,
            created_at,
            last_seen_at: now,
        };
        let device = if let Some(existing) = rows
            .iter_mut()
            .find(|device| device.installation_id == check_in.installation_id)
        {
            let test_marked = existing.test_marked;
            *existing = Device {
                test_marked,
                ..fresh(existing.id, existing.created_at)
            };
            existing.clone()
        } else {
            let device = fresh(Uuid::now_v7(), now);
            rows.push(device.clone());
            device
        };
        drop(rows);
        Ok(self.with_email(device))
    }

    async fn list(&self, filter: &DeviceFilter, page: &PageRequest) -> AppResult<Page<Device>> {
        let search = filter.search.as_deref().map(str::to_lowercase);
        let rows: Vec<Device> = self.rows.lock().expect("lock").clone();
        let mut rows: Vec<Device> = rows
            .into_iter()
            .map(|device| self.with_email(device))
            .filter(|device| filter.platform.is_none_or(|p| device.platform == p))
            .filter(|device| filter.user_id.is_none_or(|id| device.user_id == Some(id)))
            .filter(|device| !filter.test_only || device.is_test())
            .filter(|device| {
                search.as_deref().is_none_or(|text| {
                    [
                        device.user_email.as_deref(),
                        device.model.as_deref(),
                        Some(device.app_version.as_str()),
                    ]
                    .into_iter()
                    .flatten()
                    .any(|value| value.to_lowercase().contains(text))
                })
            })
            .filter(|device| {
                page.after.is_none_or(|after| {
                    (device.created_at, device.id) < (after.created_at, after.id)
                })
            })
            .collect();
        rows.sort_by_key(|device| std::cmp::Reverse((device.created_at, device.id)));
        rows.truncate(usize::try_from(page.fetch_size()).expect("small"));
        Ok(Page::from_rows(rows, page))
    }

    async fn stats(&self, active_since: DateTime<Utc>) -> AppResult<DeviceStats> {
        let rows = self.rows.lock().expect("lock");
        let count = |keep: &dyn Fn(&Device) -> bool| rows.iter().filter(|d| keep(d)).count() as u64;
        let by_platform = Platform::ALL
            .into_iter()
            .map(|platform| (platform, count(&|d: &Device| d.platform == platform)))
            .filter(|(_, total)| *total > 0)
            .collect();
        Ok(DeviceStats {
            total: rows.len() as u64,
            active: count(&|d: &Device| d.last_seen_at >= active_since),
            with_push: count(&|d: &Device| d.push_token.is_some()),
            test: count(&|d: &Device| d.is_test()),
            by_platform,
        })
    }

    async fn set_test_marked(&self, id: Uuid, marked: bool) -> AppResult<Option<Device>> {
        let mut rows = self.rows.lock().expect("lock");
        let Some(device) = rows.iter_mut().find(|device| device.id == id) else {
            return Ok(None);
        };
        device.test_marked = marked;
        let device = device.clone();
        drop(rows);
        Ok(Some(self.with_email(device)))
    }
}

/// Push templates; names are unique with case ignored, as in PostgreSQL.
#[derive(Default)]
pub struct InMemoryPushTemplates(Mutex<Vec<crate::push::PushTemplate>>);

impl InMemoryPushTemplates {
    fn name_taken(
        rows: &[crate::push::PushTemplate],
        template: &crate::push::PushTemplate,
    ) -> bool {
        rows.iter().any(|row| {
            row.id != template.id && row.name.to_lowercase() == template.name.to_lowercase()
        })
    }
}

#[async_trait]
impl crate::push::PushTemplateRepository for InMemoryPushTemplates {
    async fn list(
        &self,
        search: Option<&str>,
        limit: usize,
    ) -> AppResult<Vec<crate::push::PushTemplate>> {
        let search = search.map(str::to_lowercase);
        let mut rows: Vec<_> = self
            .0
            .lock()
            .expect("lock")
            .iter()
            .filter(|row| {
                search.as_deref().is_none_or(|text| {
                    row.name.to_lowercase().contains(text)
                        || row
                            .title
                            .iter()
                            .any(|(_, title)| title.to_lowercase().contains(text))
                })
            })
            .cloned()
            .collect();
        rows.sort_by_key(|row| row.name.to_lowercase());
        rows.truncate(limit);
        Ok(rows)
    }

    async fn get(&self, id: Uuid) -> AppResult<Option<crate::push::PushTemplate>> {
        Ok(self
            .0
            .lock()
            .expect("lock")
            .iter()
            .find(|row| row.id == id)
            .cloned())
    }

    async fn insert(&self, template: &crate::push::PushTemplate) -> AppResult<()> {
        let mut rows = self.0.lock().expect("lock");
        if Self::name_taken(&rows, template) {
            return Err(AppError::Conflict("This record already exists.".into()));
        }
        rows.push(template.clone());
        Ok(())
    }

    async fn update(&self, template: &crate::push::PushTemplate) -> AppResult<bool> {
        let mut rows = self.0.lock().expect("lock");
        if Self::name_taken(&rows, template) {
            return Err(AppError::Conflict("This record already exists.".into()));
        }
        let Some(row) = rows
            .iter_mut()
            .find(|row| row.id == template.id && row.revision + 1 == template.revision)
        else {
            return Ok(false);
        };
        *row = crate::push::PushTemplate {
            use_count: row.use_count,
            last_used_at: row.last_used_at,
            ..template.clone()
        };
        Ok(true)
    }

    async fn delete(&self, id: Uuid) -> AppResult<bool> {
        let mut rows = self.0.lock().expect("lock");
        let before = rows.len();
        rows.retain(|row| row.id != id);
        Ok(rows.len() < before)
    }

    async fn mark_used(&self, id: Uuid, at: DateTime<Utc>) -> AppResult<()> {
        if let Some(row) = self
            .0
            .lock()
            .expect("lock")
            .iter_mut()
            .find(|row| row.id == id)
        {
            row.use_count += 1;
            row.last_used_at = Some(at);
        }
        Ok(())
    }
}

/// Saved email texts; [`Self::fail`] makes every read fail.
#[derive(Default)]
pub struct InMemoryEmailTemplates {
    rows: Mutex<Vec<SavedEmail>>,
    broken: std::sync::atomic::AtomicBool,
}

impl InMemoryEmailTemplates {
    pub fn fail(&self) {
        self.broken.store(true, std::sync::atomic::Ordering::SeqCst);
    }
}

#[async_trait]
impl EmailTemplateRepository for InMemoryEmailTemplates {
    async fn all(&self) -> AppResult<Vec<SavedEmail>> {
        if self.broken.load(std::sync::atomic::Ordering::SeqCst) {
            return Err(AppError::internal("the database is down"));
        }
        Ok(self.rows.lock().expect("lock").clone())
    }

    async fn get(&self, key: &str) -> AppResult<Option<SavedEmail>> {
        Ok(self.all().await?.into_iter().find(|row| row.key == key))
    }

    async fn save(&self, email: &SavedEmail) -> AppResult<bool> {
        let mut rows = self.rows.lock().expect("lock");
        let Some(row) = rows.iter_mut().find(|row| row.key == email.key) else {
            rows.push(email.clone());
            return Ok(true);
        };
        if row.revision + 1 != email.revision {
            return Ok(false);
        }
        *row = email.clone();
        Ok(true)
    }
}

/// Feedback and its notes, with the sender's email as in the SQL join.
pub struct InMemoryFeedback {
    users: Arc<InMemoryUsers>,
    rows: Mutex<Vec<Feedback>>,
    /// `(feedback id, note)`.
    notes: Mutex<Vec<(Uuid, FeedbackNote)>>,
}

impl InMemoryFeedback {
    /// Every feedback, oldest first.
    #[must_use]
    pub fn all(&self) -> Vec<Feedback> {
        let rows = self.rows.lock().expect("lock").clone();
        rows.into_iter().map(|row| self.joined(row)).collect()
    }

    /// The user's email; no user at all once the account is deleted.
    fn joined(&self, mut row: Feedback) -> Feedback {
        row.user_email = row.user_id.and_then(|id| {
            let users = self.users.0.lock().expect("lock");
            let user = users.iter().find(|user| user.id == id)?;
            Some(user.email.clone())
        });
        row.user_id = row.user_id.filter(|_| row.user_email.is_some());
        row
    }

    fn matches(&self, row: &Feedback, search: &str) -> bool {
        let notes = self.notes.lock().expect("lock");
        [
            Some(row.message.as_str()),
            row.reply_email.as_deref(),
            row.user_email.as_deref(),
            row.device.model.as_deref(),
            row.device.app_version.as_deref(),
        ]
        .into_iter()
        .flatten()
        .chain(
            notes
                .iter()
                .filter(|(id, _)| *id == row.id)
                .map(|(_, note)| note.text.as_str()),
        )
        .any(|text| text.to_lowercase().contains(search))
    }
}

#[async_trait]
impl FeedbackRepository for InMemoryFeedback {
    async fn insert(&self, feedback: &Feedback) -> AppResult<()> {
        self.rows.lock().expect("lock").push(feedback.clone());
        Ok(())
    }

    async fn list(&self, filter: &FeedbackFilter, page: &PageRequest) -> AppResult<Page<Feedback>> {
        let search = filter.search.as_deref().map(str::to_lowercase);
        let mut rows: Vec<Feedback> = self
            .all()
            .into_iter()
            .filter(|row| filter.status.is_none_or(|status| row.status == status))
            .filter(|row| {
                filter
                    .category
                    .is_none_or(|category| row.category == category)
            })
            .filter(|row| search.as_deref().is_none_or(|text| self.matches(row, text)))
            .filter(|row| {
                page.after
                    .is_none_or(|after| (row.created_at, row.id) < (after.created_at, after.id))
            })
            .collect();
        rows.sort_by_key(|row| std::cmp::Reverse((row.created_at, row.id)));
        Ok(Page::from_rows(rows, page))
    }

    async fn counts(&self) -> AppResult<Vec<(FeedbackStatus, u64)>> {
        let rows = self.rows.lock().expect("lock");
        Ok(FeedbackStatus::ALL
            .into_iter()
            .map(|status| {
                let count = rows.iter().filter(|row| row.status == status).count();
                (status, count as u64)
            })
            .collect())
    }

    async fn get(&self, id: Uuid) -> AppResult<Option<Feedback>> {
        Ok(self.all().into_iter().find(|row| row.id == id))
    }

    async fn set_status(
        &self,
        id: Uuid,
        status: FeedbackStatus,
        at: DateTime<Utc>,
        by: &str,
    ) -> AppResult<bool> {
        let mut rows = self.rows.lock().expect("lock");
        let Some(row) = rows.iter_mut().find(|row| row.id == id) else {
            return Ok(false);
        };
        row.status = status;
        row.status_changed_at = Some(at);
        row.status_changed_by = Some(by.to_owned());
        Ok(true)
    }

    async fn add_note(&self, feedback_id: Uuid, note: &FeedbackNote) -> AppResult<bool> {
        if self.get(feedback_id).await?.is_none() {
            return Ok(false);
        }
        self.notes
            .lock()
            .expect("lock")
            .push((feedback_id, note.clone()));
        Ok(true)
    }

    async fn notes(&self, feedback_id: Uuid) -> AppResult<Vec<FeedbackNote>> {
        let notes = self.notes.lock().expect("lock");
        Ok(notes
            .iter()
            .filter(|(id, _)| *id == feedback_id)
            .map(|(_, note)| note.clone())
            .collect())
    }

    async fn delete(&self, id: Uuid) -> AppResult<bool> {
        self.notes
            .lock()
            .expect("lock")
            .retain(|(feedback, _)| *feedback != id);
        let mut rows = self.rows.lock().expect("lock");
        let before = rows.len();
        rows.retain(|row| row.id != id);
        Ok(rows.len() < before)
    }

    async fn orphans(&self, limit: u32) -> AppResult<Vec<Feedback>> {
        Ok(self
            .all()
            .into_iter()
            .filter(|row| row.from_account && row.user_id.is_none())
            .take(limit as usize)
            .collect())
    }
}

/// One stored report: the group and everything counted about it.
#[derive(Clone)]
struct AppErrorRow {
    group: ErrorGroup,
    fingerprint: [u8; 32],
    alerted_at: Option<DateTime<Utc>>,
    samples: Vec<ErrorSample>,
}

impl AppErrorRow {
    fn joined(&self, since: DateTime<Utc>, counts: &[AppErrorHour]) -> ErrorGroup {
        let own = || counts.iter().filter(|count| count.group == self.group.id);
        ErrorGroup {
            recent: own()
                .filter(|count| count.hour >= since)
                .map(|count| count.count)
                .sum(),
            platforms: Platform::ALL
                .into_iter()
                .filter(|platform| own().any(|count| count.platform == *platform))
                .collect(),
            ..self.group.clone()
        }
    }
}

#[derive(Clone)]
struct AppErrorHour {
    group: Uuid,
    hour: DateTime<Utc>,
    platform: Platform,
    app_version: String,
    count: u64,
}

#[derive(Default)]
pub struct InMemoryAppErrors {
    rows: Mutex<Vec<AppErrorRow>>,
    counts: Mutex<Vec<AppErrorHour>>,
}

impl InMemoryAppErrors {
    fn groups(&self, since: DateTime<Utc>) -> Vec<ErrorGroup> {
        let counts = self.counts.lock().expect("lock");
        let rows = self.rows.lock().expect("lock");
        rows.iter().map(|row| row.joined(since, &counts)).collect()
    }

    fn versions(&self, id: Uuid) -> Vec<String> {
        let counts = self.counts.lock().expect("lock");
        counts
            .iter()
            .filter(|count| count.group == id)
            .map(|count| count.app_version.clone())
            .collect()
    }
}

#[async_trait]
impl AppErrorRepository for InMemoryAppErrors {
    async fn record(
        &self,
        report: &ErrorReport,
        at: DateTime<Utc>,
        max_groups: u32,
    ) -> AppResult<bool> {
        let mut counts = self.counts.lock().expect("lock");
        let mut rows = self.rows.lock().expect("lock");
        let found = rows
            .iter()
            .position(|row| row.fingerprint == report.fingerprint);
        let index = match found {
            Some(index) => index,
            None if rows.len() >= max_groups as usize => return Ok(false),
            None => {
                rows.push(AppErrorRow {
                    group: ErrorGroup {
                        id: Uuid::now_v7(),
                        status: ErrorStatus::Open,
                        exception_class: report.exception_class.clone(),
                        tag: report.tag.clone(),
                        message: String::new(),
                        fatal: false,
                        total: 0,
                        recent: 0,
                        platforms: Vec::new(),
                        first_seen_at: at,
                        last_seen_at: at,
                        status_changed_at: None,
                        status_changed_by: None,
                    },
                    fingerprint: report.fingerprint,
                    alerted_at: None,
                    samples: Vec::new(),
                });
                rows.len() - 1
            }
        };
        let row = &mut rows[index];
        let group = &mut row.group;
        let same = |count: &AppErrorHour| {
            count.group == group.id
                && count.platform == report.platform
                && count.app_version == report.app_version
        };
        let had_it = counts
            .iter()
            .any(|count| same(count) && group.status_changed_at.is_some_and(|at| count.hour <= at));
        if group.status == ErrorStatus::Resolved && !had_it {
            group.status = ErrorStatus::Open;
            group.status_changed_at = Some(at);
            group.status_changed_by = None;
        }
        let hour = hour_of(at);
        match counts
            .iter_mut()
            .find(|count| same(count) && count.hour == hour)
        {
            Some(count) => count.count += 1,
            None => counts.push(AppErrorHour {
                group: group.id,
                hour,
                platform: report.platform,
                app_version: report.app_version.clone(),
                count: 1,
            }),
        }
        group.message.clone_from(&report.message);
        group.fatal |= report.fatal;
        group.total += 1;
        group.last_seen_at = at;
        row.samples.insert(
            0,
            ErrorSample {
                id: Uuid::now_v7(),
                received_at: at,
                report: report.clone(),
            },
        );
        row.samples.truncate(MAX_SAMPLES);
        Ok(true)
    }

    async fn list(
        &self,
        filter: &ErrorFilter,
        page: &PageRequest,
        recent_since: DateTime<Utc>,
    ) -> AppResult<Page<ErrorGroup>> {
        let search = filter.search.as_deref().map(str::to_lowercase);
        let mut rows = self.groups(recent_since);
        rows.retain(|row| {
            filter.status.is_none_or(|status| row.status == status)
                && filter
                    .platform
                    .is_none_or(|platform| row.platforms.contains(&platform))
                && page
                    .after
                    .is_none_or(|after| (row.last_seen_at, row.id) < (after.created_at, after.id))
                && search.as_deref().is_none_or(|search| {
                    [
                        Some(row.message.clone()),
                        row.tag.clone(),
                        row.exception_class.clone(),
                    ]
                    .into_iter()
                    .flatten()
                    .chain(self.versions(row.id))
                    .any(|text| text.to_lowercase().contains(search))
                })
        });
        rows.sort_by_key(|row| std::cmp::Reverse((row.last_seen_at, row.id)));
        Ok(Page::from_rows(rows, page))
    }

    async fn totals(&self, since: DateTime<Utc>) -> AppResult<ErrorTotals> {
        let groups = self.groups(since);
        let count = |keep: &dyn Fn(&ErrorGroup) -> bool| {
            groups.iter().filter(|group| keep(group)).count() as u64
        };
        Ok(ErrorTotals {
            errors: groups.iter().map(|group| group.recent).sum(),
            new_groups: count(&|group| group.first_seen_at >= since),
            by_status: ErrorStatus::ALL.map(|status| count(&|group| group.status == status)),
        })
    }

    async fn get(&self, id: Uuid, recent_since: DateTime<Utc>) -> AppResult<Option<ErrorGroup>> {
        Ok(self
            .groups(recent_since)
            .into_iter()
            .find(|row| row.id == id))
    }

    async fn counts(&self, id: Uuid, since: DateTime<Utc>) -> AppResult<Vec<ErrorCount>> {
        let counts = self.counts.lock().expect("lock");
        Ok(counts
            .iter()
            .filter(|count| count.group == id && count.hour >= since)
            .map(|count| ErrorCount {
                day: count.hour.date_naive(),
                platform: count.platform,
                app_version: count.app_version.clone(),
                count: count.count,
            })
            .collect())
    }

    async fn samples(&self, id: Uuid) -> AppResult<Vec<ErrorSample>> {
        let rows = self.rows.lock().expect("lock");
        Ok(rows
            .iter()
            .find(|row| row.group.id == id)
            .map(|row| row.samples.clone())
            .unwrap_or_default())
    }

    async fn set_status(
        &self,
        id: Uuid,
        status: ErrorStatus,
        at: DateTime<Utc>,
        by: &str,
    ) -> AppResult<bool> {
        let mut rows = self.rows.lock().expect("lock");
        let Some(row) = rows.iter_mut().find(|row| row.group.id == id) else {
            return Ok(false);
        };
        row.group.status = status;
        row.group.status_changed_at = Some(at);
        row.group.status_changed_by = Some(by.to_owned());
        Ok(true)
    }

    async fn delete(&self, id: Uuid) -> AppResult<bool> {
        self.counts
            .lock()
            .expect("lock")
            .retain(|count| count.group != id);
        let mut rows = self.rows.lock().expect("lock");
        let before = rows.len();
        rows.retain(|row| row.group.id != id);
        Ok(rows.len() < before)
    }

    async fn spiking(&self, query: &SpikeQuery) -> AppResult<Vec<(ErrorGroup, u64)>> {
        let counts = self.counts.lock().expect("lock");
        let rows = self.rows.lock().expect("lock");
        let hours = (query.since - query.usual_since).num_hours().unsigned_abs();
        let mut found: Vec<(ErrorGroup, u64)> = rows
            .iter()
            .filter(|row| row.group.status == ErrorStatus::Open)
            .filter(|row| row.alerted_at.is_none_or(|at| at < query.alerted_before))
            .filter_map(|row| {
                let mut recent: HashMap<DateTime<Utc>, u64> = HashMap::new();
                let mut usual = 0;
                for count in counts.iter().filter(|count| count.group == row.group.id) {
                    if count.hour >= query.since {
                        *recent.entry(count.hour).or_default() += count.count;
                    } else if count.hour >= query.usual_since {
                        usual += count.count;
                    }
                }
                let worst = recent.into_values().max()?;
                (worst >= u64::from(query.threshold)
                    && worst * hours >= usual * u64::from(query.factor))
                .then(|| (row.joined(query.since, &counts), worst))
            })
            .collect();
        found.sort_by_key(|(_, worst)| std::cmp::Reverse(*worst));
        found.truncate(query.limit as usize);
        Ok(found)
    }

    async fn mark_alerted(&self, ids: &[Uuid], at: DateTime<Utc>) -> AppResult<()> {
        let mut rows = self.rows.lock().expect("lock");
        for row in rows.iter_mut().filter(|row| ids.contains(&row.group.id)) {
            row.alerted_at = Some(at);
        }
        Ok(())
    }

    async fn top(&self, since: DateTime<Utc>, limit: u32) -> AppResult<Vec<ErrorGroup>> {
        let mut groups = self.groups(since);
        groups.retain(|group| group.recent > 0 && group.status != ErrorStatus::Ignored);
        groups.sort_by_key(|group| std::cmp::Reverse(group.recent));
        groups.truncate(limit as usize);
        Ok(groups)
    }

    async fn delete_before(&self, cutoff: DateTime<Utc>) -> AppResult<u64> {
        let mut counts = self.counts.lock().expect("lock");
        let mut rows = self.rows.lock().expect("lock");
        let before = rows.len();
        rows.retain(|row| row.group.last_seen_at >= cutoff);
        counts.retain(|count| {
            count.hour >= cutoff && rows.iter().any(|row| row.group.id == count.group)
        });
        Ok((before - rows.len()) as u64)
    }
}

#[derive(Clone)]
struct ServerErrorRow {
    group: ServerErrorGroup,
    fingerprint: [u8; 32],
    hours: HashMap<DateTime<Utc>, u64>,
    samples: Vec<ServerErrorSample>,
}

impl ServerErrorRow {
    fn new(report: &ServerErrorReport) -> Self {
        Self {
            group: ServerErrorGroup {
                id: Uuid::now_v7(),
                status: ErrorStatus::Open,
                source: report.source,
                place: report.place.clone(),
                message: String::new(),
                event: None,
                location: String::new(),
                panic: false,
                total: 0,
                recent: 0,
                first_seen_at: report.occurred_at,
                last_seen_at: report.occurred_at,
                status_changed_at: None,
                status_changed_by: None,
            },
            fingerprint: report.fingerprint,
            hours: HashMap::new(),
            samples: Vec::new(),
        }
    }

    fn add(&mut self, report: &ServerErrorReport) {
        let group = &mut self.group;
        if group.status == ErrorStatus::Resolved
            && group
                .status_changed_at
                .is_none_or(|resolved| resolved < report.occurred_at)
        {
            group.status = ErrorStatus::Open;
            group.status_changed_at = Some(report.occurred_at);
            group.status_changed_by = None;
        }
        group.message.clone_from(&report.message);
        group.event.clone_from(&report.event);
        group.location.clone_from(&report.location);
        group.panic |= report.panic;
        group.total += 1;
        group.last_seen_at = group.last_seen_at.max(report.occurred_at);
        *self.hours.entry(hour_of(report.occurred_at)).or_default() += 1;
        self.samples.insert(
            0,
            ServerErrorSample {
                id: Uuid::now_v7(),
                occurred_at: report.occurred_at,
                request_id: report.request_id,
                message: report.message.clone(),
                location: report.location.clone(),
                context: report.context.clone(),
                backtrace: report.backtrace.clone(),
            },
        );
        self.samples.truncate(MAX_SERVER_SAMPLES);
    }

    fn joined(&self, since: DateTime<Utc>) -> ServerErrorGroup {
        ServerErrorGroup {
            recent: self
                .hours
                .iter()
                .filter(|(hour, _)| **hour >= since)
                .map(|(_, count)| *count)
                .sum(),
            ..self.group.clone()
        }
    }

    fn matches(&self, filter: &ServerErrorFilter) -> bool {
        let group = &self.group;
        filter.status.is_none_or(|status| group.status == status)
            && filter.source.is_none_or(|source| group.source == source)
            && filter.request_id.is_none_or(|id| {
                self.samples
                    .iter()
                    .any(|sample| sample.request_id == Some(id))
            })
            && filter.search.as_deref().is_none_or(|search| {
                let search = search.to_lowercase();
                [
                    Some(&group.message),
                    group.event.as_ref(),
                    group.place.as_ref(),
                    Some(&group.location),
                ]
                .into_iter()
                .flatten()
                .any(|text| text.to_lowercase().contains(&search))
            })
    }
}

#[derive(Default)]
pub struct InMemoryServerErrors(Mutex<Vec<ServerErrorRow>>);

#[async_trait]
impl ServerErrorRepository for InMemoryServerErrors {
    async fn record(&self, reports: &[ServerErrorReport], max_groups: u32) -> AppResult<bool> {
        let mut rows = self.0.lock().expect("lock");
        let Some(first) = reports.first() else {
            return Ok(true);
        };
        let found = rows
            .iter()
            .position(|row| row.fingerprint == first.fingerprint);
        let index = match found {
            Some(index) => index,
            None if rows.len() >= max_groups as usize => return Ok(false),
            None => {
                rows.push(ServerErrorRow::new(first));
                rows.len() - 1
            }
        };
        for report in reports {
            rows[index].add(report);
        }
        Ok(true)
    }

    async fn list(
        &self,
        filter: &ServerErrorFilter,
        page: &PageRequest,
        recent_since: DateTime<Utc>,
    ) -> AppResult<Page<ServerErrorGroup>> {
        let rows = self.0.lock().expect("lock");
        let mut groups: Vec<ServerErrorGroup> = rows
            .iter()
            .filter(|row| row.matches(filter))
            .map(|row| row.joined(recent_since))
            .filter(|row| {
                page.after
                    .is_none_or(|after| (row.last_seen_at, row.id) < (after.created_at, after.id))
            })
            .collect();
        groups.sort_by_key(|row| std::cmp::Reverse((row.last_seen_at, row.id)));
        Ok(Page::from_rows(groups, page))
    }

    async fn totals(&self, since: DateTime<Utc>) -> AppResult<ServerErrorTotals> {
        let rows = self.0.lock().expect("lock");
        let groups: Vec<_> = rows.iter().map(|row| row.joined(since)).collect();
        let count = |keep: &dyn Fn(&ServerErrorGroup) -> bool| {
            groups.iter().filter(|group| keep(group)).count() as u64
        };
        Ok(ServerErrorTotals {
            errors: groups.iter().map(|group| group.recent).sum(),
            new_groups: count(&|group| group.first_seen_at >= since),
            by_status: ErrorStatus::ALL.map(|status| count(&|group| group.status == status)),
        })
    }

    async fn get(
        &self,
        id: Uuid,
        recent_since: DateTime<Utc>,
    ) -> AppResult<Option<ServerErrorGroup>> {
        let rows = self.0.lock().expect("lock");
        Ok(rows
            .iter()
            .find(|row| row.group.id == id)
            .map(|row| row.joined(recent_since)))
    }

    async fn days(&self, id: Uuid, since: DateTime<Utc>) -> AppResult<Vec<(NaiveDate, u64)>> {
        let rows = self.0.lock().expect("lock");
        let mut days = std::collections::BTreeMap::new();
        for (hour, count) in rows
            .iter()
            .filter(|row| row.group.id == id)
            .flat_map(|row| &row.hours)
            .filter(|(hour, _)| **hour >= since)
        {
            *days.entry(hour.date_naive()).or_default() += *count;
        }
        Ok(days.into_iter().collect())
    }

    async fn samples(&self, id: Uuid) -> AppResult<Vec<ServerErrorSample>> {
        let rows = self.0.lock().expect("lock");
        Ok(rows
            .iter()
            .find(|row| row.group.id == id)
            .map(|row| row.samples.clone())
            .unwrap_or_default())
    }

    async fn set_status(
        &self,
        id: Uuid,
        status: ErrorStatus,
        at: DateTime<Utc>,
        by: &str,
    ) -> AppResult<bool> {
        let mut rows = self.0.lock().expect("lock");
        let Some(row) = rows.iter_mut().find(|row| row.group.id == id) else {
            return Ok(false);
        };
        row.group.status = status;
        row.group.status_changed_at = Some(at);
        row.group.status_changed_by = Some(by.to_owned());
        Ok(true)
    }

    async fn delete(&self, id: Uuid) -> AppResult<bool> {
        let mut rows = self.0.lock().expect("lock");
        let before = rows.len();
        rows.retain(|row| row.group.id != id);
        Ok(rows.len() < before)
    }

    async fn delete_before(&self, cutoff: DateTime<Utc>) -> AppResult<u64> {
        let mut rows = self.0.lock().expect("lock");
        let before = rows.len();
        rows.retain(|row| row.group.last_seen_at >= cutoff);
        for row in rows.iter_mut() {
            row.hours.retain(|hour, _| *hour >= cutoff);
        }
        Ok((before - rows.len()) as u64)
    }
}

#[derive(Default)]
pub struct InMemoryOutgoingCalls {
    rows: Mutex<CallBatch>,
    away: std::sync::atomic::AtomicBool,
}

impl InMemoryOutgoingCalls {
    /// Whether saving fails from now on.
    pub fn go_away(&self, away: bool) {
        self.away.store(away, std::sync::atomic::Ordering::Relaxed);
    }
}

#[async_trait]
impl OutgoingCallRepository for InMemoryOutgoingCalls {
    async fn save(&self, batch: &CallBatch) -> AppResult<()> {
        if self.away.load(std::sync::atomic::Ordering::Relaxed) {
            return Err(AppError::internal("the database is away"));
        }
        let mut rows = self.rows.lock().expect("lock");
        for (key, tally) in &batch.tallies {
            rows.tallies.entry(*key).or_default().add(*tally);
        }
        rows.calls.extend(batch.calls.iter().cloned());
        Ok(())
    }

    async fn list(&self, filter: &CallFilter, page: &PageRequest) -> AppResult<Page<OutgoingCall>> {
        let rows = self.rows.lock().expect("lock");
        let has = |text: &Option<String>, search: &str| {
            text.as_deref()
                .is_some_and(|text| text.to_lowercase().contains(search))
        };
        let mut calls: Vec<OutgoingCall> = rows
            .calls
            .iter()
            .filter(|call| {
                filter
                    .provider
                    .is_none_or(|provider| call.operation.provider() == provider)
                    && (!filter.failed_only || call.error.is_some())
                    && filter
                        .request_id
                        .is_none_or(|id| call.request_id == Some(id))
                    && filter.search.as_deref().is_none_or(|search| {
                        let search = search.to_lowercase();
                        has(&call.error, &search) || has(&call.place, &search)
                    })
                    && page.after.is_none_or(|after| {
                        (call.started_at, call.id) < (after.created_at, after.id)
                    })
            })
            .cloned()
            .collect();
        calls.sort_by_key(|call| std::cmp::Reverse((call.started_at, call.id)));
        Ok(Page::from_rows(calls, page))
    }

    async fn stats(&self, since: DateTime<Utc>) -> AppResult<Vec<CallStats>> {
        let rows = self.rows.lock().expect("lock");
        let mut stats = std::collections::BTreeMap::new();
        for ((hour, operation), tally) in &rows.tallies {
            if *hour >= since {
                stats
                    .entry(*operation)
                    .or_insert_with(crate::outgoing_calls::CallTally::default)
                    .add(*tally);
            }
        }
        Ok(stats
            .into_iter()
            .map(|(operation, tally)| CallStats { operation, tally })
            .collect())
    }

    async fn delete_before(&self, cutoff: DateTime<Utc>) -> AppResult<u64> {
        let mut rows = self.rows.lock().expect("lock");
        let before = rows.calls.len();
        rows.calls.retain(|call| call.started_at >= cutoff);
        rows.tallies.retain(|(hour, _), _| *hour >= cutoff);
        Ok((before - rows.calls.len()) as u64)
    }
}

/// One install on one day, with the platform and version it ran last.
struct ActiveInstall {
    day: NaiveDate,
    install: [u8; 32],
    platform: Platform,
    app_version: String,
}

#[derive(Default)]
pub struct InMemoryAppAnalytics {
    counts: Mutex<std::collections::BTreeMap<(NaiveDate, Platform, EventKey), u64>>,
    installs: Mutex<Vec<ActiveInstall>>,
}

impl InMemoryAppAnalytics {
    fn counted(
        &self,
        kind: EventKind,
        since: NaiveDate,
        platform: Option<Platform>,
    ) -> Vec<EventCount> {
        let mut found = std::collections::BTreeMap::<EventKey, u64>::new();
        for ((day, on, key), count) in self.counts.lock().expect("lock").iter() {
            if *day >= since
                && platform.is_none_or(|platform| platform == *on)
                && EventKind::of(&key.name) == kind
            {
                *found.entry(key.clone()).or_default() += count;
            }
        }
        let mut found: Vec<_> = found
            .into_iter()
            .map(|(key, count)| EventCount { key, count })
            .collect();
        found.sort_by_key(|row| std::cmp::Reverse(row.count));
        found
    }
}

#[async_trait]
impl AppAnalyticsRepository for InMemoryAppAnalytics {
    async fn record(&self, batch: &EventBatch, day: NaiveDate, max_names: u32) -> AppResult<()> {
        let mut counts = self.counts.lock().expect("lock");
        let full = counts.keys().filter(|(on, ..)| *on == day).count() >= max_names as usize;
        for (key, count) in &batch.counts {
            let row = (day, batch.platform, key.clone());
            if !full || counts.contains_key(&row) {
                *counts.entry(row).or_default() += u64::from(*count);
            }
        }
        if let Some(install) = batch.install {
            let mut installs = self.installs.lock().expect("lock");
            installs.retain(|row| (row.day, row.install) != (day, install));
            installs.push(ActiveInstall {
                day,
                install,
                platform: batch.platform,
                app_version: batch.app_version.clone(),
            });
        }
        Ok(())
    }

    async fn active(&self, since: NaiveDate, platform: Option<Platform>) -> AppResult<u64> {
        let installs = self.installs.lock().expect("lock");
        let found: std::collections::HashSet<_> = installs
            .iter()
            .filter(|row| row.day >= since && platform.is_none_or(|on| on == row.platform))
            .map(|row| row.install)
            .collect();
        Ok(found.len() as u64)
    }

    async fn active_per_day(
        &self,
        since: NaiveDate,
        platform: Option<Platform>,
    ) -> AppResult<Vec<(NaiveDate, u64)>> {
        let mut days = std::collections::BTreeMap::new();
        for row in self.installs.lock().expect("lock").iter() {
            if row.day >= since && platform.is_none_or(|on| on == row.platform) {
                *days.entry(row.day).or_default() += 1;
            }
        }
        Ok(days.into_iter().collect())
    }

    async fn versions(
        &self,
        since: NaiveDate,
        platform: Option<Platform>,
    ) -> AppResult<Vec<VersionCount>> {
        let installs = self.installs.lock().expect("lock");
        let mut latest = std::collections::HashMap::new();
        // Rows are in the order they arrived, so the last one wins.
        for row in installs.iter() {
            if row.day >= since && platform.is_none_or(|on| on == row.platform) {
                latest.insert(row.install, (row.platform, row.app_version.clone()));
            }
        }
        let mut versions = std::collections::BTreeMap::<_, u64>::new();
        for key in latest.into_values() {
            *versions.entry(key).or_default() += 1;
        }
        let mut versions: Vec<_> = versions
            .into_iter()
            .map(|((platform, app_version), installs)| VersionCount {
                platform,
                app_version,
                installs,
            })
            .collect();
        versions.sort_by_key(|row| std::cmp::Reverse(row.installs));
        Ok(versions)
    }

    async fn total(
        &self,
        kind: EventKind,
        since: NaiveDate,
        platform: Option<Platform>,
    ) -> AppResult<u64> {
        let found = self.counted(kind, since, platform);
        Ok(found.iter().map(|row| row.count).sum())
    }

    async fn top(
        &self,
        kind: EventKind,
        since: NaiveDate,
        platform: Option<Platform>,
        limit: u32,
    ) -> AppResult<Vec<EventCount>> {
        let mut found = self.counted(kind, since, platform);
        found.truncate(limit as usize);
        Ok(found)
    }

    async fn delete_before(&self, day: NaiveDate) -> AppResult<u64> {
        let mut counts = self.counts.lock().expect("lock");
        let mut installs = self.installs.lock().expect("lock");
        let before = counts.len() + installs.len();
        counts.retain(|(on, ..), _| *on >= day);
        installs.retain(|row| row.day >= day);
        Ok((before - counts.len() - installs.len()) as u64)
    }
}

#[derive(Default)]
pub struct InMemoryWebAnalytics {
    counts: Mutex<WebCounts>,
    away: std::sync::atomic::AtomicBool,
}

impl InMemoryWebAnalytics {
    /// Whether saving fails from now on.
    pub fn go_away(&self, away: bool) {
        self.away.store(away, std::sync::atomic::Ordering::Relaxed);
    }

    /// Every row as `kind name count`.
    #[must_use]
    pub fn rows(&self) -> Vec<String> {
        let rows = self.counts.lock().expect("lock");
        rows.0
            .iter()
            .map(|((_, kind, name), count)| format!("{} {name} {count}", kind.as_str()))
            .collect()
    }
}

#[async_trait]
impl WebAnalyticsRepository for InMemoryWebAnalytics {
    async fn save(&self, counts: &WebCounts, max_names: u32) -> AppResult<()> {
        if self.away.load(std::sync::atomic::Ordering::Relaxed) {
            return Err(AppError::internal("the database is away"));
        }
        let mut rows = self.counts.lock().expect("lock");
        for (key, count) in &counts.0 {
            let names = rows.0.keys().filter(|row| (row.0, row.1) == (key.0, key.1));
            if names.count() < max_names as usize || rows.0.contains_key(key) {
                *rows.0.entry(key.clone()).or_default() += count;
            }
        }
        Ok(())
    }

    async fn per_day(&self, kind: WebKind, since: NaiveDate) -> AppResult<Vec<(NaiveDate, u64)>> {
        let mut days = std::collections::BTreeMap::new();
        for ((day, of, _), count) in &self.counts.lock().expect("lock").0 {
            if *of == kind && *day >= since {
                *days.entry(*day).or_default() += count;
            }
        }
        Ok(days.into_iter().collect())
    }

    async fn top(
        &self,
        kind: WebKind,
        since: NaiveDate,
        limit: u32,
    ) -> AppResult<Vec<(String, u64)>> {
        let mut names = std::collections::BTreeMap::<String, u64>::new();
        for ((day, of, name), count) in &self.counts.lock().expect("lock").0 {
            if *of == kind && *day >= since {
                *names.entry(name.clone()).or_default() += count;
            }
        }
        let mut names: Vec<_> = names.into_iter().collect();
        names.sort_by_key(|(_, count)| std::cmp::Reverse(*count));
        names.truncate(limit as usize);
        Ok(names)
    }

    async fn delete_before(&self, day: NaiveDate) -> AppResult<u64> {
        let mut rows = self.counts.lock().expect("lock");
        let before = rows.0.len();
        rows.0.retain(|(on, ..), _| *on >= day);
        Ok((before - rows.0.len()) as u64)
    }
}

pub struct InMemoryLoginAnalytics {
    users: Arc<InMemoryUsers>,
    rows: Mutex<Vec<Attempt>>,
}

impl InMemoryLoginAnalytics {
    /// Every row, oldest first.
    #[must_use]
    pub fn all(&self) -> Vec<Attempt> {
        self.rows.lock().expect("lock").clone()
    }

    fn since(&self, audience: LoginAudience, since: DateTime<Utc>) -> Vec<Attempt> {
        let mut rows = self.all();
        rows.retain(|row| row.audience == audience && row.at >= since);
        rows
    }
}

#[async_trait]
impl LoginAnalyticsRepository for InMemoryLoginAnalytics {
    async fn insert(&self, attempt: &Attempt, email: Option<&Email>) -> AppResult<()> {
        let users = self.users.0.lock().expect("lock");
        let user_id = users
            .iter()
            .find(|user| email.is_some_and(|email| email.as_str() == user.email))
            .filter(|_| attempt.audience == LoginAudience::App)
            .map(|user| user.id);
        self.rows.lock().expect("lock").push(Attempt {
            user_id,
            ..attempt.clone()
        });
        Ok(())
    }

    async fn list(&self, filter: &AttemptFilter, page: &PageRequest) -> AppResult<Page<Attempt>> {
        let mut rows = self.all();
        rows.retain(|row| {
            row.audience == filter.audience
                && filter.result.shows(row.outcome)
                && (filter.email_hash.is_none() || row.email_hash == filter.email_hash)
                && (filter.ip.is_none() || row.ip == filter.ip)
                && page
                    .after
                    .is_none_or(|after| (row.at, row.id) < (after.created_at, after.id))
        });
        rows.sort_by_key(|row| std::cmp::Reverse((row.at, row.id)));
        Ok(Page::from_rows(rows, page))
    }

    async fn sign_ins_per_day(
        &self,
        audience: LoginAudience,
        since: DateTime<Utc>,
    ) -> AppResult<Vec<(NaiveDate, u64)>> {
        let mut days = std::collections::BTreeMap::new();
        for row in self.since(audience, since) {
            if row.outcome.is_success() {
                *days.entry(row.at.date_naive()).or_default() += 1;
            }
        }
        Ok(days.into_iter().collect())
    }

    async fn tallies(
        &self,
        audience: LoginAudience,
        since: DateTime<Utc>,
    ) -> AppResult<Vec<AttemptTally>> {
        let mut tallies = Vec::<AttemptTally>::new();
        for row in self.since(audience, since) {
            let key = (row.method, row.outcome, row.device);
            match tallies
                .iter_mut()
                .find(|tally| (tally.method, tally.outcome, tally.device) == key)
            {
                Some(tally) => tally.count += 1,
                None => tallies.push(AttemptTally {
                    method: row.method,
                    outcome: row.outcome,
                    device: row.device,
                    count: 1,
                }),
            }
        }
        Ok(tallies)
    }

    async fn failing_addresses(
        &self,
        audience: LoginAudience,
        since: DateTime<Utc>,
        limit: u32,
    ) -> AppResult<Vec<(String, u64)>> {
        let mut addresses = std::collections::BTreeMap::<String, u64>::new();
        for row in self.since(audience, since) {
            if let (true, Some(ip)) = (row.outcome.is_failure(), row.ip) {
                *addresses.entry(ip).or_default() += 1;
            }
        }
        let mut addresses: Vec<_> = addresses.into_iter().collect();
        addresses.sort_by_key(|(_, count)| std::cmp::Reverse(*count));
        addresses.truncate(limit as usize);
        Ok(addresses)
    }

    async fn funnel(&self, since: DateTime<Utc>) -> AppResult<Funnel> {
        let mut rows = self.since(LoginAudience::App, since);
        rows.retain(|row| {
            row.method != LoginMethod::Password
                && (row.user_id.is_none() || row.outcome == Outcome::AccountCreated)
        });
        let people = |counts: &dyn Fn(Outcome) -> bool| {
            rows.iter()
                .filter(|row| counts(row.outcome))
                .filter_map(|row| row.email_hash)
                .collect::<std::collections::HashSet<_>>()
                .len() as u64
        };
        Ok(Funnel {
            started: people(&|_| true),
            entered: people(&|outcome| outcome != Outcome::CodeSent),
            created: people(&|outcome| outcome == Outcome::AccountCreated),
        })
    }

    async fn delete_app_email(&self, fingerprint: &[u8; 32]) -> AppResult<()> {
        self.rows.lock().expect("lock").retain(|row| {
            row.audience != LoginAudience::App || row.email_hash != Some(*fingerprint)
        });
        Ok(())
    }

    async fn delete_before(&self, cutoff: DateTime<Utc>) -> AppResult<u64> {
        let mut rows = self.rows.lock().expect("lock");
        let before = rows.len();
        rows.retain(|row| row.at >= cutoff);
        Ok((before - rows.len()) as u64)
    }
}

#[derive(Default)]
pub struct InMemoryUsedCaptchas(Mutex<HashMap<Uuid, DateTime<Utc>>>);

#[async_trait]
impl UsedCaptchas for InMemoryUsedCaptchas {
    async fn use_once(
        &self,
        id: Uuid,
        expires_at: DateTime<Utc>,
        now: DateTime<Utc>,
    ) -> AppResult<bool> {
        let mut used = self.0.lock().expect("lock");
        used.retain(|_, expires_at| *expires_at >= now);
        Ok(used.insert(id, expires_at).is_none())
    }
}

#[derive(Default)]
pub struct InMemoryRateLimits {
    rows: Mutex<CallCounts>,
    away: std::sync::atomic::AtomicBool,
}

impl InMemoryRateLimits {
    /// Whether saving fails from now on.
    pub fn go_away(&self, away: bool) {
        self.away.store(away, std::sync::atomic::Ordering::Relaxed);
    }
}

#[async_trait]
impl RateLimitRepository for InMemoryRateLimits {
    async fn save(&self, counts: &CallCounts) -> AppResult<()> {
        if self.away.load(std::sync::atomic::Ordering::Relaxed) {
            return Err(AppError::internal("the database is away"));
        }
        self.rows.lock().expect("lock").merge(counts.clone());
        Ok(())
    }

    async fn days(&self, since: DateTime<Utc>) -> AppResult<Vec<(NaiveDate, CallTally)>> {
        let rows = self.rows.lock().expect("lock");
        let mut days = std::collections::BTreeMap::<NaiveDate, CallTally>::new();
        for (hour, tally) in rows.traffic.range(since..) {
            days.entry(hour.date_naive()).or_default().add(*tally);
        }
        Ok(days.into_iter().collect())
    }

    async fn top_callers(
        &self,
        kind: CallerKind,
        since: DateTime<Utc>,
        limit: u32,
    ) -> AppResult<Vec<(Caller, CallTally)>> {
        let rows = self.rows.lock().expect("lock");
        let mut sums = std::collections::BTreeMap::<Caller, CallTally>::new();
        for ((hour, caller), tally) in &rows.callers {
            if *hour >= since && caller.kind == kind {
                sums.entry(caller.clone()).or_default().add(*tally);
            }
        }
        let mut top: Vec<_> = sums.into_iter().collect();
        top.sort_by_key(|(_, tally)| std::cmp::Reverse(tally.calls));
        top.truncate(limit as usize);
        Ok(top)
    }

    async fn blocked(
        &self,
        kind: Option<CallerKind>,
        page: &PageRequest,
    ) -> AppResult<Page<BlockedCall>> {
        let rows = self.rows.lock().expect("lock");
        let mut found: Vec<BlockedCall> = (1_u128..)
            .zip(&rows.blocked)
            .map(|(number, ((_, caller, route), blocked))| BlockedCall {
                id: Uuid::from_u128(number),
                caller: caller.clone(),
                route: route.clone(),
                times: blocked.times,
                last_at: blocked.last_at,
            })
            .filter(|row| kind.is_none_or(|kind| row.caller.kind == kind))
            .filter(|row| {
                page.after
                    .is_none_or(|after| (row.last_at, row.id) < (after.created_at, after.id))
            })
            .collect();
        found.sort_by_key(|row| std::cmp::Reverse((row.last_at, row.id)));
        Ok(Page::from_rows(found, page))
    }

    async fn forget(&self, caller: &Caller) -> AppResult<()> {
        let mut rows = self.rows.lock().expect("lock");
        rows.callers.retain(|(_, other), _| other != caller);
        rows.blocked.retain(|(_, other, _), _| other != caller);
        Ok(())
    }

    async fn delete_before(&self, cutoff: DateTime<Utc>) -> AppResult<u64> {
        let mut rows = self.rows.lock().expect("lock");
        let count =
            |rows: &CallCounts| rows.traffic.len() + rows.callers.len() + rows.blocked.len();
        let before = count(&rows);
        rows.traffic.retain(|hour, _| *hour >= cutoff);
        rows.callers.retain(|(hour, _), _| *hour >= cutoff);
        rows.blocked.retain(|(hour, _, _), _| *hour >= cutoff);
        Ok((before - count(&rows)) as u64)
    }
}

/// A healthy server with made-up numbers.
pub struct InMemorySystem {
    health: Mutex<(DatabaseHealth, QueueHealth)>,
    services: Mutex<Vec<CheckedService>>,
    backups: Mutex<BackupHealth>,
}

impl Default for InMemorySystem {
    fn default() -> Self {
        let table = |name: &str, rows, bytes| TableSize {
            name: name.to_owned(),
            rows,
            bytes,
        };
        let database = DatabaseHealth {
            version: "17.2".to_owned(),
            migration: 20_260_101_000_036,
            size_bytes: 48_600_000,
            answer_ms: 1,
            pool: PoolHealth {
                in_use: 2,
                open: 5,
                max: 10,
            },
            connections: 12,
            max_connections: 100,
            tables: vec![
                table("audit_logs", 51_200, 21_400_000),
                table("app_users", 12_480, 9_800_000),
                table("jobs", 4_100, 2_300_000),
            ],
        };
        let service = |name, text: &str| CheckedService {
            name,
            state: ServiceState::Working(text.to_owned()),
            took_ms: 120,
        };
        Self {
            health: Mutex::new((database, QueueHealth::default())),
            backups: Mutex::default(),
            services: Mutex::new(vec![
                service("Email", "smtp.example.com accepts the sign-in."),
                service("Firebase", "Signs in to the project kmp-uat."),
                service("File storage", "The folder on this server can be used."),
            ]),
        }
    }
}

impl InMemorySystem {
    pub fn change(&self, change: impl FnOnce(&mut DatabaseHealth, &mut QueueHealth)) {
        let mut health = self.health.lock().expect("lock");
        let (database, queue) = &mut *health;
        change(database, queue);
    }

    pub fn set_backups(&self, backups: BackupHealth) {
        *self.backups.lock().expect("lock") = backups;
    }

    pub fn set_service(&self, name: &str, state: ServiceState) {
        let mut services = self.services.lock().expect("lock");
        let service = services.iter_mut().find(|service| service.name == name);
        service.expect("a known service").state = state;
    }
}

#[async_trait]
impl SystemHealthRepository for InMemorySystem {
    async fn database(&self) -> AppResult<DatabaseHealth> {
        Ok(self.health.lock().expect("lock").0.clone())
    }

    async fn queue(&self, _now: DateTime<Utc>) -> AppResult<QueueHealth> {
        Ok(self.health.lock().expect("lock").1)
    }

    async fn backups(&self) -> AppResult<BackupHealth> {
        Ok(*self.backups.lock().expect("lock"))
    }
}

#[async_trait]
impl ServiceChecks for InMemorySystem {
    async fn results(&self) -> CheckedServices {
        CheckedServices {
            checked_at: DateTime::UNIX_EPOCH,
            services: self.services.lock().expect("lock").clone(),
        }
    }
}

/// The `backups` table, and the copies.
#[derive(Default)]
pub struct InMemoryBackups {
    rows: Mutex<Vec<Backup>>,
    copies: Mutex<std::collections::BTreeSet<String>>,
    failure: Mutex<Option<String>>,
}

impl InMemoryBackups {
    /// Why the next backups fail; `None`: they work again.
    pub fn fail(&self, reason: Option<&str>) {
        *self.failure.lock().expect("lock") = reason.map(str::to_owned);
    }

    #[must_use]
    pub fn has(&self, key: &str) -> bool {
        self.copies.lock().expect("lock").contains(key)
    }

    #[must_use]
    pub fn all(&self) -> Vec<Backup> {
        self.rows.lock().expect("lock").clone()
    }

    /// Of every copy.
    #[must_use]
    pub fn content(&self) -> Vec<u8> {
        b"PGDMP a made-up copy of the database ".repeat(20)
    }
}

#[async_trait]
impl BackupRepository for InMemoryBackups {
    async fn insert(&self, backup: &Backup) -> AppResult<()> {
        self.rows.lock().expect("lock").push(backup.clone());
        Ok(())
    }

    async fn set_state(&self, id: Uuid, state: &BackupState) -> AppResult<()> {
        let mut rows = self.rows.lock().expect("lock");
        for row in rows.iter_mut().filter(|row| row.id == id) {
            row.state = state.clone();
        }
        Ok(())
    }

    async fn find(&self, id: Uuid) -> AppResult<Option<Backup>> {
        Ok(self.all().into_iter().find(|row| row.id == id))
    }

    async fn list(&self, page: &PageRequest) -> AppResult<Page<Backup>> {
        let mut rows = self.all();
        rows.retain(|row| {
            page.after
                .is_none_or(|after| (row.started_at, row.id) < (after.created_at, after.id))
        });
        rows.sort_by_key(|row| std::cmp::Reverse((row.started_at, row.id)));
        Ok(Page::from_rows(rows, page))
    }

    async fn fail_unfinished(
        &self,
        before: DateTime<Utc>,
        now: DateTime<Utc>,
        reason: &str,
    ) -> AppResult<()> {
        let mut rows = self.rows.lock().expect("lock");
        for row in rows.iter_mut() {
            if row.state == BackupState::Running && row.started_at < before {
                row.state = BackupState::Failed {
                    finished_at: now,
                    reason: reason.to_owned(),
                };
            }
        }
        Ok(())
    }

    async fn expired(&self, before: DateTime<Utc>) -> AppResult<Vec<Backup>> {
        let mut rows = self.all();
        let newest = rows
            .iter()
            .filter(|row| matches!(row.state, BackupState::Done { .. }))
            .max_by_key(|row| (row.started_at, row.id))
            .map(|row| row.id);
        rows.retain(|row| {
            row.state != BackupState::Running && row.started_at < before && Some(row.id) != newest
        });
        Ok(rows)
    }

    async fn delete(&self, id: Uuid) -> AppResult<()> {
        self.rows.lock().expect("lock").retain(|row| row.id != id);
        Ok(())
    }
}

#[async_trait]
impl BackupStore for InMemoryBackups {
    fn is_local(&self) -> bool {
        true
    }

    async fn create(&self, key: &str) -> Result<u64, String> {
        if let Some(reason) = self.failure.lock().expect("lock").clone() {
            return Err(reason);
        }
        self.copies.lock().expect("lock").insert(key.to_owned());
        Ok(self.content().len() as u64)
    }

    async fn read(&self, key: &str, start: u64, length: u64) -> AppResult<Vec<u8>> {
        if !self.has(key) {
            return Err(AppError::NotFound);
        }
        let number = |value| usize::try_from(value).expect("small");
        let part = number(start)..number(start + length);
        Ok(self.content()[part].to_vec())
    }

    async fn delete(&self, key: &str) -> AppResult<()> {
        self.copies.lock().expect("lock").remove(key);
        Ok(())
    }
}
