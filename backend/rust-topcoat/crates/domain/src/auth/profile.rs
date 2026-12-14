//! "My profile": what a signed-in admin may change about their own account.
//!
//! No permission is needed: every admin manages their own account. Changes
//! that could lock the owner out (email, password) ask for the current
//! password first, and the old address is told when the email changes.

use app_core::error::{AppError, AppResult, Validator};

use super::{
    deps::AuthDeps,
    emails,
    model::{Admin, NewPassword, SessionKey},
};
use crate::{audit::AuditAction, shared::Email};

const MAX_NAME_CHARS: usize = 100;
const WRONG_PASSWORD: &str = "That is not your current password.";

pub struct ProfileService {
    deps: AuthDeps,
}

impl ProfileService {
    #[must_use]
    pub fn new(deps: AuthDeps) -> Self {
        Self { deps }
    }

    pub async fn rename(&self, admin: &Admin, raw_name: &str) -> AppResult<Admin> {
        let name = raw_name.trim();
        let length = name.chars().count();
        let mut rules = Validator::new();
        rules.check(length > 0, "name", "Enter your name.").check(
            length <= MAX_NAME_CHARS,
            "name",
            "Use at most 100 characters.",
        );
        rules.finish()?;

        self.deps.admins.set_name(admin.id, name).await?;
        self.deps
            .audit
            .record(&admin.actor(), AuditAction::ProfileUpdated, None)
            .await?;
        self.reload(admin).await
    }

    /// Moves the account to a new email. Tells the old address, so a stolen
    /// session cannot quietly take the account over.
    pub async fn change_email(
        &self,
        admin: &Admin,
        current_password: &str,
        raw_email: &str,
    ) -> AppResult<Admin> {
        let email = Email::parse(raw_email)
            .map_err(|_| AppError::field("email", "Enter a valid email address."))?;
        if email == admin.email {
            return Err(AppError::field("email", "This is already your email."));
        }
        verify_password(&self.deps, admin, current_password).await?;
        if self.deps.admins.find_by_email(&email).await?.is_some() {
            return Err(AppError::field(
                "email",
                "Another admin already uses this email.",
            ));
        }

        self.deps.admins.set_email(admin.id, &email).await?;
        self.deps
            .audit
            .record(
                &admin.actor(),
                AuditAction::EmailChanged,
                Some(format!("{} → {}", admin.email.as_str(), email.as_str())),
            )
            .await?;
        self.deps
            .mailer
            .send(emails::email_changed(
                &self.deps.site,
                admin.email.as_str(),
                email.as_str(),
            ))
            .await?;
        self.reload(admin).await
    }

    /// Sets a new password and signs out every other session, which may be
    /// why the password is being changed.
    pub async fn change_password(
        &self,
        admin: &Admin,
        current_password: &str,
        new_password: &NewPassword<'_>,
        current_session: &SessionKey,
    ) -> AppResult<()> {
        verify_password(&self.deps, admin, current_password).await?;
        new_password.validate()?;
        if new_password.password == current_password {
            return Err(AppError::field(
                "password",
                "Choose a password different from the current one.",
            ));
        }

        let hash = self.deps.hasher.hash(new_password.password)?;
        self.deps.admins.set_password_hash(admin.id, &hash).await?;
        self.deps
            .sessions
            .delete_others(admin.id, current_session)
            .await?;
        self.deps
            .audit
            .record(&admin.actor(), AuditAction::PasswordChanged, None)
            .await?;
        self.deps
            .mailer
            .send(emails::password_changed(
                &self.deps.site,
                admin.email.as_str(),
            ))
            .await
    }

    /// Other browsers and devices where this admin is signed in.
    pub async fn other_sessions(&self, admin: &Admin, current: &SessionKey) -> AppResult<u64> {
        let all = self
            .deps
            .sessions
            .count_active(admin.id, self.deps.clock.now())
            .await?;
        let this_one = self
            .deps
            .sessions
            .find(current)
            .await?
            .is_some_and(|session| session.admin_id == admin.id);
        Ok(all.saturating_sub(u64::from(this_one)))
    }

    /// Ends every session of this admin except `current`. Returns how many.
    pub async fn sign_out_others(&self, admin: &Admin, current: &SessionKey) -> AppResult<u64> {
        let removed = self.deps.sessions.delete_others(admin.id, current).await?;
        self.deps
            .audit
            .record(
                &admin.actor(),
                AuditAction::OtherSessionsSignedOut,
                Some(format!("{removed} sessions")),
            )
            .await?;
        Ok(removed)
    }

    async fn reload(&self, admin: &Admin) -> AppResult<Admin> {
        self.deps
            .admins
            .find(admin.id)
            .await?
            .ok_or(AppError::NotFound)
    }
}

/// `current_password` field error unless `password` is the admin's.
pub(crate) async fn verify_password(
    deps: &AuthDeps,
    admin: &Admin,
    password: &str,
) -> AppResult<()> {
    let credentials = deps
        .admins
        .find_credentials(&admin.email)
        .await?
        .ok_or(AppError::NotFound)?;
    if deps.hasher.verify(password, &credentials.password_hash) {
        Ok(())
    } else {
        Err(AppError::field("current_password", WRONG_PASSWORD))
    }
}

#[cfg(test)]
mod tests {
    use app_core::clock::Clock;
    use chrono::Duration;

    use super::*;
    use crate::{
        audit::AuditFilter,
        auth::{AdminSession, AdminStatus, AuthService, SessionRepository},
        testing::{InMemory, TEST_PASSWORD},
    };

    async fn setup() -> (InMemory, ProfileService, Admin) {
        let fakes = InMemory::new();
        let admin = fakes
            .add_admin("owner@example.com", AdminStatus::Active)
            .await;
        let profile = ProfileService::new(fakes.auth_deps());
        (fakes, profile, admin)
    }

