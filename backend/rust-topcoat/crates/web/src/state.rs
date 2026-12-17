//! Application state: one instance per process, shared by every request.

use std::sync::Arc;

use app_core::{
    clock::{Clock, SystemClock},
    config::{AppEnv, Config, SiteConfig},
    error::AppResult,
};
use app_domain::{
    access::RolesService,
    admins::AdminsService,
    app_analytics::AppAnalyticsService,
    app_errors::AppErrorsService,
    app_status::AppStatusService,
    audit::AuditService,
    auth::{
        AuthDeps, AuthService, EmailCodeService, PasswordResetService, ProfileService,
        RegistrationService, TwoFactorRepository, TwoFactorService,
    },
    backups::BackupsService,
    banners::BannersService,
    captcha::{Captcha, SumCaptcha},
    devices::DevicesService,
    emails::EmailService,
    faqs::FaqsService,
    features::FeatureSwitchService,
    feedback::FeedbackService,
    files::{FilesService, UrlSigner},
    jobs::JobsService,
    landing::LandingService,
    legal::LegalService,
    login_analytics::LoginAnalyticsService,
    media::MediaService,
    notices::NoticesService,
    outgoing_calls::{CallRecorder, OutgoingCallsService},
    pages::PagesService,
    push::{PushSender, PushService, PushTemplateService},
    rate_limits::RateLimitsService,
    registry::{feature_catalog, job_catalog, permission_catalog, settings_catalog},
    server_errors::ServerErrorsService,
    settings::SettingsService,
    system_health::{ServerInfo, SystemHealthService},
    users::{
        UsersService,
        account::{AccountDeps, AccountService},
    },
    web_analytics::WebAnalyticsService,
};
use app_infrastructure::{
    backups::PgDumpBackups,
    db::{self, Pool},
    fcm,
    id_tokens::JwksIdTokenVerifier,
    mail,
    password::Argon2Hasher,
    postgres::{
        PgAccountRepository, PgAdminRepository, PgAppAnalyticsRepository, PgAppCodeRepository,
        PgAppErrorRepository, PgAppStatusRepository, PgAppTokenRepository, PgAuditRepository,
        PgBackupRepository, PgBannerRepository, PgDeviceRepository, PgEmailTemplateRepository,
        PgFaqRepository, PgFeatureRepository, PgFeedbackRepository, PgFileRepository,
        PgJobRepository, PgLandingRepository, PgLegalRepository, PgLoginAnalyticsRepository,
        PgMediaRepository, PgMediaUsage, PgNoticeRepository, PgOneTimeTokenRepository,
        PgOutgoingCallRepository, PgPageRepository, PgPushRepository, PgPushTemplateRepository,
        PgRateLimitRepository, PgRoleRepository, PgServerErrorRepository, PgSessionRepository,
        PgSettingsRepository, PgSignInHistoryRepository, PgSystemHealthRepository,
        PgTwoFactorRepository, PgUsedCaptchas, PgUserRepository, PgWebAnalyticsRepository,
    },
    secrets::OsSecrets,
    service_checks::{LiveServiceChecks, NamedCheck},
    storage::ObjectFileStorage,
};
use async_trait::async_trait;
use topcoat::context::{Cx, context};

use crate::landing_cache::{LandingCache, LandingSources};

/// Reports whether the app's dependencies (the database) are reachable.
#[async_trait]
pub trait HealthCheck: Send + Sync {
    async fn is_healthy(&self) -> bool;
}

#[async_trait]
impl HealthCheck for Pool {
    async fn is_healthy(&self) -> bool {
        db::ping(self).await
    }
}

