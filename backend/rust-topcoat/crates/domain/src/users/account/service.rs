use std::sync::Arc;

use app_core::{
    clock::Clock,
    config::SiteConfig,
    error::{AppError, AppResult},
};
use chrono::Duration;
use uuid::Uuid;

use super::{
    emails,
    history::{
        SIGN_IN_HISTORY_SHOWN, SignInEvent, SignInHistoryRepository, SignInMeta, SignInMethod,
    },
    identity::{IdTokenVerifier, IdentityProvider},
    model::{
        ACCESS_TOKEN_MINUTES, AccountOverview, CODE_ATTEMPTS, CODE_MINUTES, EmailCode,
        IssuedTokens, REFRESH_TOKEN_DAYS, SIGN_UP_CLOSED_MESSAGE, SignUp, TokenPair,
    },
    repository::{AccountRepository, AppCodeRepository, AppTokenRepository},
};
use crate::{
    audit::{AuditAction, AuditService},
    auth::{LoginThrottle, PasswordHasher},
    emails::EmailService,
    features::FeatureSwitchService,
    shared::{Actor, Email, SecretGenerator, hashes_match, sha256},
    users::{AppUser, UserStatus, features::SIGN_UP},
};

/// Everything [`AccountService`] needs, built once at startup.
#[derive(Clone)]
pub struct AccountDeps {
    pub accounts: Arc<dyn AccountRepository>,
    pub tokens: Arc<dyn AppTokenRepository>,
    pub codes: Arc<dyn AppCodeRepository>,
    pub sign_ins: Arc<dyn SignInHistoryRepository>,
    pub audit: Arc<AuditService>,
    pub hasher: Arc<dyn PasswordHasher>,
    pub emails: Arc<EmailService>,
    pub secrets: Arc<dyn SecretGenerator>,
    pub id_tokens: Arc<dyn IdTokenVerifier>,
    /// For the `users.sign_up` switch.
    pub features: Arc<FeatureSwitchService>,
    pub clock: Arc<dyn Clock>,
    pub site: SiteConfig,
}

/// The app's sign-in API: accounts, tokens and account deletion.
pub struct AccountService {
    pub(super) deps: AccountDeps,
    /// Wrong passwords per email.
    pub(super) passwords: LoginThrottle,
    /// Codes requested per email.
    code_requests: LoginThrottle,
    /// Verified for unknown emails, so timing does not reveal accounts.
    dummy_hash: String,
}

impl AccountService {
    pub fn new(deps: AccountDeps) -> AppResult<Self> {
        let dummy_hash = deps.hasher.hash("timing-equaliser")?;
        Ok(Self {
            deps,
            passwords: LoginThrottle::default(),
            code_requests: LoginThrottle::new(3, Duration::minutes(15)),
            dummy_hash,
        })
    }

    /// Creates an account with a password and signs it in.
    pub async fn register(
        &self,
        sign_up: &SignUp<'_>,
        meta: &SignInMeta,
    ) -> AppResult<IssuedTokens> {
        self.require_sign_ups_open().await?;
        let email = Email::parse(sign_up.email)?;
        SignUp::validate_password(sign_up.password)?;
        let name = SignUp::clean_name(sign_up.name)?;
        let hash = self.deps.hasher.hash(sign_up.password)?;
        let user = AppUser {
            id: Uuid::now_v7(),
            email: email.as_str().to_owned(),
            name,
            status: UserStatus::Active,
            created_at: self.deps.clock.now(),
            last_sign_in_at: None,
        };
        self.deps
            .accounts
            .create(&user, Some(&hash))
            .await
            .map_err(|error| match error {
                AppError::Conflict(_) => AppError::field(
                    "email",
                    "An account with this email already exists. Sign in instead.",
                ),
                other => other,
            })?;
        self.welcome(&user, meta).await;
        self.sign_in_as(&user, SignInMethod::Register, meta).await
    }

    /// The welcome email, if an admin turned it on. A mail problem never
    /// stops the sign-up.
    async fn welcome(&self, user: &AppUser, meta: &SignInMeta) {
        let sent = self
            .deps
            .emails
            .send(&emails::WELCOME, &user.email, &meta.language, &[])
            .await;
        if let Err(error) = sent {
            tracing::warn!(%error, user = %user.id, "the welcome email was not sent");
        }
    }

