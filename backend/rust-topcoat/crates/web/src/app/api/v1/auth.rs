//! `/api/v1/auth/*`: app users sign in to the KMP app.
//!
//! JSON in, the `{data, error}` envelope out. Signing in returns a short-lived
//! access token (send it as `Authorization: Bearer …`) and a refresh token
//! (exchange it at `./refresh` for a new pair; each works once). See
//! `docs/features/app-auth.md`.

use app_core::error::AppError;
use app_domain::{
    login_analytics::Method,
    users::{
        AppUser,
        account::{
            ACCESS_TOKEN_MINUTES, CODE_MINUTES, IdentityProvider, IssuedTokens,
            SIGN_UP_CLOSED_MESSAGE, SUSPENDED_MESSAGE, SignInMeta, SignUp,
        },
    },
};
use chrono::{DateTime, SecondsFormat, Utc};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use topcoat::{
    Result,
    context::Cx,
    router::{
        HeaderValue, StatusCode,
        header::CACHE_CONTROL,
        response::{IntoResponse, Response},
        route,
    },
};

use crate::openapi::Operation;
use crate::{
    http::{ApiError, Envelope, api_error, api_error_with, bearer_token, json_body},
    sign_in_log,
    state::state,
};

#[derive(Debug, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct UserDto {
    pub id: String,
    pub email: String,
    pub name: Option<String>,
    pub created_at: String,
}

impl From<&AppUser> for UserDto {
    fn from(user: &AppUser) -> Self {
        Self {
            id: user.id.to_string(),
            email: user.email.clone(),
            name: user.name.clone(),
            created_at: iso(user.created_at),
        }
    }
}

#[derive(Debug, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct TokensDto {
    access_token: String,
    refresh_token: String,
    token_type: &'static str,
    /// Seconds until the access token expires.
    expires_in: i64,
    access_expires_at: String,
    user: UserDto,
}

#[derive(Debug, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct CodeSentDto {
    sent: bool,
    expires_in_minutes: i64,
}

#[derive(Debug, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct SignedOutDto {
    signed_out: bool,
}