    async fn session(fakes: &InMemory, admin: &Admin, byte: u8) -> SessionKey {
        let key = SessionKey([byte; 32]);
        fakes
            .sessions
            .insert(&AdminSession {
                key,
                admin_id: admin.id,
                expires_at: fakes.clock.now() + Duration::days(1),
            })
            .await
            .unwrap();
        key
    }

    fn field(error: &AppError) -> String {
        match error {
            AppError::Validation(fields) => fields.keys().cloned().collect::<Vec<_>>().join(","),
            other => format!("{other:?}"),
        }
    }

    #[tokio::test]
    async fn admins_rename_themselves() {
        let (fakes, profile, admin) = setup().await;

        let renamed = profile.rename(&admin, "  Ada Lovelace ").await.unwrap();
        let empty = profile.rename(&admin, "   ").await.unwrap_err();
        let too_long = profile.rename(&admin, &"a".repeat(101)).await.unwrap_err();

        assert_eq!(renamed.name, "Ada Lovelace");
        assert_eq!(field(&empty), "name");
        assert_eq!(field(&too_long), "name");
        let log = fakes
            .audit_service()
            .list(
                &AuditFilter::default(),
                &app_core::pagination::PageRequest::default(),
            )
            .await
            .unwrap();
        assert_eq!(log.items.len(), 1, "only the valid change");
        assert_eq!(log.items[0].action, AuditAction::ProfileUpdated);
    }

    #[tokio::test]
    async fn changing_the_email_needs_the_password_and_tells_the_old_address() {
        let (fakes, profile, admin) = setup().await;
        fakes
            .add_admin("taken@example.com", AdminStatus::Active)
            .await;

        let wrong = profile
            .change_email(&admin, "nope", "new@example.com")
            .await
            .unwrap_err();
        let taken = profile
            .change_email(&admin, TEST_PASSWORD, "taken@example.com")
            .await
            .unwrap_err();
        let same = profile
            .change_email(&admin, TEST_PASSWORD, "owner@example.com")
            .await
            .unwrap_err();
        let invalid = profile
            .change_email(&admin, TEST_PASSWORD, "not an email")
            .await
            .unwrap_err();
        let moved = profile
            .change_email(&admin, TEST_PASSWORD, "New@Example.com")
            .await
            .unwrap();

        assert_eq!(field(&wrong), "current_password");
        assert_eq!(field(&taken), "email");
        assert_eq!(field(&same), "email");
        assert_eq!(field(&invalid), "email");
        assert_eq!(moved.email.as_str(), "new@example.com");
        let notice = fakes.mailer.sent().pop().unwrap();
        assert_eq!(notice.to, "owner@example.com");
        assert!(notice.body.contains("new@example.com"));
        let auth = AuthService::new(fakes.auth_deps()).unwrap();
        assert!(auth.sign_in("new@example.com", TEST_PASSWORD).await.is_ok());
    }

    #[tokio::test]
    async fn changing_the_password_signs_out_other_sessions() {
        let (fakes, profile, admin) = setup().await;
        let current = session(&fakes, &admin, 1).await;
        let other = session(&fakes, &admin, 2).await;
        let new = NewPassword {
            password: "a brand new passphrase",
            confirmation: "a brand new passphrase",
        };

        let wrong = profile
            .change_password(&admin, "nope", &new, &current)
            .await
            .unwrap_err();
        let short = profile
            .change_password(
                &admin,
                TEST_PASSWORD,
                &NewPassword {
                    password: "short",
                    confirmation: "short",
                },
                &current,
            )
            .await
            .unwrap_err();
        let same = profile
            .change_password(
                &admin,
                TEST_PASSWORD,
                &NewPassword {
                    password: TEST_PASSWORD,
                    confirmation: TEST_PASSWORD,
                },
                &current,
            )
            .await
            .unwrap_err();
        profile
            .change_password(&admin, TEST_PASSWORD, &new, &current)
            .await
            .unwrap();

        assert_eq!(field(&wrong), "current_password");
        assert_eq!(field(&short), "password");
        assert_eq!(field(&same), "password");
        assert!(fakes.sessions.find(&current).await.unwrap().is_some());
        assert!(fakes.sessions.find(&other).await.unwrap().is_none());
        let auth = AuthService::new(fakes.auth_deps()).unwrap();
        assert!(
            auth.sign_in("owner@example.com", new.password)
                .await
                .is_ok()
        );
        assert!(
            fakes
                .mailer
                .sent()
                .iter()
                .any(|email| email.subject.contains("password was changed"))
        );
    }

    #[tokio::test]
    async fn admins_sign_out_their_other_sessions() {
        let (fakes, profile, admin) = setup().await;
        let someone_else = fakes
            .add_admin("other@example.com", AdminStatus::Active)
            .await;
        let current = session(&fakes, &admin, 1).await;
        session(&fakes, &admin, 2).await;
        session(&fakes, &admin, 3).await;
        let theirs = session(&fakes, &someone_else, 4).await;

        let before = profile.other_sessions(&admin, &current).await.unwrap();
        let removed = profile.sign_out_others(&admin, &current).await.unwrap();
        let after = profile.other_sessions(&admin, &current).await.unwrap();

        assert_eq!((before, removed, after), (2, 2, 0));
        assert!(fakes.sessions.find(&current).await.unwrap().is_some());
        assert!(fakes.sessions.find(&theirs).await.unwrap().is_some());
        let log = fakes
            .audit_service()
            .list(
                &AuditFilter::default(),
                &app_core::pagination::PageRequest::default(),
            )
            .await
            .unwrap();
        assert_eq!(log.items[0].action, AuditAction::OtherSessionsSignedOut);
    }
}