    /// Email and password. Every failure looks the same, except a suspended
    /// account, which is only reported after the right password.
    pub async fn sign_in(
        &self,
        raw_email: &str,
        password: &str,
        meta: &SignInMeta,
    ) -> AppResult<IssuedTokens> {
        let email = Email::parse(raw_email).map_err(|_| AppError::Unauthorized)?;
        let now = self.deps.clock.now();
        if self.passwords.is_locked(email.as_str(), now) {
            return Err(AppError::RateLimited);
        }
        let found = self.deps.accounts.find_credentials(email.as_str()).await?;
        let stored = found
            .as_ref()
            .and_then(|found| found.password_hash.as_deref())
            .unwrap_or(&self.dummy_hash);
        let matches = self.deps.hasher.verify(password, stored);
        let Some(found) = found.filter(|found| found.password_hash.is_some() && matches) else {
            self.passwords.record_failure(email.as_str(), now);
            return Err(AppError::Unauthorized);
        };
        self.passwords.reset(email.as_str());
        // Reported only after the right password, so it reveals nothing.
        if found.user.status != UserStatus::Active {
            return Err(AppError::Forbidden);
        }
        self.sign_in_as(&found.user, SignInMethod::Password, meta)
            .await
    }

    /// Emails a 6-digit code. Succeeds whether or not an account exists
    /// (verifying the code creates one), so it reveals nothing. `language`
    /// is the app's `Accept-Language`.
    pub async fn send_code(&self, raw_email: &str, language: &str) -> AppResult<()> {
        let email = Email::parse(raw_email)?;
        let now = self.deps.clock.now();
        if self.code_requests.is_locked(email.as_str(), now) {
            return Err(AppError::RateLimited);
        }
        self.code_requests.record_failure(email.as_str(), now);
        let code = self.deps.secrets.numeric_code(6);
        self.deps.codes.revoke_all(email.as_str(), now).await?;
        self.deps
            .codes
            .insert(&EmailCode {
                id: Uuid::now_v7(),
                email: email.as_str().to_owned(),
                hash: code_hash(email.as_str(), &code),
                expires_at: now + Duration::minutes(CODE_MINUTES),
                failed_attempts: 0,
            })
            .await?;
        self.deps
            .emails
            .send(
                &emails::SIGN_IN_CODE,
                email.as_str(),
                language,
                &[("code", &code), ("minutes", &CODE_MINUTES.to_string())],
            )
            .await
    }

    /// Checks an emailed code and signs in, creating the account on first use.
    pub async fn verify_code(
        &self,
        raw_email: &str,
        raw_code: &str,
        meta: &SignInMeta,
    ) -> AppResult<IssuedTokens> {
        let email = Email::parse(raw_email).map_err(|_| AppError::Unauthorized)?;
        self.check_code(email.as_str(), raw_code).await?;

        let existing = self.deps.accounts.find_credentials(email.as_str()).await?;
        let user = if let Some(found) = existing {
            found.user
        } else {
            self.require_sign_ups_open().await?;
            let user = AppUser {
                id: Uuid::now_v7(),
                email: email.as_str().to_owned(),
                name: None,
                status: UserStatus::Active,
                created_at: self.deps.clock.now(),
                last_sign_in_at: None,
            };
            self.deps.accounts.create(&user, None).await?;
            self.welcome(&user, meta).await;
            user
        };
        if user.status != UserStatus::Active {
            return Err(AppError::Forbidden);
        }
        self.sign_in_as(&user, SignInMethod::EmailCode, meta).await
    }

    /// Refuses a new account while an admin has turned sign-ups off.
    async fn require_sign_ups_open(&self) -> AppResult<()> {
        if self.deps.features.snapshot().await?.is_on(&SIGN_UP) {
            Ok(())
        } else {
            Err(AppError::Conflict(SIGN_UP_CLOSED_MESSAGE.to_owned()))
        }
    }

    /// `false` when the server has no client id for `provider`.
    #[must_use]
    pub fn provider_enabled(&self, provider: IdentityProvider) -> bool {
        self.deps.id_tokens.is_enabled(provider)
    }

