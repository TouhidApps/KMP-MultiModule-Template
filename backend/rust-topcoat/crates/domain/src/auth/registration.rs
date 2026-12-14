use app_core::error::{AppError, AppResult, FieldErrors};
use chrono::Duration;
use uuid::Uuid;

use super::{
    deps::AuthDeps,
    emails,
    model::{Admin, AdminStatus, Registration},
    throttle::LoginThrottle,
};
use crate::{access::BuiltinRole, audit::AuditAction, shared::Email};

const MAX_NAME_CHARS: usize = 80;

/// Self-service sign-up. New accounts are `Pending` with the read-only
/// `Viewer` role until an existing admin approves them.
pub struct RegistrationService {
    deps: AuthDeps,
    requests: LoginThrottle,
}

impl RegistrationService {
    #[must_use]
    pub fn new(deps: AuthDeps) -> Self {
        Self {
            deps,
            requests: LoginThrottle::new(3, Duration::hours(1)),
        }
    }

    #[must_use]
    pub fn is_enabled(&self) -> bool {
        self.deps.site.registration_enabled
    }

    /// Records the request. Succeeds the same way when the email is taken
    /// (that owner gets an email instead), so accounts cannot be discovered.
    pub async fn register(&self, input: &Registration<'_>) -> AppResult<()> {
        if !self.is_enabled() {
            return Err(AppError::NotFound);
        }
        let (name, email) = validate(input)?;

        let now = self.deps.clock.now();
        if self.requests.is_locked(email.as_str(), now) {
            return Err(AppError::RateLimited);
        }
        self.requests.record_failure(email.as_str(), now);

        // Hash before the lookup, so both paths take about as long.
        let hash = self.deps.hasher.hash(input.password.password)?;
        if self.deps.admins.find_by_email(&email).await?.is_some() {
            return self
                .deps
                .mailer
                .send(emails::already_registered(&self.deps.site, email.as_str()))
                .await;
        }

        let admin = Admin {
            id: Uuid::now_v7(),
            email,
            name,
            role: self.deps.roles.builtin(BuiltinRole::Viewer).await?,
            status: AdminStatus::Pending,
            created_at: now,
        };
        match self.deps.admins.insert(&admin, &hash).await {
            // Lost a race with another request for the same email.
            Err(AppError::Conflict(_)) => return Ok(()),
            other => other?,
        }
        self.deps
            .audit
            .record(&admin.actor(), AuditAction::AdminRegistered, None)
            .await?;
        Ok(())
    }
}

/// Checks every field and reports all problems at once.
fn validate(input: &Registration<'_>) -> AppResult<(String, Email)> {
    let mut fields = FieldErrors::new();
    let mut fail = |field: &str, message: &str| {
        fields
            .entry(field.to_owned())
            .or_default()
            .push(message.to_owned());
    };

    let name = input.name.trim();
    if name.is_empty() {
        fail("name", "Enter your name.");
    } else if name.chars().count() > MAX_NAME_CHARS {
        fail("name", "Use at most 80 characters.");
    }
    let email = Email::parse(input.email);
    if email.is_err() {
        fail("email", "Enter a valid email address.");
    }
    if let Err(AppError::Validation(password_fields)) = input.password.validate() {
        for (field, messages) in password_fields {
            for message in messages {
                fail(&field, &message);
            }
        }
    }

    match email {
        Ok(email) if fields.is_empty() => Ok((name.to_owned(), email)),
        _ => Err(AppError::Validation(fields)),
    }
}

#[cfg(test)]
mod tests {
    use app_core::error::AppError;

    use crate::{
        access::BuiltinRole,
        auth::{AdminStatus, NewPassword, Registration},
        shared::Email,
        testing::InMemory,
    };

    fn ada() -> Registration<'static> {
        Registration {
            name: "Ada Lovelace",
            email: "ada@example.com",
            password: NewPassword {
                password: "analytical engine",
                confirmation: "analytical engine",
            },
        }
    }

    #[tokio::test]
    async fn creates_a_pending_viewer_that_cannot_sign_in_yet() {
        let fakes = InMemory::new();

        fakes.registration_service().register(&ada()).await.unwrap();

        let email = Email::parse("ada@example.com").unwrap();
        let admin = fakes.admin_by_email(&email).expect("created");
        assert_eq!(admin.status, AdminStatus::Pending);
        assert_eq!(admin.role.builtin, Some(BuiltinRole::Viewer));
        let sign_in = fakes
            .auth_service()
            .sign_in("ada@example.com", "analytical engine")
            .await;
        assert_eq!(sign_in.unwrap_err().code(), "forbidden");
    }

    #[tokio::test]
    async fn existing_email_gets_a_notice_instead_of_an_error() {
        let fakes = InMemory::new();
        fakes
            .add_admin("ada@example.com", AdminStatus::Active)
            .await;

        fakes.registration_service().register(&ada()).await.unwrap();

        let sent = fakes.mailer.sent();
        assert_eq!(sent.len(), 1);
        assert!(sent[0].body.contains("already exists"));
    }

    #[tokio::test]
    async fn reports_every_invalid_field_at_once() {
        let fakes = InMemory::new();
        let bad = Registration {
            name: " ",
            email: "nope",
            password: NewPassword {
                password: "short",
                confirmation: "other",
            },
        };

        let Err(AppError::Validation(fields)) = fakes.registration_service().register(&bad).await
        else {
            panic!("expected validation errors");
        };
        for field in ["name", "email", "password", "password_confirmation"] {
            assert!(fields.contains_key(field), "missing {field}");
        }
    }

    #[tokio::test]
    async fn can_be_switched_off() {
        let fakes = InMemory::new().with_registration(false);
        let result = fakes.registration_service().register(&ada()).await;
        assert_eq!(result.unwrap_err().code(), "not_found");
    }
}
