//! Two-step sign-in with an authenticator app (TOTP), plus single-use
//! recovery codes for a lost phone.
//!
//! - **Set-up** (profile page): [`TwoFactorService::begin_setup`] stores a
//!   pending secret and returns it as a QR-code URI; the first right code
//!   ([`TwoFactorService::confirm_setup`]) turns it on and returns 10
//!   recovery codes, shown once.
//! - **Sign-in**: after a correct password or email code, an admin with two-step
//!   sign-in gets no session yet. [`TwoFactorService::start_second_step`]
//!   issues a short-lived token (kept in a cookie by the web layer), and
//!   [`TwoFactorService::finish_second_step`] trades it plus a code for the
//!   admin. Five wrong codes end the attempt.

use std::sync::Arc;

use app_core::error::{AppError, AppResult};
use chrono::Duration;
use uuid::Uuid;

use super::{
    deps::AuthDeps,
    emails,
    model::{Admin, OneTimeToken, TokenPurpose, TwoFactor},
    profile::verify_password,
    repository::TwoFactorRepository,
    totp,
};
use crate::{audit::AuditAction, shared::sha256};

/// How long the code step may take after the password.
pub const SECOND_STEP_MINUTES: i64 = 10;
const MAX_ATTEMPTS: u32 = 5;
pub const RECOVERY_CODES: usize = 10;
const WRONG_CODE: &str = "That code is not right. Use the newest code from your app.";

/// What the profile page shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TwoFactorStatus {
    Off,
    On { recovery_codes_left: u64 },
}

/// What an authenticator app needs: the URI for the QR code, and the secret
/// in groups of four for typing it in.
#[derive(Clone, PartialEq, Eq)]
pub struct TwoFactorSetup {
    pub uri: String,
    pub secret: String,
}

impl std::fmt::Debug for TwoFactorSetup {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("TwoFactorSetup(<redacted>)")
    }
}

pub struct TwoFactorService {
    deps: AuthDeps,
    repository: Arc<dyn TwoFactorRepository>,
}

impl TwoFactorService {
    pub fn new(deps: AuthDeps, repository: Arc<dyn TwoFactorRepository>) -> Self {
        Self { deps, repository }
    }

    pub async fn status(&self, admin: &Admin) -> AppResult<TwoFactorStatus> {
        Ok(match self.enabled(admin.id).await? {
            Some(_) => TwoFactorStatus::On {
                recovery_codes_left: self.repository.recovery_codes_left(admin.id).await?,
            },
            None => TwoFactorStatus::Off,
        })
    }

    /// Whether signing in as `admin` needs a code after the password.
    pub async fn is_required(&self, admin: &Admin) -> AppResult<bool> {
        Ok(self.enabled(admin.id).await?.is_some())
    }

    /// A new secret, waiting for its first code. Starting again replaces it.
    pub async fn begin_setup(&self, admin: &Admin) -> AppResult<TwoFactorSetup> {
        if self.is_required(admin).await? {
            return Err(AppError::Conflict("Two-step sign-in is already on.".into()));
        }
        let random = self.deps.secrets.url_token();
        let secret = sha256(&["totp", &random])[..totp::SECRET_BYTES].to_vec();
        self.repository
            .save_pending(&TwoFactor {
                admin_id: admin.id,
                secret: secret.clone(),
                enabled_at: None,
                last_used_step: None,
                created_at: self.deps.clock.now(),
            })
            .await?;
        Ok(self.setup_for(admin, &secret))
    }

    /// The pending set-up, to show it again after a wrong code.
    pub async fn pending_setup(&self, admin: &Admin) -> AppResult<Option<TwoFactorSetup>> {
        Ok(self
            .repository
            .find(admin.id)
            .await?
            .filter(|found| found.enabled_at.is_none())
            .map(|found| self.setup_for(admin, &found.secret)))
    }