    /// Signs in with a Google or Apple ID token. Finds the account by the
    /// provider's user id; else links the account with the same verified
    /// email; else creates one. `name` is what the app got from the provider
    /// (Apple gives it only once, to the app).
    pub async fn sign_in_with(
        &self,
        provider: IdentityProvider,
        id_token: &str,
        nonce: Option<&str>,
        name: Option<&str>,
        meta: &SignInMeta,
    ) -> AppResult<IssuedTokens> {
        let identity = self
            .deps
            .id_tokens
            .verify(provider, id_token, nonce)
            .await?;
        let now = self.deps.clock.now();
        let linked = self
            .deps
            .accounts
            .find_by_identity(provider, &identity.subject)
            .await?;
        let user = if let Some(found) = linked {
            found.user
        } else {
            let email = identity
                .email
                .as_deref()
                .filter(|_| identity.email_verified)
                .map(Email::parse)
                .transpose()?
                .ok_or_else(|| {
                    AppError::field(
                        "idToken",
                        "This account has no verified email. Use another way to sign in.",
                    )
                })?;
            let existing = self.deps.accounts.find_credentials(email.as_str()).await?;
            let user = if let Some(found) = existing {
                found.user
            } else {
                self.require_sign_ups_open().await?;
                // A name too long is dropped rather than refusing the sign-in.
                let name =
                    SignUp::clean_name(name.or(identity.name.as_deref())).unwrap_or_default();
                let user = AppUser {
                    id: Uuid::now_v7(),
                    email: email.as_str().to_owned(),
                    name,
                    status: UserStatus::Active,
                    created_at: now,
                    last_sign_in_at: None,
                };
                self.deps.accounts.create(&user, None).await?;
                self.welcome(&user, meta).await;
                user
            };
            self.deps
                .accounts
                .link_identity(user.id, provider, &identity.subject, now)
                .await?;
            user
        };
        if user.status != UserStatus::Active {
            return Err(AppError::Forbidden);
        }
        self.sign_in_as(&user, provider.into(), meta).await
    }

    /// A new pair for a refresh token, which is spent by it. Presenting a
    /// spent or revoked refresh token revokes its whole family: someone else
    /// has a copy.
    pub async fn refresh(&self, refresh_token: &str) -> AppResult<IssuedTokens> {
        let now = self.deps.clock.now();
        let Some(pair) = self
            .deps
            .tokens
            .find_by_refresh(&token_hash(refresh_token))
            .await?
        else {
            return Err(AppError::Unauthorized);
        };
        if pair.used_at.is_some() || pair.revoked_at.is_some() {
            tracing::warn!(user = %pair.user_id, "refresh token reused; signing the family out");
            self.deps.tokens.revoke_family(pair.family_id, now).await?;
            return Err(AppError::Unauthorized);
        }
        if pair.refresh_expires_at <= now {
            return Err(AppError::Unauthorized);
        }
        let user = self
            .deps
            .accounts
            .find_credentials_by_id(pair.user_id)
            .await?
            .map(|found| found.user)
            .filter(|user| user.status == UserStatus::Active);
        let Some(user) = user else {
            self.deps.tokens.revoke_family(pair.family_id, now).await?;
            return Err(AppError::Unauthorized);
        };
        if !self.deps.tokens.mark_used(pair.id, now).await? {
            self.deps.tokens.revoke_family(pair.family_id, now).await?;
            return Err(AppError::Unauthorized);
        }
        self.issue(&user, pair.family_id).await
    }

    /// Whose access token this is, without loading the user. `None`: it is
    /// unknown, expired or revoked. Only to count calls: an account that was
    /// suspended is found too, so use [`Self::authenticate`] to let one in.
    pub async fn user_id_of(&self, access_token: &str) -> AppResult<Option<Uuid>> {
        let hash = token_hash(access_token);
        let now = self.deps.clock.now();
        let pair = self.deps.tokens.find_by_access(&hash, now).await?;
        Ok(pair.map(|pair| pair.user_id))
    }

    /// The user behind a `Bearer` access token.
    pub async fn authenticate(&self, access_token: &str) -> AppResult<AppUser> {
        let now = self.deps.clock.now();
        let pair = self
            .deps
            .tokens
            .find_by_access(&token_hash(access_token), now)
            .await?
            .ok_or(AppError::Unauthorized)?;
        self.deps
            .accounts
            .find_credentials_by_id(pair.user_id)
            .await?
            .map(|found| found.user)
            .filter(|user| user.status == UserStatus::Active)
            .ok_or(AppError::Unauthorized)
    }

    /// Ends this sign-in on this device: the token's whole family.
    pub async fn sign_out(&self, access_token: &str) -> AppResult<()> {
        let now = self.deps.clock.now();
        if let Some(pair) = self
            .deps
            .tokens
            .find_by_access(&token_hash(access_token), now)
            .await?
        {
            self.deps.tokens.revoke_family(pair.family_id, now).await?;
        }
        Ok(())
    }

