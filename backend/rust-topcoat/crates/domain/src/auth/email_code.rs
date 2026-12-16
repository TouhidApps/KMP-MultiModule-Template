use app_core::error::{AppError, AppResult};
use chrono::Duration;
use uuid::Uuid;

use super::{
    deps::AuthDeps,
    emails,
    model::{Admin, OneTimeToken, TokenPurpose},
    throttle::LoginThrottle,
};
use crate::{
    audit::AuditAction,
    shared::{Email, hashes_match, sha256},
};

const CODE_DIGITS: u32 = 6;
pub const CODE_TTL_MINUTES: i64 = 10;
/// Wrong guesses allowed per code. With three codes per fifteen minutes, an
/// attacker gets at most 15 guesses out of a million per window.
const MAX_ATTEMPTS: u32 = 5;

/// Password-less sign-in with a 6-digit code sent by email.
pub struct EmailCodeService {
    deps: AuthDeps,
    /// Limits how many codes one email can receive.
    sends: LoginThrottle,
    /// Limits wrong guesses per email across codes.
    guesses: LoginThrottle,
}

impl EmailCodeService {
    #[must_use]
    pub fn new(deps: AuthDeps) -> Self {
        Self {
            deps,
            sends: LoginThrottle::new(3, Duration::minutes(15)),
            guesses: LoginThrottle::new(10, Duration::minutes(15)),
        }
    }

    /// Emails a code when an active admin has this email. Succeeds either
    /// way, so the response never reveals whether an account exists.
    pub async fn send_code(&self, raw_email: &str) -> AppResult<()> {
        let email = Email::parse(raw_email)?;
        let now = self.deps.clock.now();
        if self.sends.is_locked(email.as_str(), now) {
            return Err(AppError::RateLimited);
        }
        self.sends.record_failure(email.as_str(), now);

        let Some(admin) = self.deps.admins.find_by_email(&email).await? else {
            return Ok(());
        };
        if !admin.is_active() {
            return Ok(());
        }

        let code = self.deps.secrets.numeric_code(CODE_DIGITS);
        self.deps
            .tokens
            .revoke_all(admin.id, TokenPurpose::LoginCode)
            .await?;
        self.deps
            .tokens
            .insert(&OneTimeToken {
                id: Uuid::now_v7(),
                admin_id: admin.id,
                purpose: TokenPurpose::LoginCode,
                hash: code_hash(admin.id, &code),
                expires_at: now + Duration::minutes(CODE_TTL_MINUTES),
                failed_attempts: 0,
            })
            .await?;
        self.deps
            .emails
            .send(
                &emails::LOGIN_CODE,
                email.as_str(),
                "",
                &[("code", &code), ("minutes", &CODE_TTL_MINUTES.to_string())],
            )
            .await
    }

    /// Checks the code. Every failure looks the same to the caller.
    pub async fn verify_code(&self, raw_email: &str, raw_code: &str) -> AppResult<Admin> {
        let email = Email::parse(raw_email)?;
        let code: String = raw_code.chars().filter(char::is_ascii_digit).collect();
        let now = self.deps.clock.now();
        if self.guesses.is_locked(email.as_str(), now) {
            return Err(AppError::RateLimited);
        }

        let admin = self
            .deps
            .admins
            .find_by_email(&email)
            .await?
            .filter(Admin::is_active);
        let token = match &admin {
            Some(admin) => {
                self.deps
                    .tokens
                    .latest_active(admin.id, TokenPurpose::LoginCode, now)
                    .await?
            }
            None => None,
        };
        let (Some(admin), Some(token)) = (admin, token) else {
            self.guesses.record_failure(email.as_str(), now);
            return Err(AppError::Unauthorized);
        };

        let matches = hashes_match(&token.hash, &code_hash(admin.id, &code));
        if token.failed_attempts >= MAX_ATTEMPTS || !matches {
            self.deps.tokens.record_failed_attempt(token.id).await?;
            self.guesses.record_failure(email.as_str(), now);
            return Err(AppError::Unauthorized);
        }
        if !self.deps.tokens.consume(token.id, now).await? {
            return Err(AppError::Unauthorized);
        }

        self.guesses.reset(email.as_str());
        self.deps
            .audit
            .record(&admin.actor(), AuditAction::AdminSignedIn, None)
            .await?;
        Ok(admin)
    }
}

