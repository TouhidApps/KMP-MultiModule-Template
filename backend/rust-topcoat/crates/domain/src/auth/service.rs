use app_core::{
    config::SeedAdmin,
    error::{AppError, AppResult},
};
use chrono::{DateTime, Utc};
use uuid::Uuid;

use super::{
    deps::AuthDeps,
    model::{Admin, AdminSession, AdminStatus, SessionKey},
    throttle::LoginThrottle,
};
use crate::{access::BuiltinRole, audit::AuditAction, shared::Email};

/// Password sign-in, sessions and the first-admin bootstrap.
pub struct AuthService {
    deps: AuthDeps,
    throttle: LoginThrottle,
    /// Verified when the email is unknown, so a wrong email takes as long as a
    /// wrong password and response times do not reveal which admins exist.
    dummy_hash: String,
}

impl AuthService {
    pub fn new(deps: AuthDeps) -> AppResult<Self> {
        let dummy_hash = deps.hasher.hash("timing-equaliser")?;
        Ok(Self {
            deps,
            throttle: LoginThrottle::default(),
            dummy_hash,
        })
    }

    /// Checks the credentials. Every failure looks the same to the caller,
    /// except `Forbidden` for a pending or disabled account, which is only
    /// returned after the right password, so it reveals nothing to a guesser.
    pub async fn sign_in(&self, raw_email: &str, password: &str) -> AppResult<Admin> {
        let email = Email::parse(raw_email)?;
        let now = self.deps.clock.now();
        if self.throttle.is_locked(email.as_str(), now) {
            return Err(AppError::RateLimited);
        }

        let credentials = self.deps.admins.find_credentials(&email).await?;
        let stored_hash = credentials
            .as_ref()
            .map_or(self.dummy_hash.as_str(), |found| {
                found.password_hash.as_str()
            });
        let password_matches = self.deps.hasher.verify(password, stored_hash);

        match credentials {
            Some(found) if password_matches => {
                self.throttle.reset(email.as_str());
                if !found.admin.is_active() {
                    return Err(AppError::Forbidden);
                }
                self.deps
                    .audit
                    .record(&found.admin.actor(), AuditAction::AdminSignedIn, None)
                    .await?;
                Ok(found.admin)
            }
            _ => {
                self.throttle.record_failure(email.as_str(), now);
                Err(AppError::Unauthorized)
            }
        }
    }

    /// Stores a session minted by the web layer for `admin`.
    pub async fn open_session(
        &self,
        admin: &Admin,
        key: SessionKey,
        expires_at: DateTime<Utc>,
    ) -> AppResult<()> {
        self.deps
            .sessions
            .insert(&AdminSession {
                key,
                admin_id: admin.id,
                expires_at,
            })
            .await
    }

    /// The admin behind a session, or `None` when it is unknown or expired.
    pub async fn admin_for_session(&self, key: &SessionKey) -> AppResult<Option<Admin>> {
        let Some(session) = self.deps.sessions.find(key).await? else {
            return Ok(None);
        };
        if session.expires_at <= self.deps.clock.now() {
            self.deps.sessions.delete(key).await?;
            return Ok(None);
        }
        Ok(self
            .deps
            .admins
            .find(session.admin_id)
            .await?
            .filter(Admin::is_active))
    }

    pub async fn sign_out(&self, admin: &Admin, key: &SessionKey) -> AppResult<()> {
        self.deps.sessions.delete(key).await?;
        self.deps
            .audit
            .record(&admin.actor(), AuditAction::AdminSignedOut, None)
            .await?;
        Ok(())
    }

