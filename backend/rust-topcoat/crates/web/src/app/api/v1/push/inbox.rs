//! The app's notification list and its badge.
//!
//! | Call | Answers `data` |
//! |---|---|
//! | `GET /api/v1/push/inbox?locale=bn` | `{"items": […], "unread": 3}`, the latest 30, newest first |
//! | `GET /api/v1/push/inbox/unread` | `{"unread": 3}` |
//! | `POST /api/v1/push/inbox/read` `{"pushIds": ["…"]}` (at most 50) | `{"unread": 2}` |
//! | `POST /api/v1/push/inbox/read-all` | `{"unread": 0}` |
//!
//! - `X-Installation-Id`: this install, as sent to `POST /api/v1/devices`.
//! - `Authorization: Bearer …` when signed in: adds the pushes sent to the
//!   user's other devices and the ones written to them alone. An expired
//!   token is a `401`, so the app refreshes and asks again.
//! - One of the two is needed (`422` otherwise).
//! - An item's `type`, `target`, `params` and `url` mean the same as in the
//!   push's data, so the list and the tray open the same things.
//!
//! Docs: `docs/features/push.md#inbox`.

use app_domain::push::{InboxItem, InboxReader, unread};
use chrono::SecondsFormat;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use topcoat::{
    Result,
    context::Cx,
    router::{
        StatusCode,
        header::ACCEPT_LANGUAGE,
        query_params,
        request::headers,
        response::{IntoResponse, Response},
        route,
    },
};
use uuid::Uuid;

use super::super::{auth::no_store, me::signed_in_user};
use crate::openapi::{Auth, Operation};
use crate::{
    http::{ApiError, absolute_image, api_error, bearer_token, installation_id, json_body},
    state::state,
};

#[query_params(error = bad_request)]
pub struct InboxQuery {
    locale: Option<String>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
struct ReadBody {
    push_ids: Vec<Uuid>,
}

#[derive(Debug, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
struct InboxItemDto {
    id: String,
    /// `default`, `deeplink`, `app_update` or `web_url`.
    #[serde(rename = "type")]
    kind: &'static str,
    title: String,
    body: String,
    image_url: Option<String>,
    /// The app page (`deeplink` only).
    target: Option<String>,
    /// The page's parameters, `{"id": "42"}`; `{}` when it has none.
    params: serde_json::Value,
    /// `web_url` only.
    url: Option<String>,
    sent_at: String,
    read_at: Option<String>,
}

#[derive(Debug, Serialize, JsonSchema)]
struct InboxDto {
    items: Vec<InboxItemDto>,
    unread: usize,
}

#[derive(Debug, Serialize, JsonSchema)]
struct UnreadDto {
    unread: usize,
}

/// Who asks: the install from its header, the user from the access token.
async fn reader(cx: &Cx) -> std::result::Result<InboxReader, ApiError> {
    let installation_id = installation_id(cx)?;
    let user_id = match bearer_token(cx) {
        Some(_) => Some(signed_in_user(cx).await?.id),
        None => None,
    };
    Ok(InboxReader {
        installation_id,
        user_id,
    })
}

fn to_dto(cx: &Cx, item: &InboxItem, wanted: &str) -> InboxItemDto {
    let site = &state(cx).site;
    let locale = site.locales.negotiate(wanted);
    let data = item.action.data();
    let value = |name: &str| {
        data.iter()
            .find(|(key, _)| *key == name)
            .map(|(_, value)| value.clone())
    };
    InboxItemDto {
        id: item.push_id.to_string(),
        kind: item.action.kind(),
        title: item.title.get(locale, &site.locales).to_owned(),
        body: item.body.get(locale, &site.locales).to_owned(),
        image_url: item
            .image_url
            .as_deref()
            .map(|url| absolute_image(&site.base_url, url)),
        target: value("target"),
        params: value("params")
            .and_then(|json| serde_json::from_str(&json).ok())
            .unwrap_or_else(|| serde_json::json!({})),
        url: value("url"),
        sent_at: item.sent_at.to_rfc3339_opts(SecondsFormat::Secs, true),
        read_at: item
            .read_at
            .map(|at| at.to_rfc3339_opts(SecondsFormat::Secs, true)),
    }
}

/// The new unread count, or the error.
fn answer(cx: &Cx, result: std::result::Result<usize, ApiError>) -> Result<Response> {
    match result {
        Ok(unread) => no_store(cx, StatusCode::OK, UnreadDto { unread }),
        Err(error) => error.into_response(cx),
    }
}

#[route(GET)]
pub async fn list(cx: &Cx) -> Result<Response> {
    let wanted = query_params::<InboxQuery>(cx)?
        .locale
        .clone()
        .unwrap_or_else(|| {
            headers(cx)
                .get(ACCEPT_LANGUAGE)
                .and_then(|value| value.to_str().ok())
                .unwrap_or_default()
                .to_owned()
        });
    let result = async {
        let reader = reader(cx).await?;
        state(cx).push.inbox(&reader).await.map_err(api_error)
    }
    .await;
    match result {
        Ok(items) => no_store(
            cx,
            StatusCode::OK,
            InboxDto {
                unread: unread(&items),
                items: items.iter().map(|item| to_dto(cx, item, &wanted)).collect(),
            },
        ),
        Err(error) => error.into_response(cx),
    }
}

#[route(GET "./unread")]
pub async fn count_unread(cx: &Cx) -> Result<Response> {
    let result = async {
        let reader = reader(cx).await?;
        let items = state(cx).push.inbox(&reader).await.map_err(api_error)?;
        Ok(unread(&items))
    }
    .await;
    answer(cx, result)
}

#[route(POST "./read")]
pub async fn read(cx: &Cx, body: String) -> Result<Response> {
    let result = async {
        let body: ReadBody = json_body(&body)?;
        let reader = reader(cx).await?;
        state(cx)
            .push
            .mark_read(&reader, &body.push_ids)
            .await
            .map_err(api_error)
    }
    .await;
    answer(cx, result)
}

#[route(POST "./read-all")]
pub async fn read_all(cx: &Cx) -> Result<Response> {
    let result = async {
        let reader = reader(cx).await?;
        state(cx)
            .push
            .mark_all_read(&reader)
            .await
            .map_err(api_error)
    }
    .await;
    answer(cx, result)
}

/// These routes in `openapi.json`.
pub(crate) fn api_doc() -> Vec<Operation> {
    const WHO: &str = "This install. This header, the access token or both are needed.";
    const NEITHER: &str = "`validation_error`: neither `X-Installation-Id` nor an access token";
    let inbox = |operation: Operation| {
        operation
            .auth(Auth::OptionalBearer)
            .installation_id(WHO)
            .error(422, NEITHER)
    };
    vec![
        inbox(Operation::get("/api/v1/push/inbox", "push", "The notification list")
            .describe("The latest 30, newest first, with the unread count. Signed in, it adds the pushes sent to the user's other devices.")
            .locale()
            .answers::<InboxDto>(200)),
        inbox(Operation::get("/api/v1/push/inbox/unread", "push", "The unread count, for the badge").answers::<UnreadDto>(200)),
        inbox(Operation::post("/api/v1/push/inbox/read", "push", "Mark pushes read")
            .describe("At most 50 ids. Answers the new unread count.")
            .json_body::<ReadBody>()
            .answers::<UnreadDto>(200)),
        inbox(Operation::post("/api/v1/push/inbox/read-all", "push", "Mark every push read").answers::<UnreadDto>(200)),
    ]
}
