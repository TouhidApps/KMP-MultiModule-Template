//! What a signed-in user changes about their own account in the app: name,
//! photo, password and email. Docs: `docs/features/app-profile.md`.

use super::{
    emails,
    model::SignUp,
    service::{AccountService, token_hash},
};
use crate::{
    files::{FilesService, StoredFile, Upload, UploadPolicy, Uploader, Visibility},
    shared::Email,
    users::AppUser,
};
use app_core::error::{AppError, AppResult};

/// The account as its owner sees it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Profile {
    pub user: AppUser,
    /// `false` for accounts that sign in only with codes, Google or Apple:
    /// the app then sets a password without asking for the current one.
    pub has_password: bool,
    pub photo: Option<StoredFile>,
}

const WRONG_PASSWORD: &str = "That is not your password.";
const EMAIL_TAKEN: &str = "Another account uses this email.";
const SAME_EMAIL: &str = "This is already your email.";
const WRONG_CODE: &str = "That code is not right.";

impl AccountService {
    pub async fn profile(&self, files: &FilesService, user: &AppUser) -> AppResult<Profile> {
        let found = self
            .deps
            .accounts
            .find_credentials_by_id(user.id)
            .await?
            .ok_or(AppError::Unauthorized)?;
        let photo = match self.deps.accounts.photo(user.id).await? {
            Some(id) => files.find(id).await?,
            None => None,
        };
        Ok(Profile {
            has_password: found.password_hash.is_some(),
            user: found.user,
            photo,
        })
    }

    /// Sets the name; empty clears it.
    pub async fn update_name(&self, user: &AppUser, name: Option<&str>) -> AppResult<AppUser> {
        let name = SignUp::clean_name(name)?;
        self.deps
            .accounts
            .update_name(user.id, name.as_deref())
            .await?;
        Ok(AppUser {
            name,
            ..user.clone()
        })
    }

    /// Replaces the photo with `upload` (PNG, JPEG or WebP, up to 5 MB), or
    /// removes it when `None`. The old file is deleted: a photo is personal.
    pub async fn replace_photo(
        &self,
        files: &FilesService,
        user: &AppUser,
        upload: Option<Upload>,
    ) -> AppResult<Option<StoredFile>> {
        let stored = match upload {
            Some(upload) => Some(
                files
                    .upload(
                        Uploader::AppUser(user.id),
                        Upload {
                            visibility: Visibility::Public,
                            ..upload
                        },
                        &UploadPolicy::AVATAR,
                        "photo",
                    )
                    .await?,
            ),
            None => None,
        };
        let previous = self
            .deps
            .accounts
            .set_photo(user.id, stored.as_ref().map(|file| file.id))
            .await?;
        if let Some(previous) = previous {
            files.delete(previous).await?;
        }
        Ok(stored)
    }

    /// Sets a new password. An account that has one must give it (5 wrong
    /// tries lock it for a while, as at sign-in); a code-only account just
    /// sets one. Every other device is signed out, this one stays.
    pub async fn change_password(
        &self,
        access_token: &str,
        user: &AppUser,
        current: Option<&str>,
        new_password: &str,
        language: &str,
    ) -> AppResult<()> {
        let now = self.deps.clock.now();
        let found = self
            .deps
            .accounts
            .find_credentials_by_id(user.id)
            .await?
            .ok_or(AppError::Unauthorized)?;
        if let Some(hash) = found.password_hash.as_deref() {
            if self.passwords.is_locked(&found.user.email, now) {
                return Err(AppError::RateLimited);
            }
            if !self.deps.hasher.verify(current.unwrap_or_default(), hash) {
                self.passwords.record_failure(&found.user.email, now);
                return Err(AppError::field("currentPassword", WRONG_PASSWORD));
            }
            self.passwords.reset(&found.user.email);
        }
        SignUp::validate_password(new_password)
            .map_err(|error| rename_field(error, "newPassword"))?;
        let hash = self.deps.hasher.hash(new_password)?;
        self.deps.accounts.update_password(user.id, &hash).await?;
        self.sign_out_other_devices(access_token, user).await?;
        self.deps
            .emails
            .send(&emails::PASSWORD_CHANGED, &found.user.email, language, &[])
            .await
    }

    /// Emails a code to `new_email`, to prove the user reads it.
    pub async fn send_email_change_code(
        &self,
        user: &AppUser,
        new_email: &str,
        language: &str,
    ) -> AppResult<()> {
        let email = self.available_email(user, new_email).await?;
        self.send_code(email.as_str(), language).await
    }

