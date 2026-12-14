//! In-memory repositories and fakes.
//!
//! Used by this crate's unit tests and, through the `testing` feature, by the
//! web crate's HTTP tests, so most tests run without a database.

use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
};

use app_core::{
    clock::{Clock, FixedClock},
    config::SiteConfig,
    error::{AppError, AppResult},
    pagination::{Page, PageRequest},
};
use async_trait::async_trait;
use chrono::{DateTime, Duration, Utc};
use uuid::Uuid;

use crate::{
    admins::AdminsService,
    app_status::{AppStatusRepository, AppStatusService, Maintenance, Platform, ReleasePolicy},
    audit::{AuditEntry, AuditFilter, AuditRepository, AuditService},
    auth::{
        Admin, AdminCredentials, AdminRepository, AdminSession, AdminStatus, AuthDeps, AuthService,
        EmailCodeService, OneTimeToken, OneTimeTokenRepository, PasswordHasher,
        PasswordResetService, RegistrationService, SessionKey, SessionRepository, TokenPurpose,
    },
    shared::{AdminRole, Email, Mailer, OutgoingEmail, SecretGenerator},
    users::{AppUser, UserFilter, UserRepository, UserStats, UserStatus, UsersService},
};

/// The password of every admin made by [`InMemory::add_admin`].
pub const TEST_PASSWORD: &str = "test password 123";

/// A full set of in-memory dependencies sharing one fixed clock.
pub struct InMemory {
    pub clock: Arc<FixedClock>,
    pub admins: Arc<InMemoryAdmins>,
    pub sessions: Arc<InMemorySessions>,
    pub tokens: Arc<InMemoryTokens>,
    pub users: Arc<InMemoryUsers>,
    pub audit: Arc<InMemoryAudit>,
    pub app_status: Arc<InMemoryAppStatus>,
    pub hasher: Arc<PlainTextHasher>,
    pub mailer: Arc<RecordingMailer>,
    pub secrets: Arc<CountingSecrets>,
    pub site: SiteConfig,
}

impl InMemory {
    #[must_use]
    pub fn new() -> Self {
        let start = DateTime::from_timestamp(1_767_225_600, 0).expect("valid timestamp");
        Self {
            clock: Arc::new(FixedClock::at(start)),
            admins: Arc::default(),
            sessions: Arc::default(),
            tokens: Arc::default(),
            users: Arc::default(),
            audit: Arc::default(),
            app_status: Arc::default(),
            hasher: Arc::new(PlainTextHasher),
            mailer: Arc::default(),
            secrets: Arc::default(),
            site: SiteConfig {
                app_name: "Test".into(),
                base_url: "http://localhost:3000".into(),
                registration_enabled: true,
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
            sessions: self.sessions.clone(),
            tokens: self.tokens.clone(),
            hasher: self.hasher.clone(),
            mailer: self.mailer.clone(),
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

    /// Adds an admin with [`TEST_PASSWORD`], one second after the previous one.
    pub async fn add_admin(&self, email: &str, status: AdminStatus) -> Admin {
        let offset = i64::try_from(self.admins.0.lock().expect("lock").len()).expect("small");
        let admin = Admin {
            id: Uuid::now_v7(),
            email: Email::parse(email).expect("valid test email"),
            name: email.split('@').next().unwrap_or(email).to_owned(),
            role: AdminRole::Admin,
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
        self.admins
            .0
            .lock()
            .expect("lock")
            .iter()
            .find(|(admin, _)| &admin.email == email)
            .map(|(admin, _)| admin.clone())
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

#[derive(Debug, Default)]
pub struct InMemoryAdmins(Mutex<Vec<(Admin, String)>>);

#[async_trait]
impl AdminRepository for InMemoryAdmins {
    async fn find(&self, id: Uuid) -> AppResult<Option<Admin>> {
        let admins = self.0.lock().expect("lock");
        Ok(admins
            .iter()
            .find(|(admin, _)| admin.id == id)
            .map(|(admin, _)| admin.clone()))
    }

    async fn find_credentials(&self, email: &Email) -> AppResult<Option<AdminCredentials>> {
        let admins = self.0.lock().expect("lock");
        Ok(admins
            .iter()
            .find(|(admin, _)| &admin.email == email)
            .map(|(admin, hash)| AdminCredentials {
                admin: admin.clone(),
                password_hash: hash.clone(),
            }))
    }

    async fn find_by_email(&self, email: &Email) -> AppResult<Option<Admin>> {
        Ok(self
            .0
            .lock()
            .expect("lock")
            .iter()
            .find(|(admin, _)| &admin.email == email)
            .map(|(admin, _)| admin.clone()))
    }

    async fn count(&self) -> AppResult<u64> {
        Ok(self.0.lock().expect("lock").len() as u64)
    }

    async fn count_with_status(&self, status: AdminStatus) -> AppResult<u64> {
        let admins = self.0.lock().expect("lock");
        Ok(admins
            .iter()
            .filter(|(admin, _)| admin.status == status)
            .count() as u64)
    }

    async fn list(&self, page: &PageRequest) -> AppResult<Page<Admin>> {
        let rows = self
            .0
            .lock()
            .expect("lock")
            .iter()
            .map(|(admin, _)| admin.clone())
            .collect();
        Ok(paginate(rows, page))
    }

    async fn set_status(&self, id: Uuid, status: AdminStatus) -> AppResult<bool> {
        let mut admins = self.0.lock().expect("lock");
        let Some((admin, _)) = admins.iter_mut().find(|(admin, _)| admin.id == id) else {
            return Ok(false);
        };
        admin.status = status;
        Ok(true)
    }

    async fn set_password_hash(&self, id: Uuid, password_hash: &str) -> AppResult<bool> {
        let mut admins = self.0.lock().expect("lock");
        let Some((_, hash)) = admins.iter_mut().find(|(admin, _)| admin.id == id) else {
            return Ok(false);
        };
        password_hash.clone_into(hash);
        Ok(true)
    }

    async fn insert(&self, admin: &Admin, password_hash: &str) -> AppResult<()> {
        let mut admins = self.0.lock().expect("lock");
        if admins
            .iter()
            .any(|(existing, _)| existing.email == admin.email)
        {
            return Err(AppError::Conflict(
                "An admin with this email already exists.".into(),
            ));
        }
        admins.push((admin.clone(), password_hash.to_owned()));
        Ok(())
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
