//! `/api/v1/me`: the signed-in app user (`Authorization: Bearer …`).

use app_core::error::AppError;
use app_domain::users::AppUser;
use serde::{Deserialize, Serialize};
use topcoat::{
    Result,
    context::Cx,
    router::{
        StatusCode,
        response::{IntoResponse, Response},
        route,
    },
};

use super::auth::{UserDto, accept_language, no_store};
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

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct DeleteBody {
    password: Option<String>,
    code: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct DeletedDto {
    deleted: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct CodeSentDto {
    sent: bool,
}

/// `GET /api/v1/me` → the user.
#[route(GET)]
pub async fn me(cx: &Cx) -> Result<Response> {
    match signed_in_user(cx).await {
        Ok(user) => no_store(cx, StatusCode::OK, UserDto::from(&user)),
        Err(error) => error.into_response(cx),
    }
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
        let body: DeleteBody = if body.trim().is_empty() {
            DeleteBody::default()
        } else {
            json_body(&body)?
        };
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