    /// Moves the account to `new_email` with the code sent there. The old
    /// address is told; other devices stay signed in (the password did not change).
    pub async fn change_email(
        &self,
        user: &AppUser,
        new_email: &str,
        code: &str,
        language: &str,
    ) -> AppResult<AppUser> {
        let email = self.available_email(user, new_email).await?;
        self.check_code(email.as_str(), code)
            .await
            .map_err(|_| AppError::field("code", WRONG_CODE))?;
        self.deps
            .accounts
            .update_email(user.id, email.as_str())
            .await
            .map_err(|error| match error {
                AppError::Conflict(_) => AppError::field("email", EMAIL_TAKEN),
                other => other,
            })?;
        self.deps
            .emails
            .send(&emails::EMAIL_CHANGED, &user.email, language, &[])
            .await?;
        Ok(AppUser {
            email: email.as_str().to_owned(),
            ..user.clone()
        })
    }

    async fn available_email(&self, user: &AppUser, raw: &str) -> AppResult<Email> {
        let email = Email::parse(raw)?;
        if email.as_str() == user.email {
            return Err(AppError::field("email", SAME_EMAIL));
        }
        if self
            .deps
            .accounts
            .find_credentials(email.as_str())
            .await?
            .is_some()
        {
            return Err(AppError::field("email", EMAIL_TAKEN));
        }
        Ok(email)
    }

    async fn sign_out_other_devices(&self, access_token: &str, user: &AppUser) -> AppResult<()> {
        let now = self.deps.clock.now();
        let current = self
            .deps
            .tokens
            .find_by_access(&token_hash(access_token), now)
            .await?
            .ok_or(AppError::Unauthorized)?;
        self.deps
            .tokens
            .revoke_user_except(user.id, current.family_id, now)
            .await
    }
}