    /// Turns two-step sign-in on with the first right code. Returns the
    /// recovery codes, which are shown once and stored only as hashes.
    pub async fn confirm_setup(&self, admin: &Admin, code: &str) -> AppResult<Vec<String>> {
        let pending = self
            .repository
            .find(admin.id)
            .await?
            .filter(|found| found.enabled_at.is_none())
            .ok_or_else(|| AppError::Conflict("Start the set-up again.".into()))?;
        let now = self.deps.clock.now();
        let step = totp::matching_step(&pending.secret, code, now, None)
            .ok_or_else(|| AppError::field("code", WRONG_CODE))?;
        if !self.repository.enable(admin.id, now, step).await? {
            return Err(AppError::Conflict("Start the set-up again.".into()));
        }
        let codes = self.new_recovery_codes(admin).await?;
        self.deps
            .audit
            .record(&admin.actor(), AuditAction::TwoFactorEnabled, None)
            .await?;
        self.deps
            .emails
            .send(&emails::TWO_FACTOR_ON, admin.email.as_str(), "", &[])
            .await?;
        Ok(codes)
    }

    /// New recovery codes; the old ones stop working.
    pub async fn regenerate_recovery_codes(
        &self,
        admin: &Admin,
        password: &str,
    ) -> AppResult<Vec<String>> {
        verify_password(&self.deps, admin, password).await?;
        if !self.is_required(admin).await? {
            return Err(AppError::Conflict("Two-step sign-in is off.".into()));
        }
        let codes = self.new_recovery_codes(admin).await?;
        self.deps
            .audit
            .record(&admin.actor(), AuditAction::RecoveryCodesRegenerated, None)
            .await?;
        Ok(codes)
    }

    /// Turns two-step sign-in off. Needs the password and a code (or a
    /// recovery code), so a stolen session alone cannot do it.
    pub async fn disable(&self, admin: &Admin, password: &str, code: &str) -> AppResult<()> {
        verify_password(&self.deps, admin, password).await?;
        let Some(two_factor) = self.enabled(admin.id).await? else {
            return Err(AppError::Conflict("Two-step sign-in is off.".into()));
        };
        if !self.accept_code(&two_factor, code).await? {
            return Err(AppError::field("code", WRONG_CODE));
        }
        self.repository.delete(admin.id).await?;
        self.deps
            .audit
            .record(&admin.actor(), AuditAction::TwoFactorDisabled, None)
            .await?;
        self.deps
            .emails
            .send(&emails::TWO_FACTOR_OFF, admin.email.as_str(), "", &[])
            .await
    }

    /// After a correct password: a token for the code step. The caller keeps
    /// it in an `HttpOnly` cookie; only its hash is stored.
    pub async fn start_second_step(&self, admin: &Admin) -> AppResult<String> {
        let token = self.deps.secrets.url_token();
        self.deps
            .tokens
            .revoke_all(admin.id, TokenPurpose::SecondStep)
            .await?;
        self.deps
            .tokens
            .insert(&OneTimeToken {
                id: Uuid::now_v7(),
                admin_id: admin.id,
                purpose: TokenPurpose::SecondStep,
                hash: step_hash(&token),
                expires_at: self.deps.clock.now() + Duration::minutes(SECOND_STEP_MINUTES),
                failed_attempts: 0,
            })
            .await?;
        Ok(token)
    }

    /// Whether `token` is a live second step (the code page shows only then).
    pub async fn second_step_is_open(&self, token: &str) -> AppResult<bool> {
        let now = self.deps.clock.now();
        Ok(self
            .deps
            .tokens
            .find_active_by_hash(TokenPurpose::SecondStep, &step_hash(token), now)
            .await?
            .is_some_and(|found| found.failed_attempts < MAX_ATTEMPTS))
    }