pub struct AppState {
    pub env: AppEnv,
    pub site: SiteConfig,
    pub auth: Arc<AuthService>,
    pub email_codes: Arc<EmailCodeService>,
    pub password_reset: Arc<PasswordResetService>,
    pub registration: Arc<RegistrationService>,
    pub profile: Arc<ProfileService>,
    pub two_factor: Arc<TwoFactorService>,
    pub admins: Arc<AdminsService>,
    pub roles: Arc<RolesService>,
    pub users: Arc<UsersService>,
    /// App users signing in to the KMP app (`/api/v1/auth/*`).
    pub accounts: Arc<AccountService>,
    pub devices: Arc<DevicesService>,
    pub audit: Arc<AuditService>,
    /// Every email the server sends, and its admin-editable text.
    pub emails: Arc<EmailService>,
    pub app_status: Arc<AppStatusService>,
    pub settings: Arc<SettingsService>,
    pub features: Arc<FeatureSwitchService>,
    pub pages: Arc<PagesService>,
    pub legal: Arc<LegalService>,
    pub faqs: Arc<FaqsService>,
    pub landing: Arc<LandingService>,
    /// `/` from memory ([`crate::landing_cache`]).
    pub landing_cache: Arc<LandingCache>,
    pub notices: Arc<NoticesService>,
    pub banners: Arc<BannersService>,
    pub media: Arc<MediaService>,
    pub push: Arc<PushService>,
    pub push_templates: Arc<PushTemplateService>,
    pub feedback: Arc<FeedbackService>,
    pub app_analytics: Arc<AppAnalyticsService>,
    pub web_analytics: Arc<WebAnalyticsService>,
    pub login_analytics: Arc<LoginAnalyticsService>,
    pub captcha: Arc<dyn Captcha>,
    pub app_errors: Arc<AppErrorsService>,
    pub server_errors: Arc<ServerErrorsService>,
    pub outgoing_calls: Arc<OutgoingCallsService>,
    pub rate_limits: Arc<RateLimitsService>,
    pub system_health: Arc<SystemHealthService>,
    pub backups: Arc<BackupsService>,
    pub files: Arc<FilesService>,
    pub jobs: Arc<JobsService>,
    pub health: Arc<dyn HealthCheck>,
}

/// The services that do not belong to accounts.
pub struct Features {
    pub users: Arc<UsersService>,
    pub accounts: Arc<AccountService>,
    pub devices: Arc<DevicesService>,
    pub app_status: Arc<AppStatusService>,
    pub settings: Arc<SettingsService>,
    /// Shared with the account service (`users.sign_up`).
    pub features: Arc<FeatureSwitchService>,
    pub pages: Arc<PagesService>,
    pub legal: Arc<LegalService>,
    pub faqs: Arc<FaqsService>,
    pub landing: Arc<LandingService>,
    pub notices: Arc<NoticesService>,
    pub banners: Arc<BannersService>,
    pub media: Arc<MediaService>,
    pub push: Arc<PushService>,
    pub push_templates: Arc<PushTemplateService>,
    pub feedback: Arc<FeedbackService>,
    pub app_analytics: Arc<AppAnalyticsService>,
    pub web_analytics: Arc<WebAnalyticsService>,
    pub login_analytics: Arc<LoginAnalyticsService>,
    pub captcha: Arc<dyn Captcha>,
    pub app_errors: Arc<AppErrorsService>,
    pub server_errors: Arc<ServerErrorsService>,
    pub outgoing_calls: Arc<OutgoingCallsService>,
    pub rate_limits: Arc<RateLimitsService>,
    pub system_health: Arc<SystemHealthService>,
    pub backups: Arc<BackupsService>,
    pub files: Arc<FilesService>,
    pub jobs: Arc<JobsService>,
    /// Account data with no service of its own outside accounts.
    pub two_factor: Arc<dyn TwoFactorRepository>,
    pub health: Arc<dyn HealthCheck>,
}

/// The services of the content modules (pages, legal, FAQs, notices,
/// banners, media): each one a PostgreSQL repository, the audit log, the
/// clock and the languages; the media library also stores files.
struct ContentServices {
    pages: Arc<PagesService>,
    legal: Arc<LegalService>,
    faqs: Arc<FaqsService>,
    landing: Arc<LandingService>,
    notices: Arc<NoticesService>,
    banners: Arc<BannersService>,
    media: Arc<MediaService>,
}