/// The same errors under the name the app sends the field as.
fn rename_field(error: AppError, name: &str) -> AppError {
    match error {
        AppError::Validation(fields) => AppError::Validation(
            fields
                .into_values()
                .map(|messages| (name.to_owned(), messages))
                .collect(),
        ),
        other => other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        testing::InMemory,
        users::{
            UserRepository,
            account::{IssuedTokens, SignInMeta},
        },
    };

    const PASSWORD: &str = "app password 1";

    async fn register(service: &AccountService, email: &str) -> IssuedTokens {
        service
            .register(
                &SignUp {
                    email,
                    password: PASSWORD,
                    name: None,
                },
                &SignInMeta::default(),
            )
            .await
            .unwrap()
    }

    async fn code_account(fakes: &InMemory, service: &AccountService, email: &str) -> IssuedTokens {
        service.send_code(email, "").await.unwrap();
        service
            .verify_code(
                email,
                &fakes.mailer.last_code().unwrap(),
                &SignInMeta::default(),
            )
            .await
            .unwrap()
    }

    fn field_of(error: &AppError) -> String {
        match error {
            AppError::Validation(fields) => fields.keys().cloned().collect::<Vec<_>>().join(","),
            other => other.code().to_owned(),
        }
    }

    fn photo(name: &str) -> Upload {
        let mut bytes = b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR".to_vec();
        bytes.extend(400_u32.to_be_bytes());
        bytes.extend(400_u32.to_be_bytes());
        bytes.extend([8, 6, 0, 0, 0]);
        Upload {
            original_name: name.into(),
            bytes,
            visibility: Visibility::Private,
        }
    }

    #[tokio::test]
    async fn the_name_is_trimmed_and_can_be_cleared() {
        let fakes = InMemory::new();
        let service = fakes.account_service();
        let ada = register(&service, "ada@example.com").await.user;

        let named = service.update_name(&ada, Some("  Ada L ")).await.unwrap();
        let too_long = service
            .update_name(&ada, Some(&"x".repeat(101)))
            .await
            .unwrap_err();
        assert_eq!(named.name.as_deref(), Some("Ada L"));
        assert_eq!(
            fakes
                .users
                .find(ada.id)
                .await
                .unwrap()
                .unwrap()
                .name
                .as_deref(),
            Some("Ada L")
        );
        assert_eq!(field_of(&too_long), "name");

        service.update_name(&ada, Some(" ")).await.unwrap();
        assert_eq!(fakes.users.find(ada.id).await.unwrap().unwrap().name, None);
    }

    #[tokio::test]
    async fn a_new_photo_replaces_and_deletes_the_old_one() {
        let fakes = InMemory::new();
        let service = fakes.account_service();
        let files = fakes.files_service();
        let ada = register(&service, "ada@example.com").await.user;

        let first = service
            .replace_photo(&files, &ada, Some(photo("a.png")))
            .await
            .unwrap()
            .unwrap();
        let second = service
            .replace_photo(&files, &ada, Some(photo("b.png")))
            .await
            .unwrap()
            .unwrap();

        assert_eq!(first.visibility, Visibility::Public);
        assert_eq!(first.uploaded_by, Uploader::AppUser(ada.id));
        assert_eq!(files.find(first.id).await.unwrap(), None);
        assert!(!fakes.storage.contains(&first.key));
        let profile = service.profile(&files, &ada).await.unwrap();
        assert_eq!(profile.photo.map(|file| file.id), Some(second.id));

        service.replace_photo(&files, &ada, None).await.unwrap();
        assert_eq!(service.profile(&files, &ada).await.unwrap().photo, None);
        assert_eq!(files.find(second.id).await.unwrap(), None);
    }

    #[tokio::test]
    async fn a_photo_must_be_an_image() {
        let fakes = InMemory::new();
        let service = fakes.account_service();
        let ada = register(&service, "ada@example.com").await.user;
        let not_image = Upload {
            original_name: "a.png".into(),
            bytes: b"%PDF-1.7 hello".to_vec(),
            visibility: Visibility::Public,
        };

        let error = service
            .replace_photo(&fakes.files_service(), &ada, Some(not_image))
            .await
            .unwrap_err();

        assert_eq!(field_of(&error), "photo");
    }

    #[tokio::test]
    async fn changing_the_password_needs_the_old_one_and_signs_out_other_devices() {
        let fakes = InMemory::new();
        let service = fakes.account_service();
        let here = register(&service, "ada@example.com").await;
        let elsewhere = service
            .sign_in("ada@example.com", PASSWORD, &SignInMeta::default())
            .await
            .unwrap();

        let wrong = service
            .change_password(
                &here.access_token,
                &here.user,
                Some("nope"),
                "new password 2",
                "",
            )
            .await
            .unwrap_err();
        let short = service
            .change_password(&here.access_token, &here.user, Some(PASSWORD), "short", "")
            .await
            .unwrap_err();
        service
            .change_password(
                &here.access_token,
                &here.user,
                Some(PASSWORD),
                "new password 2",
                "",
            )
            .await
            .unwrap();

        assert_eq!(field_of(&wrong), "currentPassword");
        assert_eq!(field_of(&short), "newPassword");
        assert!(service.authenticate(&here.access_token).await.is_ok());
        assert!(service.authenticate(&elsewhere.access_token).await.is_err());
        assert!(
            service
                .sign_in("ada@example.com", "new password 2", &SignInMeta::default())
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
    async fn wrong_current_passwords_lock_like_sign_in() {
        let fakes = InMemory::new();
        let service = fakes.account_service();
        let here = register(&service, "ada@example.com").await;

        for _ in 0..5 {
            let _ = service
                .change_password(
                    &here.access_token,
                    &here.user,
                    Some("nope"),
                    "new password 2",
                    "",
                )
                .await;
        }
        let locked = service
            .change_password(
                &here.access_token,
                &here.user,
                Some(PASSWORD),
                "new password 2",
                "",
            )
            .await
            .unwrap_err();

        assert_eq!(locked.code(), AppError::RateLimited.code());
    }

    #[tokio::test]
    async fn a_code_only_account_sets_a_password_without_an_old_one() {
        let fakes = InMemory::new();
        let service = fakes.account_service();
        let files = fakes.files_service();
        let coded = code_account(&fakes, &service, "code@example.com").await;
        assert!(
            !service
                .profile(&files, &coded.user)
                .await
                .unwrap()
                .has_password
        );

        service
            .change_password(&coded.access_token, &coded.user, None, "new password 2", "")
            .await
            .unwrap();

        assert!(
            service
                .profile(&files, &coded.user)
                .await
                .unwrap()
                .has_password
        );
    }

    #[tokio::test]
    async fn the_email_changes_with_a_code_sent_to_the_new_address() {
        let fakes = InMemory::new();
        let service = fakes.account_service();
        let ada = register(&service, "ada@example.com").await.user;
        register(&service, "taken@example.com").await;

        let taken = service
            .send_email_change_code(&ada, "Taken@example.com", "")
            .await
            .unwrap_err();
        let same = service
            .send_email_change_code(&ada, "ADA@example.com", "")
            .await
            .unwrap_err();
        service
            .send_email_change_code(&ada, "New@Example.com", "")
            .await
            .unwrap();
        let code = fakes.mailer.last_code().unwrap();
        let wrong = service
            .change_email(&ada, "new@example.com", "000000", "")
            .await
            .unwrap_err();
        let moved = service
            .change_email(&ada, "new@example.com", &code, "")
            .await
            .unwrap();

        assert_eq!(field_of(&taken), "email");
        assert_eq!(field_of(&same), "email");
        assert_eq!(field_of(&wrong), "code");
        assert_eq!(moved.email, "new@example.com");
        assert_eq!(
            fakes.users.find(ada.id).await.unwrap().unwrap().email,
            "new@example.com"
        );
        assert!(
            service
                .sign_in("new@example.com", PASSWORD, &SignInMeta::default())
                .await
                .is_ok()
        );
        let sent = fakes.mailer.sent();
        let notice = sent
            .iter()
            .find(|email| email.subject.contains("moved to another email"))
            .unwrap();
        assert_eq!(notice.to, "ada@example.com");
    }
}