    /// The code step. `Unauthorized` when the step expired or was used up
    /// (start again with the password); a field error for a wrong code.
    pub async fn finish_second_step(&self, token: &str, code: &str) -> AppResult<Admin> {
        let now = self.deps.clock.now();
        let (pending, admin) = self
            .pending_step(token)
            .await?
            .ok_or(AppError::Unauthorized)?;
        let two_factor = self
            .enabled(admin.id)
            .await?
            .ok_or(AppError::Unauthorized)?;

        if !self.accept_code(&two_factor, code).await? {
            self.deps.tokens.record_failed_attempt(pending.id).await?;
            if pending.failed_attempts + 1 >= MAX_ATTEMPTS {
                return Err(AppError::Unauthorized);
            }
            return Err(AppError::field("code", WRONG_CODE));
        }
        if !self.deps.tokens.consume(pending.id, now).await? {
            return Err(AppError::Unauthorized);
        }
        Ok(admin)
    }

    /// Who `token` is a live second step of.
    pub async fn second_step_admin(&self, token: &str) -> AppResult<Option<Admin>> {
        let pending = self.pending_step(token).await?;
        Ok(pending.map(|(_, admin)| admin))
    }

    async fn pending_step(&self, token: &str) -> AppResult<Option<(OneTimeToken, Admin)>> {
        let now = self.deps.clock.now();
        let Some(pending) = self
            .deps
            .tokens
            .find_active_by_hash(TokenPurpose::SecondStep, &step_hash(token), now)
            .await?
            .filter(|found| found.failed_attempts < MAX_ATTEMPTS)
        else {
            return Ok(None);
        };
        let admin = self.deps.admins.find(pending.admin_id).await?;
        Ok(admin.filter(Admin::is_active).map(|admin| (pending, admin)))
    }

    async fn enabled(&self, admin_id: Uuid) -> AppResult<Option<TwoFactor>> {
        Ok(self
            .repository
            .find(admin_id)
            .await?
            .filter(|found| found.enabled_at.is_some()))
    }

    /// An authenticator code (each works once) or an unused recovery code.
    async fn accept_code(&self, two_factor: &TwoFactor, code: &str) -> AppResult<bool> {
        let now = self.deps.clock.now();
        if let Some(step) =
            totp::matching_step(&two_factor.secret, code, now, two_factor.last_used_step)
        {
            return self.repository.use_step(two_factor.admin_id, step).await;
        }
        let hash = recovery_hash(two_factor.admin_id, code);
        if !self
            .repository
            .use_recovery_code(two_factor.admin_id, &hash, now)
            .await?
        {
            return Ok(false);
        }
        if let Some(admin) = self.deps.admins.find(two_factor.admin_id).await? {
            self.deps
                .audit
                .record(&admin.actor(), AuditAction::RecoveryCodeUsed, None)
                .await?;
        }
        Ok(true)
    }

    async fn new_recovery_codes(&self, admin: &Admin) -> AppResult<Vec<String>> {
        let codes: Vec<String> = (0..RECOVERY_CODES)
            .map(|_| {
                let digits = self.deps.secrets.numeric_code(10);
                format!("{}-{}", &digits[..5], &digits[5..])
            })
            .collect();
        let hashes: Vec<[u8; 32]> = codes
            .iter()
            .map(|code| recovery_hash(admin.id, code))
            .collect();
        self.repository
            .replace_recovery_codes(admin.id, &hashes)
            .await?;
        Ok(codes)
    }

    fn setup_for(&self, admin: &Admin, secret: &[u8]) -> TwoFactorSetup {
        let encoded = totp::base32_encode(secret);
        let grouped = encoded
            .as_bytes()
            .chunks(4)
            .map(|chunk| String::from_utf8_lossy(chunk).into_owned())
            .collect::<Vec<_>>()
            .join(" ");
        TwoFactorSetup {
            uri: totp::otpauth_uri(&self.deps.site.app_name, admin.email.as_str(), secret),
            secret: grouped,
        }
    }
}

fn step_hash(token: &str) -> [u8; 32] {
    sha256(&[TokenPurpose::SecondStep.as_str(), token])
}

/// Digits only, so `12345-67890`, `1234567890` and `12345 67890` all match.
fn recovery_hash(admin_id: Uuid, code: &str) -> [u8; 32] {
    let digits: String = code.chars().filter(char::is_ascii_digit).collect();
    sha256(&["recovery", &admin_id.to_string(), &digits])
}