impl ContentServices {
    fn postgres(
        pool: &Pool,
        audit: &Arc<AuditService>,
        clock: &Arc<dyn Clock>,
        site: &SiteConfig,
        files: &Arc<FilesService>,
    ) -> Self {
        let locales = &site.locales;
        Self {
            landing: Arc::new(LandingService::new(
                Arc::new(PgLandingRepository::new(pool.clone())),
                audit.clone(),
                clock.clone(),
                locales.clone(),
                site.app_name.clone(),
            )),
            media: Arc::new(MediaService::new(
                Arc::new(PgMediaRepository::new(pool.clone())),
                Arc::new(PgMediaUsage::new(
                    pool.clone(),
                    locales.default_locale().as_str(),
                )),
                files.clone(),
                audit.clone(),
                clock.clone(),
            )),
            pages: Arc::new(PagesService::new(
                Arc::new(PgPageRepository::new(pool.clone())),
                audit.clone(),
                clock.clone(),
                locales.clone(),
            )),
            legal: Arc::new(LegalService::new(
                Arc::new(PgLegalRepository::new(pool.clone())),
                audit.clone(),
                clock.clone(),
                locales.clone(),
            )),
            faqs: Arc::new(FaqsService::new(
                Arc::new(PgFaqRepository::new(pool.clone())),
                audit.clone(),
                clock.clone(),
                locales.clone(),
            )),
            notices: Arc::new(NoticesService::new(
                Arc::new(PgNoticeRepository::new(pool.clone())),
                audit.clone(),
                clock.clone(),
                locales.clone(),
            )),
            banners: Arc::new(BannersService::new(
                Arc::new(PgBannerRepository::new(pool.clone())),
                audit.clone(),
                clock.clone(),
                locales.clone(),
            )),
        }
    }
}

impl AppState {
    /// Builds every account service from one set of dependencies.
    pub fn new(env: AppEnv, deps: AuthDeps, features: Features) -> AppResult<Self> {
        let landing_cache = Arc::new(LandingCache::new(LandingSources {
            landing: features.landing.clone(),
            faqs: features.faqs.clone(),
            app_status: features.app_status.clone(),
            settings: features.settings.clone(),
        }));
        Ok(Self {
            landing_cache,
            env,
            site: deps.site.clone(),
            audit: deps.audit.clone(),
            emails: deps.emails.clone(),
            auth: Arc::new(AuthService::new(deps.clone())?),
            email_codes: Arc::new(EmailCodeService::new(deps.clone())),
            password_reset: Arc::new(PasswordResetService::new(deps.clone())),
            registration: Arc::new(RegistrationService::new(deps.clone())),
            profile: Arc::new(ProfileService::new(deps.clone())),
            two_factor: Arc::new(TwoFactorService::new(deps.clone(), features.two_factor)),
            roles: Arc::new(RolesService::new(
                deps.roles.clone(),
                deps.audit.clone(),
                Arc::new(permission_catalog()),
                deps.clock.clone(),
            )),
            admins: Arc::new(AdminsService::new(deps)),
            users: features.users,
            accounts: features.accounts,
            devices: features.devices,
            app_status: features.app_status,
            settings: features.settings,
            features: features.features,
            pages: features.pages,
            legal: features.legal,
            faqs: features.faqs,
            landing: features.landing,
            notices: features.notices,
            banners: features.banners,
            media: features.media,
            push: features.push,
            push_templates: features.push_templates,
            feedback: features.feedback,
            app_analytics: features.app_analytics,
            web_analytics: features.web_analytics,
            login_analytics: features.login_analytics,
            captcha: features.captcha,
            app_errors: features.app_errors,
            server_errors: features.server_errors,
            outgoing_calls: features.outgoing_calls,
            rate_limits: features.rate_limits,
            system_health: features.system_health,
            backups: features.backups,
            files: features.files,
            jobs: features.jobs,
            health: features.health,
        })
    }