/// Includes the admin id, so a code only works for the account it was sent to.
fn code_hash(admin_id: Uuid, code: &str) -> [u8; 32] {
    sha256(&[
        TokenPurpose::LoginCode.as_str(),
        &admin_id.to_string(),
        code,
    ])
}

#[cfg(test)]
mod tests {
    use chrono::Duration;

    use super::EmailCodeService;
    use crate::{auth::AdminStatus, testing::InMemory};

    async fn setup() -> (InMemory, EmailCodeService) {
        let fakes = InMemory::new();
        fakes
            .add_admin("ada@example.com", AdminStatus::Active)
            .await;
        let service = fakes.email_code_service();
        (fakes, service)
    }

    #[tokio::test]
    async fn sends_a_code_that_signs_in_once() {
        let (fakes, service) = setup().await;

        service.send_code("Ada@Example.com").await.unwrap();
        let code = fakes.mailer.last_code().expect("a code was emailed");

        let admin = service.verify_code("ada@example.com", &code).await.unwrap();
        assert_eq!(admin.email.as_str(), "ada@example.com");
        let reused = service.verify_code("ada@example.com", &code).await;
        assert_eq!(
            reused.unwrap_err().code(),
            "unauthorized",
            "codes work once"
        );
    }

    #[tokio::test]
    async fn accepts_a_code_typed_with_spaces() {
        let (fakes, service) = setup().await;
        service.send_code("ada@example.com").await.unwrap();
        let code = fakes.mailer.last_code().unwrap();
        let spaced = format!("{} {}", &code[..3], &code[3..]);

        assert!(
            service
                .verify_code("ada@example.com", &spaced)
                .await
                .is_ok()
        );
    }

    #[tokio::test]
    async fn unknown_or_pending_emails_get_no_code_but_the_same_answer() {
        let (fakes, service) = setup().await;
        fakes
            .add_admin("new@example.com", AdminStatus::Pending)
            .await;

        service.send_code("ghost@example.com").await.unwrap();
        service.send_code("new@example.com").await.unwrap();

        assert_eq!(fakes.mailer.sent(), []);
    }

    #[tokio::test]
    async fn wrong_and_expired_codes_fail() {
        let (fakes, service) = setup().await;
        service.send_code("ada@example.com").await.unwrap();
        let code = fakes.mailer.last_code().unwrap();

        let wrong = service.verify_code("ada@example.com", "000000").await;
        assert_eq!(wrong.unwrap_err().code(), "unauthorized");

        fakes.clock.advance(Duration::minutes(11));
        let expired = service.verify_code("ada@example.com", &code).await;
        assert_eq!(expired.unwrap_err().code(), "unauthorized");
    }

    #[tokio::test]
    async fn a_code_dies_after_five_wrong_guesses() {
        let (fakes, service) = setup().await;
        service.send_code("ada@example.com").await.unwrap();
        let code = fakes.mailer.last_code().unwrap();

        for _ in 0..5 {
            let _ = service.verify_code("ada@example.com", "000000").await;
        }

        let after = service.verify_code("ada@example.com", &code).await;
        assert!(after.is_err(), "even the right code fails after 5 guesses");
    }

    #[tokio::test]
    async fn a_new_code_replaces_the_old_one_and_sends_are_limited() {
        let (fakes, service) = setup().await;
        service.send_code("ada@example.com").await.unwrap();
        let first = fakes.mailer.last_code().unwrap();
        service.send_code("ada@example.com").await.unwrap();
        service.send_code("ada@example.com").await.unwrap();

        let fourth = service.send_code("ada@example.com").await;
        assert_eq!(fourth.unwrap_err().code(), "too_many_requests");

        let old = service.verify_code("ada@example.com", &first).await;
        assert!(old.is_err(), "only the newest code works");
    }
}