#[cfg(test)]
mod tests {
    use app_core::clock::Clock;

    use super::*;
    use crate::{
        auth::AdminStatus,
        testing::{InMemory, TEST_PASSWORD},
    };

    async fn setup() -> (InMemory, TwoFactorService, Admin) {
        let fakes = InMemory::new();
        let admin = fakes
            .add_admin("owner@example.com", AdminStatus::Active)
            .await;
        let service = fakes.two_factor_service();
        (fakes, service, admin)
    }

    fn secret_of(setup: &TwoFactorSetup) -> Vec<u8> {
        let base32: String = setup.secret.split_whitespace().collect();
        decode(&base32)
    }

    fn decode(base32: &str) -> Vec<u8> {
        let alphabet = "ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";
        let (mut buffer, mut bits, mut out) = (0_u32, 0_u32, Vec::new());
        for c in base32.chars() {
            buffer = (buffer << 5) | u32::try_from(alphabet.find(c).unwrap()).unwrap();
            bits += 5;
            if bits >= 8 {
                bits -= 8;
                out.push(u8::try_from((buffer >> bits) & 0xff).unwrap());
            }
        }
        out
    }

    fn code_now(fakes: &InMemory, secret: &[u8]) -> String {
        totp::code_at_step(secret, totp::step_at(fakes.clock.now()))
    }

    async fn turn_on(
        fakes: &InMemory,
        service: &TwoFactorService,
        admin: &Admin,
    ) -> (Vec<u8>, Vec<String>) {
        let setup = service.begin_setup(admin).await.unwrap();
        let secret = secret_of(&setup);
        let codes = service
            .confirm_setup(admin, &code_now(fakes, &secret))
            .await
            .unwrap();
        (secret, codes)
    }

    fn is_field(error: &AppError, field: &str) -> bool {
        matches!(error, AppError::Validation(fields) if fields.contains_key(field))
    }

    #[tokio::test]
    async fn set_up_needs_the_first_code_and_returns_recovery_codes() {
        let (fakes, service, admin) = setup().await;

        let started = service.begin_setup(&admin).await.unwrap();
        let wrong = service.confirm_setup(&admin, "000000").await.unwrap_err();
        let still_off = service.status(&admin).await.unwrap();
        let again = service.pending_setup(&admin).await.unwrap();
        let codes = service
            .confirm_setup(&admin, &code_now(&fakes, &secret_of(&started)))
            .await
            .unwrap();

        assert!(started.uri.starts_with("otpauth://totp/"));
        assert!(
            started.uri.contains("owner%40example.com")
                || started.uri.contains("owner@example.com")
        );
        assert!(is_field(&wrong, "code"));
        assert_eq!(still_off, TwoFactorStatus::Off);
        assert_eq!(again, Some(started));
        assert_eq!(codes.len(), RECOVERY_CODES);
        assert!(
            codes
                .iter()
                .all(|code| code.len() == 11 && code.as_bytes()[5] == b'-')
        );
        assert_eq!(
            service.status(&admin).await.unwrap(),
            TwoFactorStatus::On {
                recovery_codes_left: 10
            }
        );
        assert!(service.is_required(&admin).await.unwrap());
        assert!(service.begin_setup(&admin).await.is_err(), "already on");
        assert!(
            fakes
                .mailer
                .sent()
                .iter()
                .any(|email| email.subject.contains("two-step sign-in is on"))
        );
    }