    /// Wires the PostgreSQL, Argon2, SMTP and OS-random adapters into the domain.
    pub fn postgres(config: &Config, pool: &Pool) -> AppResult<Self> {
        let clock: Arc<dyn Clock> = Arc::new(SystemClock);
        // Shared by everything that calls another service.
        let calls = Arc::new(CallRecorder::default());
        let audit = Arc::new(AuditService::new(
            Arc::new(PgAuditRepository::new(pool.clone())),
            clock.clone(),
        ));
        let mailer = mail::mailer(&config.mail, config.env, &calls)?;
        let push_sender = fcm::sender(config.env, config.fcm_credentials_file.as_deref(), &calls)?;
        let storage = Arc::new(ObjectFileStorage::from_config(
            &config.files.storage,
            &calls,
        )?);
        let checks: Vec<NamedCheck> = vec![
            ("Email", mailer.clone()),
            ("Firebase", push_sender.clone()),
            ("File storage", storage.clone()),
        ];
        let emails = Arc::new(EmailService::new(
            Arc::new(PgEmailTemplateRepository::new(pool.clone())),
            mailer,
            audit.clone(),
            clock.clone(),
            config.site.clone(),
        ));
        let deps = AuthDeps {
            admins: Arc::new(PgAdminRepository::new(pool.clone())),
            roles: Arc::new(PgRoleRepository::new(pool.clone())),
            sessions: Arc::new(PgSessionRepository::new(pool.clone())),
            tokens: Arc::new(PgOneTimeTokenRepository::new(pool.clone())),
            hasher: Arc::new(Argon2Hasher),
            emails: emails.clone(),
            secrets: Arc::new(OsSecrets),
            audit: audit.clone(),
            clock: clock.clone(),
            site: config.site.clone(),
        };
        let switches = Arc::new(FeatureSwitchService::new(
            Arc::new(PgFeatureRepository::new(pool.clone())),
            audit.clone(),
            Arc::new(feature_catalog()),
            clock.clone(),
        ));
        let files = Arc::new(FilesService::new(
            storage.clone(),
            Arc::new(PgFileRepository::new(pool.clone())),
            UrlSigner::new(config.files.signing_key.expose().as_bytes()),
            clock.clone(),
        ));
        let content = ContentServices::postgres(pool, &audit, &clock, &config.site, &files);
        let jobs = Arc::new(JobsService::new(
            Arc::new(PgJobRepository::new(pool.clone())),
            audit.clone(),
            Arc::new(job_catalog()),
            clock.clone(),
        ));
        let (push, push_templates) =
            push_services(config, pool, push_sender, &jobs, &audit, &clock);
        let settings = Arc::new(SettingsService::new(
            Arc::new(PgSettingsRepository::new(pool.clone())),
            audit.clone(),
            Arc::new(settings_catalog()),
            clock.clone(),
            config.site.locales.clone(),
        ));
        let features = Features {
            users: Arc::new(UsersService::new(
                Arc::new(PgUserRepository::new(pool.clone())),
                audit.clone(),
            )),
            accounts: account_service(config, pool, &deps, &switches, &calls)?,
            devices: devices_service(pool, &audit, &clock),
            app_status: app_status_service(pool, &audit, &clock),
            app_analytics: app_analytics_service(pool, &settings, &clock),
            web_analytics: web_analytics_service(pool, &settings, &clock),
            login_analytics: login_analytics_service(pool, &settings, &clock),
            captcha: captcha(config, pool, &clock),
            app_errors: app_errors_service(config, pool, &settings, &emails, &audit, &clock),
            server_errors: server_errors_service(pool, &settings, &audit, &clock),
            outgoing_calls: outgoing_calls_service(pool, &calls, &settings, &clock),
            rate_limits: rate_limits_service(pool, &settings, &clock),
            system_health: system_health_service(pool, checks, &clock),
            backups: backups_service(config, pool, &storage, &jobs, &settings, &audit, &clock)?,
            settings,
            features: switches,
            pages: content.pages,
            legal: content.legal,
            faqs: content.faqs,
            landing: content.landing,
            notices: content.notices,
            banners: content.banners,
            media: content.media,
            push,
            push_templates,
            feedback: feedback_service(pool, &files, &audit, &clock),
            files,
            jobs,
            two_factor: Arc::new(PgTwoFactorRepository::new(pool.clone())),
            health: Arc::new(pool.clone()),
        };
        Self::new(config.env, deps, features)
    }
}