    /// Deletes the account and everything that cascades from it (tokens,
    /// devices). Accounts with a password confirm with it; code-only
    /// accounts with a fresh emailed code. Store rules require this in-app.
    pub async fn delete_account(
        &self,
        user: &AppUser,
        password: Option<&str>,
        code: Option<&str>,
        language: &str,
    ) -> AppResult<()> {
        let found = self
            .deps
            .accounts
            .find_credentials_by_id(user.id)
            .await?
            .ok_or(AppError::NotFound)?;
        match found.password_hash.as_deref() {
            Some(hash) => {
                if !self.deps.hasher.verify(password.unwrap_or_default(), hash) {
                    return Err(AppError::field("password", "That is not your password."));
                }
            }
            None => self
                .check_code(&found.user.email, code.unwrap_or_default())
                .await
                .map_err(|_| AppError::field("code", "That code is not right."))?,
        }
        let now = self.deps.clock.now();
        self.deps.tokens.revoke_user(user.id, now).await?;
        self.deps.accounts.delete(user.id).await?;
        tracing::info!(user = %user.id, "app account deleted by its owner");
        self.deps
            .emails
            .send(&emails::ACCOUNT_DELETED, &found.user.email, language, &[])
            .await
    }

    /// For admins: how the user signs in and how many devices are signed in.
    pub async fn overview(&self, user_id: Uuid) -> AppResult<AccountOverview> {
        let found = self
            .deps
            .accounts
            .find_credentials_by_id(user_id)
            .await?
            .ok_or(AppError::NotFound)?;
        Ok(AccountOverview {
            has_password: found.password_hash.is_some(),
            providers: self.deps.accounts.identities(user_id).await?,
            signed_in_devices: self
                .deps
                .tokens
                .count_active_families(user_id, self.deps.clock.now())
                .await?,
        })
    }

    /// For admins: the latest sign-ins, newest first.
    pub async fn sign_in_history(&self, user_id: Uuid) -> AppResult<Vec<SignInEvent>> {
        self.deps
            .sign_ins
            .for_user(user_id, SIGN_IN_HISTORY_SHOWN)
            .await
    }

    /// For admins: ends every sign-in of the user. The app asks them to sign
    /// in again; the account stays active.
    pub async fn sign_out_everywhere(&self, actor: &Actor, user_id: Uuid) -> AppResult<()> {
        actor.require(crate::users::permissions::MANAGE)?;
        let found = self
            .deps
            .accounts
            .find_credentials_by_id(user_id)
            .await?
            .ok_or(AppError::NotFound)?;
        self.deps
            .tokens
            .revoke_user(found.user.id, self.deps.clock.now())
            .await?;
        self.deps
            .audit
            .record(
                actor,
                AuditAction::UserSignedOutEverywhere,
                Some(format!("user:{user_id}")),
            )
            .await?;
        Ok(())
    }

    pub(super) async fn check_code(&self, email: &str, raw_code: &str) -> AppResult<()> {
        let code: String = raw_code.chars().filter(char::is_ascii_digit).collect();
        let now = self.deps.clock.now();
        let pending = self
            .deps
            .codes
            .latest_active(email, now)
            .await?
            .filter(|pending| pending.failed_attempts < CODE_ATTEMPTS)
            .ok_or(AppError::Unauthorized)?;
        if !hashes_match(&pending.hash, &code_hash(email, &code)) {
            self.deps.codes.record_failed_attempt(pending.id).await?;
            return Err(AppError::Unauthorized);
        }
        if !self.deps.codes.consume(pending.id, now).await? {
            return Err(AppError::Unauthorized);
        }
        Ok(())
    }

    /// A new sign-in: a new token family, the user's last sign-in time and
    /// one history row.
    async fn sign_in_as(
        &self,
        user: &AppUser,
        method: SignInMethod,
        meta: &SignInMeta,
    ) -> AppResult<IssuedTokens> {
        let now = self.deps.clock.now();
        let issued = self.issue(user, Uuid::now_v7()).await?;
        self.deps.accounts.record_sign_in(user.id, now).await?;
        self.deps
            .sign_ins
            .record(&SignInEvent {
                id: Uuid::now_v7(),
                user_id: user.id,
                method,
                ip: meta.ip.clone(),
                user_agent: meta.user_agent.clone(),
                at: now,
            })
            .await?;
        Ok(IssuedTokens {
            user: AppUser {
                last_sign_in_at: Some(now),
                ..issued.user.clone()
            },
            new_account: user.last_sign_in_at.is_none(),
            ..issued
        })
    }

