//! `/api/v1/me`: the signed-in app user (`Authorization: Bearer …`): their
//! profile, name, photo, password and email, and deleting the account.
//! Docs: `docs/features/app-auth.md` and `docs/features/app-profile.md`.

use app_core::error::AppError;
use app_domain::{
    files::{Upload, Visibility},
    users::{AppUser, account::Profile},
};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use topcoat::{
    Result,
    context::Cx,
    router::{
        BodyLimit, StatusCode,
        content::multipart::Multipart,
        header::CONTENT_LENGTH,
        request::headers,
        response::{IntoResponse, Response},
        route,
    },
};

use super::auth::{UserDto, accept_language, no_store};
use crate::openapi::{Auth, Operation, Part};
use crate::{
    http::{ApiError, api_error, api_error_with, bearer_token, json_body},
    state::state,
};

/// The user behind the request's access token, or a `401` envelope.
pub(crate) async fn signed_in_user(cx: &Cx) -> Result<AppUser, ApiError> {
    let token = bearer_token(cx).ok_or_else(not_signed_in)?;
    state(cx)
        .accounts
        .authenticate(token)
        .await
        .map_err(|error| match error {
            AppError::Unauthorized => not_signed_in(),
            other => api_error(other),
        })
}

fn not_signed_in() -> ApiError {
    api_error_with(
        StatusCode::UNAUTHORIZED,
        "invalid_access_token",
        "The access token is missing or expired. Refresh it or sign in again.",
    )
}

/// The account as its owner sees it: the user, how it signs in and its photo.
#[derive(Debug, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
struct ProfileDto {
    #[serde(flatten)]
    user: UserDto,
    has_password: bool,
    photo_url: Option<String>,
}

/// A photo up to 5 MB, with the multipart framing.
const MAX_PHOTO_BODY_BYTES: usize = 6 * 1024 * 1024;

#[derive(Deserialize, Default, JsonSchema)]
#[serde(rename_all = "camelCase")]
struct NameBody {
    name: Option<String>,
}

#[derive(Deserialize, Default, JsonSchema)]
#[serde(rename_all = "camelCase")]
struct PasswordBody {
    current_password: Option<String>,
    #[serde(default)]
    new_password: String,
}

#[derive(Deserialize, Default, JsonSchema)]
#[schemars(rename = "NewEmailRequest")]
#[serde(rename_all = "camelCase")]
struct EmailBody {
    #[serde(default)]
    email: String,
    #[serde(default)]
    code: String,
}

#[derive(Debug, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
struct ChangedDto {
    changed: bool,
}

#[derive(Deserialize, Default, JsonSchema)]
#[serde(rename_all = "camelCase")]
struct DeleteBody {
    password: Option<String>,
    code: Option<String>,
}

#[derive(Debug, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
struct DeletedDto {
    deleted: bool,
}

#[derive(Debug, Serialize, JsonSchema)]
#[schemars(rename = "EmailCodeSentDto")]
#[serde(rename_all = "camelCase")]
struct CodeSentDto {
    sent: bool,
}

/// `{}` and an empty body both mean "no fields".
fn optional_json<T: serde::de::DeserializeOwned + Default>(body: &str) -> Result<T, ApiError> {
    if body.trim().is_empty() {
        Ok(T::default())
    } else {
        json_body(body)
    }
}

async fn profile_dto(cx: &Cx, user: &AppUser) -> Result<ProfileDto, ApiError> {
    let files = &state(cx).files;
    let Profile {
        user,
        has_password,
        photo,
    } = state(cx)
        .accounts
        .profile(files, user)
        .await
        .map_err(api_error)?;
    let base = &state(cx).site.base_url;
    Ok(ProfileDto {
        user: UserDto::from(&user),
        has_password,
        photo_url: photo.map(|file| format!("{base}{}", files.url(&file))),
    })
}

/// Answers with the profile after `change` ran for the signed-in user.
async fn respond_with_profile<F, Fut>(cx: &Cx, change: F) -> Result<Response>
where
    F: FnOnce(AppUser) -> Fut,
    Fut: std::future::Future<Output = Result<AppUser, ApiError>>,
{
    let result = async {
        let user = change(signed_in_user(cx).await?).await?;
        profile_dto(cx, &user).await
    }
    .await;
    match result {
        Ok(profile) => no_store(cx, StatusCode::OK, profile),
        Err(error) => error.into_response(cx),
    }
}

/// `GET /api/v1/me` → the profile.
#[route(GET)]
pub async fn me(cx: &Cx) -> Result<Response> {
    respond_with_profile(cx, |user| async { Ok(user) }).await
}