/// The application state from a request context.
#[must_use]
pub fn state(cx: &Cx) -> &AppState {
    context::<AppState>(cx)
}

/// App users; shares the mailer, hasher and audit log with the admins.
fn account_service(
    config: &Config,
    pool: &Pool,
    deps: &AuthDeps,
    switches: &Arc<FeatureSwitchService>,
    calls: &Arc<CallRecorder>,
) -> AppResult<Arc<AccountService>> {
    Ok(Arc::new(AccountService::new(AccountDeps {
        accounts: Arc::new(PgAccountRepository::new(pool.clone())),
        tokens: Arc::new(PgAppTokenRepository::new(pool.clone())),
        codes: Arc::new(PgAppCodeRepository::new(pool.clone())),
        sign_ins: Arc::new(PgSignInHistoryRepository::new(pool.clone())),
        audit: deps.audit.clone(),
        hasher: deps.hasher.clone(),
        emails: deps.emails.clone(),
        secrets: deps.secrets.clone(),
        id_tokens: Arc::new(JwksIdTokenVerifier::new(&config.sign_in, calls.clone())?),
        features: switches.clone(),
        clock: deps.clock.clone(),
        site: config.site.clone(),
    })?))
}

fn app_analytics_service(
    pool: &Pool,
    settings: &Arc<SettingsService>,
    clock: &Arc<dyn Clock>,
) -> Arc<AppAnalyticsService> {
    Arc::new(AppAnalyticsService::new(
        Arc::new(PgAppAnalyticsRepository::new(pool.clone())),
        settings.clone(),
        clock.clone(),
    ))
}

fn web_analytics_service(
    pool: &Pool,
    settings: &Arc<SettingsService>,
    clock: &Arc<dyn Clock>,
) -> Arc<WebAnalyticsService> {
    Arc::new(WebAnalyticsService::new(
        Arc::new(PgWebAnalyticsRepository::new(pool.clone())),
        settings.clone(),
        clock.clone(),
    ))
}

fn outgoing_calls_service(
    pool: &Pool,
    calls: &Arc<CallRecorder>,
    settings: &Arc<SettingsService>,
    clock: &Arc<dyn Clock>,
) -> Arc<OutgoingCallsService> {
    Arc::new(OutgoingCallsService::new(
        calls.clone(),
        Arc::new(PgOutgoingCallRepository::new(pool.clone())),
        settings.clone(),
        clock.clone(),
    ))
}

fn devices_service(
    pool: &Pool,
    audit: &Arc<AuditService>,
    clock: &Arc<dyn Clock>,
) -> Arc<DevicesService> {
    Arc::new(DevicesService::new(
        Arc::new(PgDeviceRepository::new(pool.clone())),
        audit.clone(),
        clock.clone(),
    ))
}

fn app_status_service(
    pool: &Pool,
    audit: &Arc<AuditService>,
    clock: &Arc<dyn Clock>,
) -> Arc<AppStatusService> {
    Arc::new(AppStatusService::new(
        Arc::new(PgAppStatusRepository::new(pool.clone())),
        audit.clone(),
        clock.clone(),
    ))
}

fn backups_service(
    config: &Config,
    pool: &Pool,
    storage: &ObjectFileStorage,
    jobs: &Arc<JobsService>,
    settings: &Arc<SettingsService>,
    audit: &Arc<AuditService>,
    clock: &Arc<dyn Clock>,
) -> AppResult<Arc<BackupsService>> {
    let store = PgDumpBackups::new(storage.clone(), &config.pg_dump, &config.database_url)?;
    Ok(Arc::new(BackupsService::new(
        Arc::new(PgBackupRepository::new(pool.clone())),
        Arc::new(store),
        jobs.clone(),
        settings.clone(),
        audit.clone(),
        clock.clone(),
    )))
}