    /// Creates the first admin, as an owner, from configuration. Does nothing once any admin
    /// exists, so the seed values can stay in the environment safely.
    pub async fn ensure_seed_admin(&self, seed: &SeedAdmin) -> AppResult<bool> {
        if self.deps.admins.count().await? > 0 {
            return Ok(false);
        }
        let email = Email::parse(&seed.email)?;
        let admin = Admin {
            id: Uuid::now_v7(),
            name: email
                .as_str()
                .split('@')
                .next()
                .unwrap_or("Admin")
                .to_owned(),
            email,
            role: self.deps.roles.builtin(BuiltinRole::Owner).await?,
            status: AdminStatus::Active,
            created_at: self.deps.clock.now(),
        };
        let hash = self.deps.hasher.hash(seed.password.expose())?;
        self.deps.admins.insert(&admin, &hash).await?;
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use app_core::{clock::Clock, config::Secret};
    use chrono::Duration;

    use super::*;
    use crate::{audit::AuditFilter, testing::InMemory};

    const PASSWORD: &str = "correct horse battery staple";

    async fn seeded() -> (InMemory, AuthService) {
        let fakes = InMemory::new();
        let auth = fakes.auth_service();
        auth.ensure_seed_admin(&SeedAdmin {
            email: "Owner@Example.com".into(),
            password: Secret::new(PASSWORD),
        })
        .await
        .unwrap();
        (fakes, auth)
    }

    #[tokio::test]
    async fn seeds_the_first_admin_only_once() {
        let (_fakes, auth) = seeded().await;
        let again = auth
            .ensure_seed_admin(&SeedAdmin {
                email: "second@example.com".into(),
                password: Secret::new(PASSWORD),
            })
            .await
            .unwrap();
        assert!(!again);
    }

    #[tokio::test]
    async fn signs_in_with_case_insensitive_email_and_audits_it() {
        let (fakes, auth) = seeded().await;

        let admin = auth.sign_in(" owner@example.COM", PASSWORD).await.unwrap();

        assert_eq!(admin.email.as_str(), "owner@example.com");
        let log = fakes
            .audit_service()
            .list(
                &AuditFilter::default(),
                &app_core::pagination::PageRequest::default(),
            )
            .await
            .unwrap();
        assert_eq!(log.items[0].action, AuditAction::AdminSignedIn);
    }

    #[tokio::test]
    async fn wrong_password_and_unknown_email_fail_the_same_way() {
        let (_fakes, auth) = seeded().await;

        let wrong_password = auth.sign_in("owner@example.com", "nope").await.unwrap_err();
        let unknown_email = auth
            .sign_in("ghost@example.com", PASSWORD)
            .await
            .unwrap_err();

        assert_eq!(wrong_password.code(), "unauthorized");
        assert_eq!(unknown_email.code(), "unauthorized");
    }

    #[tokio::test]
    async fn locks_the_account_after_repeated_failures() {
        let (_fakes, auth) = seeded().await;
        for _ in 0..5 {
            let _ = auth.sign_in("owner@example.com", "nope").await;
        }

        let error = auth
            .sign_in("owner@example.com", PASSWORD)
            .await
            .unwrap_err();
        assert_eq!(error.code(), "too_many_requests");
    }

    #[tokio::test]
    async fn session_resolves_until_it_expires() {
        let (fakes, auth) = seeded().await;
        let admin = auth.sign_in("owner@example.com", PASSWORD).await.unwrap();
        let key = SessionKey([7; 32]);
        let expires_at = fakes.clock.now() + Duration::hours(1);
        auth.open_session(&admin, key, expires_at).await.unwrap();

        assert_eq!(auth.admin_for_session(&key).await.unwrap(), Some(admin));

        fakes.clock.advance(Duration::hours(2));
        assert_eq!(auth.admin_for_session(&key).await.unwrap(), None);
    }

    #[tokio::test]
    async fn sign_out_ends_the_session() {
        let (fakes, auth) = seeded().await;
        let admin = auth.sign_in("owner@example.com", PASSWORD).await.unwrap();
        let key = SessionKey([9; 32]);
        auth.open_session(&admin, key, fakes.clock.now() + Duration::hours(1))
            .await
            .unwrap();

        auth.sign_out(&admin, &key).await.unwrap();

        assert_eq!(auth.admin_for_session(&key).await.unwrap(), None);
    }
}