/// `POST /api/v1/me/profile` `{name}`: an empty or missing name clears it.
#[route(POST "./profile")]
pub async fn update_profile(cx: &Cx, body: String) -> Result<Response> {
    respond_with_profile(cx, |user| async move {
        let body: NameBody = optional_json(&body)?;
        state(cx)
            .accounts
            .update_name(&user, body.name.as_deref())
            .await
            .map_err(api_error)
    })
    .await
}

/// `POST /api/v1/me/photo`, `multipart/form-data` with a `photo` part (PNG,
/// JPEG or WebP, up to 5 MB): replaces the photo.
#[route(POST "./photo", with(BodyLimit::max(MAX_PHOTO_BODY_BYTES)))]
pub async fn upload_photo(cx: &Cx, multipart: Option<Multipart>) -> Result<Response> {
    respond_with_profile(cx, |user| async move {
        if content_length(cx).is_some_and(|length| length > MAX_PHOTO_BODY_BYTES) {
            return Err(api_error_with(
                StatusCode::PAYLOAD_TOO_LARGE,
                "content_too_large",
                "The photo can be at most 5 MB.",
            ));
        }
        let upload = read_photo(multipart.ok_or_else(unreadable)?).await?;
        let upload =
            upload.ok_or_else(|| api_error(AppError::field("photo", "Choose a photo.")))?;
        state(cx)
            .accounts
            .replace_photo(&state(cx).files, &user, Some(upload))
            .await
            .map_err(api_error)?;
        Ok(user)
    })
    .await
}

/// `POST /api/v1/me/remove-photo`: removes the photo.
#[route(POST "./remove-photo")]
pub async fn remove_photo(cx: &Cx) -> Result<Response> {
    respond_with_profile(cx, |user| async move {
        state(cx)
            .accounts
            .replace_photo(&state(cx).files, &user, None)
            .await
            .map_err(api_error)?;
        Ok(user)
    })
    .await
}

/// `POST /api/v1/me/password` `{currentPassword, newPassword}`: the current
/// one is left out when the account has none. Other devices are signed out.
#[route(POST "./password")]
pub async fn change_password(cx: &Cx, body: String) -> Result<Response> {
    let result = async {
        let user = signed_in_user(cx).await?;
        let body: PasswordBody = optional_json(&body)?;
        let token = bearer_token(cx).unwrap_or_default();
        state(cx)
            .accounts
            .change_password(
                token,
                &user,
                body.current_password.as_deref(),
                &body.new_password,
                accept_language(cx),
            )
            .await
            .map_err(api_error)
    }
    .await;
    match result {
        Ok(()) => no_store(cx, StatusCode::OK, ChangedDto { changed: true }),
        Err(error) => error.into_response(cx),
    }
}

/// `POST /api/v1/me/email-code` `{email}`: emails a code to the new address.
#[route(POST "./email-code")]
pub async fn email_code(cx: &Cx, body: String) -> Result<Response> {
    let result = async {
        let user = signed_in_user(cx).await?;
        let body: EmailBody = optional_json(&body)?;
        state(cx)
            .accounts
            .send_email_change_code(&user, &body.email, accept_language(cx))
            .await
            .map_err(api_error)
    }
    .await;
    match result {
        Ok(()) => no_store(cx, StatusCode::OK, CodeSentDto { sent: true }),
        Err(error) => error.into_response(cx),
    }
}

/// `POST /api/v1/me/email` `{email, code}`: moves the account to the new
/// address with the code sent there; the old address is told.
#[route(POST "./email")]
pub async fn change_email(cx: &Cx, body: String) -> Result<Response> {
    respond_with_profile(cx, |user| async move {
        let body: EmailBody = optional_json(&body)?;
        state(cx)
            .accounts
            .change_email(&user, &body.email, &body.code, accept_language(cx))
            .await
            .map_err(api_error)
    })
    .await
}

async fn photo_id(cx: &Cx, user: &AppUser) -> Result<Option<uuid::Uuid>, ApiError> {
    let profile = state(cx)
        .accounts
        .profile(&state(cx).files, user)
        .await
        .map_err(api_error)?;
    Ok(profile.photo.map(|file| file.id))
}

fn content_length(cx: &Cx) -> Option<usize> {
    headers(cx).get(CONTENT_LENGTH)?.to_str().ok()?.parse().ok()
}

fn unreadable() -> ApiError {
    api_error_with(
        StatusCode::BAD_REQUEST,
        "bad_request",
        "Send multipart/form-data of at most 6 MB.",
    )
}