fn system_health_service(
    pool: &Pool,
    checks: Vec<NamedCheck>,
    clock: &Arc<dyn Clock>,
) -> Arc<SystemHealthService> {
    let server = ServerInfo {
        version: env!("CARGO_PKG_VERSION"),
        commit: option_env!("APP_COMMIT").filter(|commit| !commit.is_empty()),
        started_at: clock.now(),
    };
    Arc::new(SystemHealthService::new(
        server,
        Arc::new(PgSystemHealthRepository::new(pool.clone())),
        Arc::new(LiveServiceChecks::new(checks, clock.clone())),
        clock.clone(),
    ))
}

fn rate_limits_service(
    pool: &Pool,
    settings: &Arc<SettingsService>,
    clock: &Arc<dyn Clock>,
) -> Arc<RateLimitsService> {
    Arc::new(RateLimitsService::new(
        Arc::new(PgRateLimitRepository::new(pool.clone())),
        settings.clone(),
        clock.clone(),
    ))
}

fn login_analytics_service(
    pool: &Pool,
    settings: &Arc<SettingsService>,
    clock: &Arc<dyn Clock>,
) -> Arc<LoginAnalyticsService> {
    Arc::new(LoginAnalyticsService::new(
        Arc::new(PgLoginAnalyticsRepository::new(pool.clone())),
        settings.clone(),
        clock.clone(),
    ))
}

/// The captcha of every public form. Return another [`Captcha`] here to
/// replace the sum.
///
/// Signs with the key of the file links, which every server shares.
fn captcha(config: &Config, pool: &Pool, clock: &Arc<dyn Clock>) -> Arc<dyn Captcha> {
    Arc::new(SumCaptcha::new(
        config.files.signing_key.expose().as_bytes(),
        Arc::new(PgUsedCaptchas::new(pool.clone())),
        clock.clone(),
    ))
}

fn app_errors_service(
    config: &Config,
    pool: &Pool,
    settings: &Arc<SettingsService>,
    emails: &Arc<EmailService>,
    audit: &Arc<AuditService>,
    clock: &Arc<dyn Clock>,
) -> Arc<AppErrorsService> {
    Arc::new(AppErrorsService::new(
        Arc::new(PgAppErrorRepository::new(pool.clone())),
        settings.clone(),
        emails.clone(),
        audit.clone(),
        clock.clone(),
        &config.site.base_url,
    ))
}

fn server_errors_service(
    pool: &Pool,
    settings: &Arc<SettingsService>,
    audit: &Arc<AuditService>,
    clock: &Arc<dyn Clock>,
) -> Arc<ServerErrorsService> {
    Arc::new(ServerErrorsService::new(
        Arc::new(PgServerErrorRepository::new(pool.clone())),
        settings.clone(),
        audit.clone(),
        clock.clone(),
    ))
}

fn feedback_service(
    pool: &Pool,
    files: &Arc<FilesService>,
    audit: &Arc<AuditService>,
    clock: &Arc<dyn Clock>,
) -> Arc<FeedbackService> {
    Arc::new(FeedbackService::new(
        Arc::new(PgFeedbackRepository::new(pool.clone())),
        files.clone(),
        audit.clone(),
        clock.clone(),
    ))
}

/// Pushes (FCM, or the log in UAT without credentials) and their templates.
fn push_services(
    config: &Config,
    pool: &Pool,
    sender: Arc<dyn PushSender>,
    jobs: &Arc<JobsService>,
    audit: &Arc<AuditService>,
    clock: &Arc<dyn Clock>,
) -> (Arc<PushService>, Arc<PushTemplateService>) {
    let push = Arc::new(PushService::new(
        Arc::new(PgPushRepository::new(pool.clone())),
        sender,
        jobs.clone(),
        audit.clone(),
        clock.clone(),
        config.site.locales.clone(),
        &config.site.base_url,
    ));
    let templates = Arc::new(PushTemplateService::new(
        Arc::new(PgPushTemplateRepository::new(pool.clone())),
        audit.clone(),
        clock.clone(),
        config.site.locales.clone(),
    ));
    (push, templates)
}