    #[tokio::test]
    async fn the_second_step_takes_a_code_once() {
        let (fakes, service, admin) = setup().await;
        let (secret, _) = turn_on(&fakes, &service, &admin).await;
        fakes.clock.advance(Duration::seconds(totp::STEP_SECONDS));

        let token = service.start_second_step(&admin).await.unwrap();
        let whose = service.second_step_admin(&token).await.unwrap();
        assert_eq!(whose.map(|admin| admin.id), Some(admin.id));
        assert_eq!(
            service.second_step_admin("not a token").await.unwrap(),
            None
        );
        let wrong = service
            .finish_second_step(&token, "000000")
            .await
            .unwrap_err();
        let code = code_now(&fakes, &secret);
        let signed_in = service.finish_second_step(&token, &code).await.unwrap();
        let reused_token = service.finish_second_step(&token, &code).await.unwrap_err();
        let fresh = service.start_second_step(&admin).await.unwrap();
        let replayed_code = service.finish_second_step(&fresh, &code).await.unwrap_err();

        assert!(is_field(&wrong, "code"));
        assert_eq!(signed_in.id, admin.id);
        assert!(matches!(reused_token, AppError::Unauthorized));
        assert!(is_field(&replayed_code, "code"), "a code works once");
        assert!(!service.second_step_is_open("not a token").await.unwrap());
    }

    #[tokio::test]
    async fn five_wrong_codes_or_ten_minutes_end_the_second_step() {
        let (fakes, service, admin) = setup().await;
        let (secret, _) = turn_on(&fakes, &service, &admin).await;
        fakes.clock.advance(Duration::seconds(totp::STEP_SECONDS));

        let token = service.start_second_step(&admin).await.unwrap();
        for _ in 0..4 {
            assert!(is_field(
                &service
                    .finish_second_step(&token, "000000")
                    .await
                    .unwrap_err(),
                "code"
            ));
        }
        let last = service
            .finish_second_step(&token, "000000")
            .await
            .unwrap_err();
        let after = service
            .finish_second_step(&token, &code_now(&fakes, &secret))
            .await
            .unwrap_err();
        let late = service.start_second_step(&admin).await.unwrap();
        fakes.clock.advance(Duration::minutes(SECOND_STEP_MINUTES));
        let expired = service
            .finish_second_step(&late, &code_now(&fakes, &secret))
            .await
            .unwrap_err();

        assert!(matches!(last, AppError::Unauthorized));
        assert!(matches!(after, AppError::Unauthorized));
        assert!(matches!(expired, AppError::Unauthorized));
    }

    #[tokio::test]
    async fn recovery_codes_work_once_each() {
        let (fakes, service, admin) = setup().await;
        let (_, codes) = turn_on(&fakes, &service, &admin).await;

        let first = service.start_second_step(&admin).await.unwrap();
        service
            .finish_second_step(&first, &codes[0].replace('-', " "))
            .await
            .unwrap();
        let second = service.start_second_step(&admin).await.unwrap();
        let reused = service
            .finish_second_step(&second, &codes[0])
            .await
            .unwrap_err();

        assert!(is_field(&reused, "code"));
        assert_eq!(
            service.status(&admin).await.unwrap(),
            TwoFactorStatus::On {
                recovery_codes_left: 9
            }
        );
        let new_codes = service
            .regenerate_recovery_codes(&admin, TEST_PASSWORD)
            .await
            .unwrap();
        assert!(
            service
                .finish_second_step(&second, &codes[1])
                .await
                .is_err(),
            "old codes stop"
        );
        service
            .finish_second_step(&second, &new_codes[1])
            .await
            .unwrap();
    }

    #[tokio::test]
    async fn turning_it_off_needs_the_password_and_a_code() {
        let (fakes, service, admin) = setup().await;
        let (secret, _) = turn_on(&fakes, &service, &admin).await;
        fakes.clock.advance(Duration::seconds(totp::STEP_SECONDS));
        let code = code_now(&fakes, &secret);

        let wrong_password = service.disable(&admin, "nope", &code).await.unwrap_err();
        let wrong_code = service
            .disable(&admin, TEST_PASSWORD, "000000")
            .await
            .unwrap_err();
        service.disable(&admin, TEST_PASSWORD, &code).await.unwrap();

        assert!(is_field(&wrong_password, "current_password"));
        assert!(is_field(&wrong_code, "code"));
        assert_eq!(service.status(&admin).await.unwrap(), TwoFactorStatus::Off);
        assert!(!service.is_required(&admin).await.unwrap());
    }
}