    async fn issue(&self, user: &AppUser, family_id: Uuid) -> AppResult<IssuedTokens> {
        let now = self.deps.clock.now();
        let access_token = self.deps.secrets.url_token();
        let refresh_token = self.deps.secrets.url_token();
        let pair = TokenPair {
            id: Uuid::now_v7(),
            user_id: user.id,
            family_id,
            access_hash: token_hash(&access_token),
            refresh_hash: token_hash(&refresh_token),
            access_expires_at: now + Duration::minutes(ACCESS_TOKEN_MINUTES),
            refresh_expires_at: now + Duration::days(REFRESH_TOKEN_DAYS),
            created_at: now,
            used_at: None,
            revoked_at: None,
        };
        self.deps.tokens.insert(&pair).await?;
        Ok(IssuedTokens {
            access_token,
            refresh_token,
            access_expires_at: pair.access_expires_at,
            user: user.clone(),
            new_account: false,
        })
    }
}

pub(super) fn token_hash(token: &str) -> [u8; 32] {
    sha256(&["app_token", token])
}

fn code_hash(email: &str, code: &str) -> [u8; 32] {
    sha256(&["app_code", email, code])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{features::FeatureRepository, testing::InMemory, users::UserRepository};

    fn setup() -> (InMemory, AccountService) {
        let fakes = InMemory::new();
        let service = fakes.account_service();
        (fakes, service)
    }

    fn field_of(error: &AppError) -> String {
        match error {
            AppError::Validation(fields) => fields.keys().cloned().collect::<Vec<_>>().join(","),
            other => other.code().to_owned(),
        }
    }

    async fn register(service: &AccountService, email: &str) -> IssuedTokens {
        service
            .register(
                &SignUp {
                    email,
                    password: "app password 1",
                    name: Some(" Ada "),
                },
                &SignInMeta::default(),
            )
            .await
            .unwrap()
    }

    #[tokio::test]
    async fn people_register_and_sign_in_with_a_password() {
        let (_, service) = setup();

        let registered = register(&service, "Ada@Example.com").await;
        let duplicate = service
            .register(
                &SignUp {
                    email: "ada@example.com",
                    password: "app password 1",
                    name: None,
                },
                &SignInMeta::default(),
            )
            .await
            .unwrap_err();
        let short = service
            .register(
                &SignUp {
                    email: "new@example.com",
                    password: "short",
                    name: None,
                },
                &SignInMeta::default(),
            )
            .await
            .unwrap_err();
        let signed_in = service
            .sign_in("ada@example.com", "app password 1", &SignInMeta::default())
            .await
            .unwrap();
        let wrong = service
            .sign_in("ada@example.com", "nope", &SignInMeta::default())
            .await
            .unwrap_err();
        let unknown = service
            .sign_in(
                "ghost@example.com",
                "app password 1",
                &SignInMeta::default(),
            )
            .await
            .unwrap_err();

        assert_eq!(registered.user.email, "ada@example.com");
        assert_eq!(registered.user.name.as_deref(), Some("Ada"));
        assert_eq!(field_of(&duplicate), "email");
        assert_eq!(field_of(&short), "password");
        assert_eq!(signed_in.user.id, registered.user.id);
        assert_ne!(signed_in.access_token, registered.access_token);
        assert_eq!(field_of(&wrong), "unauthorized");
        assert_eq!(field_of(&unknown), "unauthorized");
        assert_eq!(
            service
                .authenticate(&signed_in.access_token)
                .await
                .unwrap()
                .id,
            registered.user.id
        );
    }

    #[tokio::test]
    async fn too_many_wrong_passwords_lock_the_email_for_a_while() {
        let (_, service) = setup();
        register(&service, "ada@example.com").await;

        for _ in 0..5 {
            let _ = service
                .sign_in("ada@example.com", "nope", &SignInMeta::default())
                .await;
        }
        let locked = service
            .sign_in("ada@example.com", "app password 1", &SignInMeta::default())
            .await
            .unwrap_err();

        assert_eq!(field_of(&locked), "too_many_requests");
    }

    #[tokio::test]
    async fn email_codes_sign_in_and_create_accounts() {
        let (fakes, service) = setup();

        service.send_code("New@Example.com", "").await.unwrap();
        let code = fakes.mailer.last_code().unwrap();
        let wrong = service
            .verify_code("new@example.com", "000000", &SignInMeta::default())
            .await
            .unwrap_err();
        let signed_in = service
            .verify_code("new@example.com", &code, &SignInMeta::default())
            .await
            .unwrap();
        let reused = service
            .verify_code("new@example.com", &code, &SignInMeta::default())
            .await
            .unwrap_err();

        assert_eq!(field_of(&wrong), "unauthorized");
        assert_eq!(signed_in.user.email, "new@example.com");
        assert_eq!(field_of(&reused), "unauthorized");
        assert!(
            service
                .sign_in("new@example.com", "anything at all", &SignInMeta::default())
                .await
                .is_err(),
            "code-only accounts have no password"
        );
    }

    #[tokio::test]
    async fn closed_sign_ups_refuse_new_accounts_but_not_existing_ones() {
        let (fakes, service) = setup();
        register(&service, "ada@example.com").await;
        fakes
            .features
            .save(
                SIGN_UP.key,
                &crate::features::FeatureRule {
                    enabled: false,
                    ..crate::features::FeatureRule::default_for(&SIGN_UP)
                },
                Uuid::nil(),
                fakes.clock.now(),
            )
            .await
            .unwrap();
        // The switch snapshot is cached; let it expire.
        fakes
            .clock
            .advance(Duration::seconds(crate::features::CACHE_SECONDS));
        let closed = |result: AppResult<IssuedTokens>| matches!(result, Err(AppError::Conflict(message)) if message == SIGN_UP_CLOSED_MESSAGE);

        let by_password = service
            .register(
                &SignUp {
                    email: "new@example.com",
                    password: "app password 1",
                    name: None,
                },
                &SignInMeta::default(),
            )
            .await;
        service.send_code("new@example.com", "").await.unwrap();
        let by_code = service
            .verify_code(
                "new@example.com",
                &fakes.mailer.last_code().unwrap(),
                &SignInMeta::default(),
            )
            .await;
        let by_google = service
            .sign_in_with(
                IdentityProvider::Google,
                &crate::testing::FakeIdTokens::token(
                    IdentityProvider::Google,
                    "g-new",
                    "new@example.com",
                    true,
                ),
                None,
                None,
                &SignInMeta::default(),
            )
            .await;
        let existing = service
            .sign_in("ada@example.com", "app password 1", &SignInMeta::default())
            .await;

        assert!(closed(by_password), "register");
        assert!(closed(by_code), "emailed code");
        assert!(closed(by_google), "Google");
        assert!(existing.is_ok(), "people with an account still sign in");
        assert!(
            fakes
                .accounts
                .find_credentials("new@example.com")
                .await
                .unwrap()
                .is_none()
        );
    }

    #[tokio::test]
    async fn codes_expire_and_allow_five_guesses() {
        let (fakes, service) = setup();
        service.send_code("ada@example.com", "").await.unwrap();
        let code = fakes.mailer.last_code().unwrap();
        for _ in 0..5 {
            let _ = service
                .verify_code("ada@example.com", "000000", &SignInMeta::default())
                .await;
        }
        let used_up = service
            .verify_code("ada@example.com", &code, &SignInMeta::default())
            .await;

        service.send_code("ada@example.com", "").await.unwrap();
        let fresh = fakes.mailer.last_code().unwrap();
        fakes.clock.advance(Duration::minutes(CODE_MINUTES));
        let expired = service
            .verify_code("ada@example.com", &fresh, &SignInMeta::default())
            .await;

        assert!(used_up.is_err());
        assert!(expired.is_err());
    }

    #[tokio::test]
    async fn refresh_tokens_rotate_and_reuse_signs_the_family_out() {
        let (fakes, service) = setup();
        let first = register(&service, "ada@example.com").await;
        let other_device = service
            .sign_in("ada@example.com", "app password 1", &SignInMeta::default())
            .await
            .unwrap();

        let second = service.refresh(&first.refresh_token).await.unwrap();
        let replay = service.refresh(&first.refresh_token).await.unwrap_err();
        let after_replay = service.refresh(&second.refresh_token).await.unwrap_err();

        assert_ne!(second.refresh_token, first.refresh_token);
        assert_eq!(field_of(&replay), "unauthorized");
        assert_eq!(
            field_of(&after_replay),
            "unauthorized",
            "the family is revoked"
        );
        assert!(service.authenticate(&second.access_token).await.is_err());
        assert!(
            service
                .authenticate(&other_device.access_token)
                .await
                .is_ok(),
            "other sign-ins are untouched"
        );

        fakes.clock.advance(Duration::minutes(ACCESS_TOKEN_MINUTES));
        assert!(
            service
                .authenticate(&other_device.access_token)
                .await
                .is_err(),
            "expired"
        );
        assert!(service.refresh(&other_device.refresh_token).await.is_ok());
    }

    #[tokio::test]
    async fn suspended_users_lose_access_and_cannot_refresh() {
        let (fakes, service) = setup();
        let tokens = register(&service, "ada@example.com").await;

        fakes
            .users
            .set_status(tokens.user.id, UserStatus::Suspended)
            .await
            .unwrap();

        assert!(service.authenticate(&tokens.access_token).await.is_err());
        assert!(service.refresh(&tokens.refresh_token).await.is_err());
        assert_eq!(
            field_of(
                &service
                    .sign_in("ada@example.com", "app password 1", &SignInMeta::default())
                    .await
                    .unwrap_err()
            ),
            "forbidden"
        );
    }

    #[tokio::test]
    async fn signing_out_ends_this_sign_in_only() {
        let (_, service) = setup();
        let phone = register(&service, "ada@example.com").await;
        let tablet = service
            .sign_in("ada@example.com", "app password 1", &SignInMeta::default())
            .await
            .unwrap();

        service.sign_out(&phone.access_token).await.unwrap();

        assert!(service.authenticate(&phone.access_token).await.is_err());
        assert!(service.refresh(&phone.refresh_token).await.is_err());
        assert!(service.authenticate(&tablet.access_token).await.is_ok());
    }

    #[tokio::test]
    async fn new_sign_ins_are_recorded_with_method_and_client_but_refreshes_are_not() {
        let (fakes, service) = setup();
        let phone = SignInMeta::new(Some("203.0.113.9".into()), Some("KMP/1.2 (Android 15)"));
        let registered = service
            .register(
                &SignUp {
                    email: "ada@example.com",
                    password: "app password 1",
                    name: None,
                },
                &phone,
            )
            .await
            .unwrap();
        fakes.clock.advance(Duration::minutes(5));
        let signed_in = service
            .sign_in("ada@example.com", "app password 1", &SignInMeta::default())
            .await
            .unwrap();
        service.refresh(&registered.refresh_token).await.unwrap();

        let history = service.sign_in_history(registered.user.id).await.unwrap();
        let user = fakes.users.find(registered.user.id).await.unwrap().unwrap();

        assert_eq!(history.len(), 2, "a refresh is not a sign-in");
        assert_eq!(history[0].method, SignInMethod::Password, "newest first");
        assert_eq!(history[1].method, SignInMethod::Register);
        assert_eq!(history[1].ip.as_deref(), Some("203.0.113.9"));
        assert_eq!(
            history[1].user_agent.as_deref(),
            Some("KMP/1.2 (Android 15)")
        );
        assert_eq!(user.last_sign_in_at, Some(fakes.clock.now()));
        assert_eq!(signed_in.user.last_sign_in_at, Some(fakes.clock.now()));
    }

    #[tokio::test]
    async fn the_overview_shows_how_an_account_signs_in() {
        let (fakes, service) = setup();
        let first = register(&service, "ada@example.com").await;
        service
            .sign_in_with(
                IdentityProvider::Google,
                &google("g-1", "ada@example.com", true),
                None,
                None,
                &SignInMeta::default(),
            )
            .await
            .unwrap();
        let code_only = {
            service.send_code("bob@example.com", "").await.unwrap();
            let code = fakes.mailer.last_code().unwrap();
            service
                .verify_code("bob@example.com", &code, &SignInMeta::default())
                .await
                .unwrap()
        };
        service.sign_out(&first.access_token).await.unwrap();

        let ada = service.overview(first.user.id).await.unwrap();
        let bob = service.overview(code_only.user.id).await.unwrap();

        assert!(ada.has_password);
        assert_eq!(ada.providers, [IdentityProvider::Google]);
        assert_eq!(ada.signed_in_devices, 1, "one signed out, Google still in");
        assert!(!bob.has_password);
        assert_eq!(bob.providers, []);
        assert_eq!(
            service.overview(Uuid::nil()).await.unwrap_err().code(),
            "not_found"
        );
    }

    #[tokio::test]
    async fn admins_sign_a_user_out_everywhere() {
        let (fakes, service) = setup();
        let owner = fakes
            .add_admin("owner@example.com", crate::auth::AdminStatus::Active)
            .await
            .actor();
        let viewer = fakes
            .add_admin_with_role("viewer@example.com", crate::access::BuiltinRole::Viewer)
            .await
            .actor();
        let phone = register(&service, "ada@example.com").await;
        let tablet = service
            .sign_in("ada@example.com", "app password 1", &SignInMeta::default())
            .await
            .unwrap();

        let forbidden = service.sign_out_everywhere(&viewer, phone.user.id).await;
        service
            .sign_out_everywhere(&owner, phone.user.id)
            .await
            .unwrap();

        assert_eq!(forbidden.unwrap_err().code(), "forbidden");
        assert!(service.authenticate(&phone.access_token).await.is_err());
        assert!(service.refresh(&tablet.refresh_token).await.is_err());
        assert_eq!(
            service
                .overview(phone.user.id)
                .await
                .unwrap()
                .signed_in_devices,
            0
        );
        assert!(
            service
                .sign_in("ada@example.com", "app password 1", &SignInMeta::default())
                .await
                .is_ok(),
            "the account stays active"
        );
        let log = fakes
            .audit_service()
            .list(
                &crate::audit::AuditFilter::default(),
                &app_core::pagination::PageRequest::default(),
            )
            .await
            .unwrap();
        assert_eq!(log.items[0].action, AuditAction::UserSignedOutEverywhere);
    }

    fn google(subject: &str, email: &str, verified: bool) -> String {
        crate::testing::FakeIdTokens::token(IdentityProvider::Google, subject, email, verified)
    }

    #[tokio::test]
    async fn google_sign_in_creates_finds_and_links_accounts() {
        let (fakes, service) = setup();
        let existing = register(&service, "ada@example.com").await;

        let new = service
            .sign_in_with(
                IdentityProvider::Google,
                &google("g-1", "New@Example.com", true),
                None,
                None,
                &SignInMeta::default(),
            )
            .await
            .unwrap();
        let again = service
            .sign_in_with(
                IdentityProvider::Google,
                &google("g-1", "changed@example.com", true),
                None,
                None,
                &SignInMeta::default(),
            )
            .await
            .unwrap();
        let linked = service
            .sign_in_with(
                IdentityProvider::Google,
                &google("g-2", "ada@example.com", true),
                None,
                None,
                &SignInMeta::default(),
            )
            .await
            .unwrap();
        let unverified = service
            .sign_in_with(
                IdentityProvider::Google,
                &google("g-3", "other@example.com", false),
                None,
                None,
                &SignInMeta::default(),
            )
            .await
            .unwrap_err();
        let forged = service
            .sign_in_with(
                IdentityProvider::Google,
                "forged",
                None,
                None,
                &SignInMeta::default(),
            )
            .await
            .unwrap_err();

        assert_eq!(new.user.email, "new@example.com");
        assert_eq!(again.user.id, new.user.id, "found by subject, not email");
        assert_eq!(linked.user.id, existing.user.id, "linked by verified email");
        assert_eq!(field_of(&unverified), "idToken");
        assert_eq!(field_of(&forged), "unauthorized");
        assert!(
            service
                .sign_in("ada@example.com", "app password 1", &SignInMeta::default())
                .await
                .is_ok(),
            "the password still works after linking"
        );
        assert_eq!(fakes.accounts.identities().len(), 2);
    }

    #[tokio::test]
    async fn apple_sign_in_keeps_the_name_the_app_sends_once() {
        let (_, service) = setup();
        let token = crate::testing::FakeIdTokens::token(
            IdentityProvider::Apple,
            "a-1",
            "relay@privaterelay.appleid.com",
            true,
        );

        let first = service
            .sign_in_with(
                IdentityProvider::Apple,
                &token,
                None,
                Some(" Ada "),
                &SignInMeta::default(),
            )
            .await
            .unwrap();
        let later = service
            .sign_in_with(
                IdentityProvider::Apple,
                &token,
                None,
                None,
                &SignInMeta::default(),
            )
            .await
            .unwrap();

        assert_eq!(first.user.name.as_deref(), Some("Ada"));
        assert_eq!(later.user.name.as_deref(), Some("Ada"));
    }

    #[tokio::test]
    async fn people_delete_their_own_account() {
        let (fakes, service) = setup();
        let with_password = register(&service, "ada@example.com").await;
        service.send_code("code@example.com", "").await.unwrap();
        let code_only = service
            .verify_code(
                "code@example.com",
                &fakes.mailer.last_code().unwrap(),
                &SignInMeta::default(),
            )
            .await
            .unwrap();

        let wrong = service
            .delete_account(&with_password.user, Some("nope"), None, "")
            .await
            .unwrap_err();
        service
            .delete_account(&with_password.user, Some("app password 1"), None, "")
            .await
            .unwrap();
        service.send_code("code@example.com", "").await.unwrap();
        service
            .delete_account(
                &code_only.user,
                None,
                Some(&fakes.mailer.last_code().unwrap()),
                "",
            )
            .await
            .unwrap();

        assert_eq!(field_of(&wrong), "password");
        assert!(
            service
                .authenticate(&with_password.access_token)
                .await
                .is_err()
        );
        assert!(
            fakes
                .users
                .find(with_password.user.id)
                .await
                .unwrap()
                .is_none()
        );
        assert!(fakes.users.find(code_only.user.id).await.unwrap().is_none());
        assert!(
            fakes
                .mailer
                .sent()
                .iter()
                .any(|email| email.subject.contains("account was deleted"))
        );
    }
}