/// The `photo` part; other parts are skipped, an empty one is no photo.
async fn read_photo(mut multipart: Multipart) -> Result<Option<Upload>, ApiError> {
    let mut photo = None;
    while let Some(field) = multipart.next_field().await.map_err(|_| unreadable())? {
        let name = field.name().unwrap_or_default().to_owned();
        let file_name = field.file_name().unwrap_or_default().to_owned();
        let bytes = field.bytes().await.map_err(|_| unreadable())?;
        if name == "photo" && !bytes.is_empty() {
            photo = Some(Upload {
                original_name: file_name,
                bytes: bytes.to_vec(),
                visibility: Visibility::Public,
            });
        }
    }
    Ok(photo)
}

/// `POST /api/v1/me/delete-code`: emails a code to confirm deleting an
/// account that has no password.
#[route(POST "./delete-code")]
pub async fn delete_code(cx: &Cx) -> Result<Response> {
    let result = async {
        let user = signed_in_user(cx).await?;
        state(cx)
            .accounts
            .send_code(&user.email, accept_language(cx))
            .await
            .map_err(api_error)
    }
    .await;
    match result {
        Ok(()) => no_store(cx, StatusCode::OK, CodeSentDto { sent: true }),
        Err(error) => error.into_response(cx),
    }
}

/// `POST /api/v1/me/delete` `{password}` or `{code}`: deletes the account and
/// its data, as the App Store and Google Play require.
#[route(POST "./delete")]
pub async fn delete(cx: &Cx, body: String) -> Result<Response> {
    let result = async {
        let user = signed_in_user(cx).await?;
        let body: DeleteBody = optional_json(&body)?;
        // Read before the account goes; deleted only once it has.
        let photo = photo_id(cx, &user).await?;
        state(cx)
            .accounts
            .delete_account(
                &user,
                body.password.as_deref(),
                body.code.as_deref(),
                accept_language(cx),
            )
            .await
            .map_err(api_error)?;
        if let Some(photo) = photo
            && let Err(error) = state(cx).files.delete(photo).await
        {
            tracing::warn!(%error, "could not delete a deleted account's photo");
        }
        state(cx).login_analytics.forget_app_user(&user.email).await;
        state(cx).rate_limits.forget_user(user.id).await;
        Ok::<_, ApiError>(())
    }
    .await;
    match result {
        Ok(()) => no_store(cx, StatusCode::OK, DeletedDto { deleted: true }),
        Err(error) => error.into_response(cx),
    }
}

/// These routes in `openapi.json`.
pub(crate) fn api_doc() -> Vec<Operation> {
    const PHOTO: &[Part] = &[Part {
        name: "photo",
        description: "PNG, JPEG or WebP, up to 5 MB.",
        file: true,
        required: true,
    }];
    let signed_in = |operation: Operation| operation.auth(Auth::Bearer);
    vec![
        signed_in(Operation::get("/api/v1/me", "me", "The profile").answers::<ProfileDto>(200)),
        signed_in(Operation::post("/api/v1/me/profile", "me", "Change the name")
            .describe("An empty or missing name clears it.")
            .json_body::<NameBody>()
            .answers::<ProfileDto>(200)),
        signed_in(Operation::post("/api/v1/me/photo", "me", "Replace the photo")
            .multipart(PHOTO)
            .answers::<ProfileDto>(200)
            .error(413, "`content_too_large`: over 5 MB")),
        signed_in(Operation::post("/api/v1/me/remove-photo", "me", "Remove the photo").answers::<ProfileDto>(200)),
        signed_in(Operation::post("/api/v1/me/password", "me", "Change or set the password")
            .describe("`currentPassword` is left out when the account has none. Other devices are signed out.")
            .json_body::<PasswordBody>()
            .answers::<ChangedDto>(200)),
        signed_in(Operation::post("/api/v1/me/email-code", "me", "Email a code to the new address")
            .json_body::<EmailBody>()
            .answers::<CodeSentDto>(200)
            .error(409, "`conflict`: another account uses that email")),
        signed_in(Operation::post("/api/v1/me/email", "me", "Move the account to the new address")
            .describe("With the code sent to the new address; the old address is told.")
            .json_body::<EmailBody>()
            .answers::<ProfileDto>(200)
            .error(409, "`conflict`: another account uses that email")),
        signed_in(Operation::post("/api/v1/me/delete-code", "me", "Email a code to confirm deleting")
            .describe("For accounts with no password.")
            .answers::<CodeSentDto>(200)),
        signed_in(Operation::post("/api/v1/me/delete", "me", "Delete the account and its data")
            .describe("With `password`, or `code` for accounts with no password. Required by the App Store and Google Play.")
            .json_body::<DeleteBody>()
            .answers::<DeletedDto>(200)),
    ]
}