#[derive(Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
struct RegisterBody {
    email: String,
    password: String,
    name: Option<String>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
struct SignInBody {
    email: String,
    password: String,
}

#[derive(Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
struct EmailBody {
    email: String,
}

#[derive(Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
struct VerifyCodeBody {
    email: String,
    code: String,
}

#[derive(Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
struct ProviderBody {
    id_token: String,
    nonce: Option<String>,
    /// Apple gives the name to the app only on the first sign-in.
    name: Option<String>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
struct RefreshBody {
    refresh_token: String,
}

pub(crate) fn iso(at: DateTime<Utc>) -> String {
    at.to_rfc3339_opts(SecondsFormat::Secs, true)
}

/// Tokens are secrets: never cached by anything in between.
pub(crate) fn no_store<T: Serialize>(cx: &Cx, status: StatusCode, data: T) -> Result<Response> {
    (
        status,
        [(CACHE_CONTROL, HeaderValue::from_static("no-store"))],
        Envelope::data(data),
    )
        .into_response(cx)
}

/// Tokens are always freshly issued, so they have their full lifetime.
fn tokens_dto(tokens: &IssuedTokens) -> TokensDto {
    TokensDto {
        access_token: tokens.access_token.clone(),
        refresh_token: tokens.refresh_token.clone(),
        token_type: "Bearer",
        expires_in: ACCESS_TOKEN_MINUTES * 60,
        access_expires_at: iso(tokens.access_expires_at),
        user: UserDto::from(&tokens.user),
    }
}

/// The client's address and app, recorded in the user's sign-in history.
fn sign_in_meta(cx: &Cx) -> SignInMeta {
    SignInMeta::new(sign_in_log::address(cx), sign_in_log::user_agent(cx))
        .with_language(accept_language(cx))
}

/// The app's language, for emails: `Accept-Language`, or empty.
pub(crate) fn accept_language(cx: &Cx) -> &str {
    topcoat::router::request::headers(cx)
        .get(topcoat::router::header::ACCEPT_LANGUAGE)
        .and_then(|value| value.to_str().ok())
        .unwrap_or_default()
}

/// Sign-in failures with codes the app can act on.
fn sign_in_error(error: AppError, unauthorized: (&'static str, &str)) -> ApiError {
    match error {
        AppError::Unauthorized => {
            api_error_with(StatusCode::UNAUTHORIZED, unauthorized.0, unauthorized.1)
        }
        AppError::Forbidden => api_error_with(
            StatusCode::FORBIDDEN,
            "account_suspended",
            SUSPENDED_MESSAGE,
        ),
        other => account_error(other),
    }
}

/// `403 sign_up_closed` while an admin has turned off new sign-ups
/// (`users.sign_up`); every other error as usual.
fn account_error(error: AppError) -> ApiError {
    match error {
        AppError::Conflict(message) if message == SIGN_UP_CLOSED_MESSAGE => api_error_with(
            StatusCode::FORBIDDEN,
            "sign_up_closed",
            SIGN_UP_CLOSED_MESSAGE,
        ),
        other => api_error(other),
    }
}

fn issued(cx: &Cx, status: StatusCode, result: Result<IssuedTokens, ApiError>) -> Result<Response> {
    match result {
        Ok(tokens) => no_store(cx, status, tokens_dto(&tokens)),
        Err(error) => error.into_response(cx),
    }
}

const WRONG_PASSWORD: (&str, &str) = ("invalid_credentials", "The email or password is not right.");
const WRONG_CODE: (&str, &str) = (
    "invalid_code",
    "That code is not right or has expired. Ask for a new one.",
);

/// `POST /api/v1/auth/register` `{email, password, name?}` → `201` tokens.
#[route(POST "./register")]
pub async fn register(cx: &Cx, body: String) -> Result<Response> {
    let result = async {
        let body: RegisterBody = json_body(&body)?;
        let result = state(cx)
            .accounts
            .register(
                &SignUp {
                    email: &body.email,
                    password: &body.password,
                    name: body.name.as_deref(),
                },
                &sign_in_meta(cx),
            )
            .await;
        sign_in_log::app(cx, Method::Register, &body.email, &result).await;
        result.map_err(account_error)
    }
    .await;
    issued(cx, StatusCode::CREATED, result)
}

/// `POST /api/v1/auth/sign-in` `{email, password}` → tokens.
#[route(POST "./sign-in")]
pub async fn sign_in(cx: &Cx, body: String) -> Result<Response> {
    let result = async {
        let body: SignInBody = json_body(&body)?;
        let result = state(cx)
            .accounts
            .sign_in(&body.email, &body.password, &sign_in_meta(cx))
            .await;
        sign_in_log::app(cx, Method::Password, &body.email, &result).await;
        result.map_err(|error| sign_in_error(error, WRONG_PASSWORD))
    }
    .await;
    issued(cx, StatusCode::OK, result)
}

/// `POST /api/v1/auth/code` `{email}`: emails a 6-digit code, in the
/// language of `Accept-Language`. Same answer whether or not the account
/// exists.
#[route(POST "./code")]
pub async fn send_code(cx: &Cx, body: String) -> Result<Response> {
    let result = async {
        let body: EmailBody = json_body(&body)?;
        let result = state(cx)
            .accounts
            .send_code(&body.email, accept_language(cx))
            .await;
        sign_in_log::app_code_sent(cx, &body.email, &result).await;
        result.map_err(api_error)
    }
    .await;
    match result {
        Ok(()) => no_store(
            cx,
            StatusCode::OK,
            CodeSentDto {
                sent: true,
                expires_in_minutes: CODE_MINUTES,
            },
        ),
        Err(error) => error.into_response(cx),
    }
}

/// `POST /api/v1/auth/verify-code` `{email, code}` → tokens; creates the
/// account on first sign-in.
#[route(POST "./verify-code")]
pub async fn verify_code(cx: &Cx, body: String) -> Result<Response> {
    let result = async {
        let body: VerifyCodeBody = json_body(&body)?;
        let result = state(cx)
            .accounts
            .verify_code(&body.email, &body.code, &sign_in_meta(cx))
            .await;
        sign_in_log::app(cx, Method::EmailCode, &body.email, &result).await;
        result.map_err(|error| sign_in_error(error, WRONG_CODE))
    }
    .await;
    issued(cx, StatusCode::OK, result)
}

async fn with_provider(cx: &Cx, provider: IdentityProvider, body: &str) -> Result<Response> {
    let accounts = &state(cx).accounts;
    if !accounts.provider_enabled(provider) {
        return api_error_with(
            StatusCode::NOT_FOUND,
            "provider_disabled",
            &format!("{} sign-in is not set up on this server.", provider.label()),
        )
        .into_response(cx);
    }
    let result = async {
        let body: ProviderBody = json_body(body)?;
        let method = match provider {
            IdentityProvider::Google => Method::Google,
            IdentityProvider::Apple => Method::Apple,
        };
        let result = accounts
            .sign_in_with(
                provider,
                &body.id_token,
                body.nonce.as_deref(),
                body.name.as_deref(),
                &sign_in_meta(cx),
            )
            .await;
        sign_in_log::app(cx, method, "", &result).await;
        result.map_err(|error| {
            sign_in_error(
                error,
                (
                    "invalid_id_token",
                    "The sign-in with this provider could not be checked. Try again.",
                ),
            )
        })
    }
    .await;
    issued(cx, StatusCode::OK, result)
}

/// `POST /api/v1/auth/google` `{idToken, nonce?}` → tokens. `404
/// provider_disabled` unless `GOOGLE_CLIENT_IDS` is set.
#[route(POST "./google")]
pub async fn google(cx: &Cx, body: String) -> Result<Response> {
    with_provider(cx, IdentityProvider::Google, &body).await
}

/// `POST /api/v1/auth/apple` `{idToken, nonce?, name?}` → tokens. `404
/// provider_disabled` unless `APPLE_CLIENT_IDS` is set.
#[route(POST "./apple")]
pub async fn apple(cx: &Cx, body: String) -> Result<Response> {
    with_provider(cx, IdentityProvider::Apple, &body).await
}

/// `POST /api/v1/auth/refresh` `{refreshToken}` → a new pair. The old refresh
/// token stops working; using it again signs that sign-in out everywhere.
#[route(POST "./refresh")]
pub async fn refresh(cx: &Cx, body: String) -> Result<Response> {
    let result = async {
        let body: RefreshBody = json_body(&body)?;
        state(cx)
            .accounts
            .refresh(&body.refresh_token)
            .await
            .map_err(|error| {
                sign_in_error(
                    error,
                    (
                        "invalid_refresh_token",
                        "This sign-in has ended. Sign in again.",
                    ),
                )
            })
    }
    .await;
    issued(cx, StatusCode::OK, result)
}

/// `POST /api/v1/auth/sign-out` with the access token: ends this sign-in.
/// Always succeeds, so the app can clear its tokens either way.
#[route(POST "./sign-out")]
pub async fn sign_out(cx: &Cx) -> Result<Response> {
    if let Some(token) = bearer_token(cx)
        && let Err(error) = state(cx).accounts.sign_out(token).await
    {
        return api_error(error).into_response(cx);
    }
    no_store(cx, StatusCode::OK, SignedOutDto { signed_out: true })
}

/// These routes in `openapi.json`.
pub(crate) fn api_doc() -> Vec<Operation> {
    const SUSPENDED: &str = "`account_suspended`: an admin suspended the account";
    vec![
        Operation::post("/api/v1/auth/register", "auth", "Create an account with a password")
            .json_body::<RegisterBody>()
            .answers::<TokensDto>(201)
            .error(403, "`sign_up_closed`: an admin turned off new sign-ups")
            .error(409, "`conflict`: the email already has an account"),
        Operation::post("/api/v1/auth/sign-in", "auth", "Sign in with email and password")
            .json_body::<SignInBody>()
            .answers::<TokensDto>(200)
            .error(401, "`invalid_credentials`: the email or password is not right")
            .error(403, SUSPENDED),
        Operation::post("/api/v1/auth/code", "auth", "Email a 6-digit sign-in code")
            .describe("In the language of `Accept-Language`. The same answer whether or not the account exists.")
            .json_body::<EmailBody>()
            .answers::<CodeSentDto>(200),
        Operation::post("/api/v1/auth/verify-code", "auth", "Sign in with the emailed code")
            .describe("Creates the account on first sign-in.")
            .json_body::<VerifyCodeBody>()
            .answers::<TokensDto>(200)
            .error(401, "`invalid_code`: wrong or expired; ask for a new one")
            .error(403, SUSPENDED)
            .error(403, "`sign_up_closed`: an admin turned off new sign-ups"),
        Operation::post("/api/v1/auth/google", "auth", "Sign in with a Google ID token")
            .json_body::<ProviderBody>()
            .answers::<TokensDto>(200)
            .error(401, "`invalid_id_token`: the token is not valid for this app")
            .error(403, SUSPENDED)
            .error(404, "`provider_disabled`: `GOOGLE_CLIENT_IDS` is not set"),
        Operation::post("/api/v1/auth/apple", "auth", "Sign in with an Apple ID token")
            .json_body::<ProviderBody>()
            .answers::<TokensDto>(200)
            .error(401, "`invalid_id_token`: the token is not valid for this app")
            .error(403, SUSPENDED)
            .error(404, "`provider_disabled`: `APPLE_CLIENT_IDS` is not set"),
        Operation::post("/api/v1/auth/refresh", "auth", "Exchange the refresh token for a new pair")
            .describe("Each refresh token works once; using an old one again signs that sign-in out everywhere.")
            .json_body::<RefreshBody>()
            .answers::<TokensDto>(200)
            .error(401, "`invalid_refresh_token`: sign in again")
            .error(403, SUSPENDED),
        Operation::post("/api/v1/auth/sign-out", "auth", "End this sign-in")
            .describe("Send the access token. Always succeeds, so the app can clear its tokens either way.")
            .answers::<SignedOutDto>(200),
    ]
}
