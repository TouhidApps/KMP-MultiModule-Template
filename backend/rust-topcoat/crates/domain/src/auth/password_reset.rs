use app_core::error::{AppError, AppResult};
use chrono::Duration;
use uuid::Uuid;

use super::{
    deps::AuthDeps,
    emails,
    model::{NewPassword, OneTimeToken, TokenPurpose},
    throttle::LoginThrottle,
};
use crate::{
    audit::AuditAction,
    shared::{Email, sha256},
};

const LINK_TTL_MINUTES: i64 = 30;
const MAX_TOKEN_LEN: usize = 128;

/// "Forgot password": emails a single-use link to choose a new password.
pub struct PasswordResetService {
    deps: AuthDeps,
    requests: LoginThrottle,
}

impl PasswordResetService {
    #[must_use]
    pub fn new(deps: AuthDeps) -> Self {
        Self {
            deps,
            requests: LoginThrottle::new(3, Duration::minutes(15)),
        }
    }

    /// Emails a reset link when an active admin has this email. Succeeds
    /// either way, so the response never reveals whether an account exists.
    pub async fn request_link(&self, raw_email: &str) -> AppResult<()> {
        let email = Email::parse(raw_email)?;
        let now = self.deps.clock.now();
        if self.requests.is_locked(email.as_str(), now) {
            return Err(AppError::RateLimited);
        }
        self.requests.record_failure(email.as_str(), now);

        let Some(admin) = self.deps.admins.find_by_email(&email).await? else {
            return Ok(());
        };
        if !admin.is_active() {
            return Ok(());
        }

        let token = self.deps.secrets.url_token();
        self.deps
            .tokens
            .revoke_all(admin.id, TokenPurpose::PasswordReset)
            .await?;
        self.deps
            .tokens
            .insert(&OneTimeToken {
                id: Uuid::now_v7(),
                admin_id: admin.id,
                purpose: TokenPurpose::PasswordReset,
                hash: link_hash(&token),
                expires_at: now + Duration::minutes(LINK_TTL_MINUTES),
                failed_attempts: 0,
            })
            .await?;
        let link = format!(
            "{}/auth/reset-password?token={token}",
            self.deps.site.base_url
        );
        self.deps
            .emails
            .send(
                &emails::PASSWORD_RESET,
                email.as_str(),
                "",
                &[("link", &link), ("minutes", &LINK_TTL_MINUTES.to_string())],
            )
            .await
    }

    /// Whether the link can still be used: shows the form or an "expired" page.
    pub async fn is_valid(&self, token: &str) -> AppResult<bool> {
        Ok(self.active_token(token).await?.is_some())
    }

    /// Sets the new password, uses up the link and signs the admin out everywhere.
    pub async fn reset(&self, token: &str, password: &NewPassword<'_>) -> AppResult<()> {
        let Some(found) = self.active_token(token).await? else {
            return Err(AppError::NotFound);
        };
        password.validate()?;
        let Some(admin) = self.deps.admins.find(found.admin_id).await? else {
            return Err(AppError::NotFound);
        };
        if !self
            .deps
            .tokens
            .consume(found.id, self.deps.clock.now())
            .await?
        {
            return Err(AppError::NotFound);
        }

        let hash = self.deps.hasher.hash(password.password)?;
        self.deps.admins.set_password_hash(admin.id, &hash).await?;
        self.deps.sessions.delete_for_admin(admin.id).await?;
        self.deps
            .tokens
            .revoke_all(admin.id, TokenPurpose::LoginCode)
            .await?;
        self.deps
            .audit
            .record(&admin.actor(), AuditAction::PasswordReset, None)
            .await?;
        Ok(())
    }

    async fn active_token(&self, token: &str) -> AppResult<Option<OneTimeToken>> {
        if token.is_empty() || token.len() > MAX_TOKEN_LEN {
            return Ok(None);
        }
        self.deps
            .tokens
            .find_active_by_hash(
                TokenPurpose::PasswordReset,
                &link_hash(token),
                self.deps.clock.now(),
            )
            .await
    }
}

fn link_hash(token: &str) -> [u8; 32] {
    sha256(&[TokenPurpose::PasswordReset.as_str(), token])
}

#[cfg(test)]
mod tests {
    use app_core::clock::Clock;
    use chrono::Duration;

    use crate::{
        auth::{AdminStatus, NewPassword, SessionKey},
        testing::InMemory,
    };

    const NEW: NewPassword<'static> = NewPassword {
        password: "a brand new passphrase",
        confirmation: "a brand new passphrase",
    };

    #[tokio::test]
    async fn link_resets_the_password_once_and_signs_out_everywhere() {
        let fakes = InMemory::new();
        let admin = fakes
            .add_admin("ada@example.com", AdminStatus::Active)
            .await;
        let session = SessionKey([1; 32]);
        let auth = fakes.auth_service();
        auth.open_session(&admin, session, fakes.clock.now() + Duration::hours(1))
            .await
            .unwrap();
        let service = fakes.password_reset_service();

        service.request_link("ada@example.com").await.unwrap();
        let token = fakes.mailer.last_reset_token().expect("a link was emailed");
        assert!(service.is_valid(&token).await.unwrap());

        service.reset(&token, &NEW).await.unwrap();

        auth.sign_in("ada@example.com", NEW.password).await.unwrap();
        assert_eq!(auth.admin_for_session(&session).await.unwrap(), None);
        assert!(!service.is_valid(&token).await.unwrap(), "links work once");
    }

    #[tokio::test]
    async fn rejects_weak_passwords_and_expired_links() {
        let fakes = InMemory::new();
        fakes
            .add_admin("ada@example.com", AdminStatus::Active)
            .await;
        let service = fakes.password_reset_service();
        service.request_link("ada@example.com").await.unwrap();
        let token = fakes.mailer.last_reset_token().unwrap();

        let weak = NewPassword {
            password: "short",
            confirmation: "short",
        };
        let error = service.reset(&token, &weak).await.unwrap_err();
        assert_eq!(error.code(), "validation_error");

        fakes.clock.advance(Duration::minutes(31));
        let error = service.reset(&token, &NEW).await.unwrap_err();
        assert_eq!(error.code(), "not_found");
    }

    #[tokio::test]
    async fn unknown_email_gets_no_link_but_the_same_answer() {
        let fakes = InMemory::new();
        fakes
            .password_reset_service()
            .request_link("ghost@example.com")
            .await
            .unwrap();
        assert_eq!(fakes.mailer.sent(), []);
    }
}
