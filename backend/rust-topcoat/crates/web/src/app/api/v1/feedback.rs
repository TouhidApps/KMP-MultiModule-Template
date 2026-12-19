//! `POST /api/v1/feedback`: what a person writes in the app's feedback
//! screen, signed in or not. `multipart/form-data`, so one call carries the
//! text and the optional screenshot:
//!
//! | Part | |
//! |---|---|
//! | `category` | `bug`, `feature`, `question`, `complaint`, `praise` or `other` |
//! | `message` | 5 to 5000 characters |
//! | `email` | optional: where to answer |
//! | `platform`, `appVersion`, `build`, `osVersion`, `model`, `locale` | optional details of the phone |
//! | `screenshot` | optional file: PNG, JPEG or WebP, up to 5 MB |
//!
//! - `X-Installation-Id`: this install, as sent to `POST /api/v1/devices`.
//! - `Authorization: Bearer …` when signed in. An expired token is a `401`,
//!   so the app refreshes and sends again.
//! - Answers `201` with `{"id", "createdAt"}`; `422` with `fields`; `429`
//!   after 5 an hour from one sender or 20 from one address.
//!
//! Docs: `docs/features/feedback.md`.

use app_domain::feedback::{FeedbackDevice, FeedbackInput, FeedbackSource, Screenshot, Sender};
use chrono::SecondsFormat;
use schemars::JsonSchema;
use serde::Serialize;
use topcoat::{
    Result,
    context::Cx,
    router::{
        BodyLimit, StatusCode,
        content::multipart::Multipart,
        header::CONTENT_LENGTH,
        request::{client_ip, headers},
        response::{IntoResponse, Response},
        route,
    },
};

use super::{auth::no_store, me::signed_in_user};
use crate::openapi::{Auth, Operation, Part};
use crate::{
    http::{ApiError, api_error, api_error_with, bearer_token, installation_id},
    state::state,
};

/// A 5 MB screenshot and the texts.
const MAX_BODY_BYTES: usize = 6 * 1024 * 1024;

#[derive(Debug, Serialize, JsonSchema)]
#[schemars(rename = "FeedbackSent")]
#[serde(rename_all = "camelCase")]
struct SentDto {
    id: String,
    created_at: String,
}

#[route(POST, with(BodyLimit::max(MAX_BODY_BYTES)))]
pub async fn send(cx: &Cx, multipart: Option<Multipart>) -> Result<Response> {
    let result = async {
        // The sender first: a request that is refused anyway uploads nothing.
        let sender = Sender {
            user_id: match bearer_token(cx) {
                Some(_) => Some(signed_in_user(cx).await?.id),
                None => None,
            },
            installation_id: installation_id(cx)?,
            address: client_ip(cx).map(|ip| ip.to_string()),
        };
        if content_length(cx).is_some_and(|length| length > MAX_BODY_BYTES) {
            return Err(api_error_with(
                StatusCode::PAYLOAD_TOO_LARGE,
                "content_too_large",
                "The request is too large. A screenshot may have up to 5 MB.",
            ));
        }
        let (input, screenshot) = read_form(multipart.ok_or_else(unreadable)?).await?;
        state(cx)
            .feedback
            .send(FeedbackSource::App, &sender, input, screenshot)
            .await
            .map_err(api_error)
    }
    .await;
    match result {
        Ok(feedback) => no_store(
            cx,
            StatusCode::CREATED,
            SentDto {
                id: feedback.id.to_string(),
                created_at: feedback
                    .created_at
                    .to_rfc3339_opts(SecondsFormat::Secs, true),
            },
        ),
        Err(error) => error.into_response(cx),
    }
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

/// The known parts; others are skipped.
async fn read_form(
    mut multipart: Multipart,
) -> std::result::Result<(FeedbackInput, Option<Screenshot>), ApiError> {
    let mut input = FeedbackInput::default();
    let mut device = FeedbackDevice::default();
    let mut screenshot = None;
    while let Some(field) = multipart.next_field().await.map_err(|_| unreadable())? {
        let name = field.name().unwrap_or_default().to_owned();
        let file_name = field.file_name().unwrap_or_default().to_owned();
        let bytes = field.bytes().await.map_err(|_| unreadable())?;
        if name == "screenshot" {
            // An empty file input still sends one empty part.
            if !bytes.is_empty() {
                screenshot = Some(Screenshot {
                    original_name: file_name,
                    bytes: bytes.to_vec(),
                });
            }
            continue;
        }
        let text = String::from_utf8_lossy(&bytes).into_owned();
        match name.as_str() {
            "category" => input.category = text,
            "message" => input.message = text,
            "email" => input.email = text,
            "platform" => device.platform = text.trim().parse().ok(),
            "appVersion" => device.app_version = Some(text),
            "build" => device.build = text.trim().parse().ok(),
            "osVersion" => device.os_version = Some(text),
            "model" => device.model = Some(text),
            "locale" => device.locale = Some(text),
            _ => {}
        }
    }
    input.device = device;
    Ok((input, screenshot))
}

/// This route in `openapi.json`.
pub(crate) fn api_doc() -> Vec<Operation> {
    const fn text(name: &'static str, description: &'static str, required: bool) -> Part {
        Part {
            name,
            description,
            file: false,
            required,
        }
    }
    const PARTS: &[Part] = &[
        text(
            "category",
            "`bug`, `feature`, `question`, `complaint`, `praise` or `other`.",
            true,
        ),
        text("message", "5 to 5000 characters.", true),
        text("email", "Where to answer.", false),
        text("platform", "The phone's details.", false),
        text("appVersion", "The phone's details.", false),
        text("build", "The phone's details.", false),
        text("osVersion", "The phone's details.", false),
        text("model", "The phone's details.", false),
        text("locale", "The phone's details.", false),
        Part {
            name: "screenshot",
            description: "PNG, JPEG or WebP, up to 5 MB.",
            file: true,
            required: false,
        },
    ];
    vec![
        Operation::post(
            "/api/v1/feedback",
            "feedback",
            "Send feedback, with an optional screenshot",
        )
        .auth(Auth::OptionalBearer)
        .installation_id("This install.")
        .multipart(PARTS)
        .answers::<SentDto>(201)
        .error(413, "`content_too_large`: over 5 MB"),
    ]
}
