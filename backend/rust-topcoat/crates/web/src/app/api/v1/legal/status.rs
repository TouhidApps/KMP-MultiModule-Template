//! `GET /api/v1/legal/status?locale=bn` (bearer token): for each published
//! document, the version in effect and whether this user must accept it.
//! A document never published is left out. Never cached.

use schemars::JsonSchema;
use serde::Serialize;
use topcoat::{
    Result,
    context::Cx,
    router::{
        StatusCode, query_params,
        response::{IntoResponse, Response},
        route,
    },
};

use super::{
    doc_type::{LegalQuery, wanted_locale},
    legal_api_error,
};
use crate::openapi::{Auth, Operation};
use crate::{
    app::api::v1::{auth::no_store, me::signed_in_user},
    state::state,
    ui::legal_path,
};

#[derive(Debug, Serialize, JsonSchema)]
#[schemars(rename = "LegalStatusItem")]
#[serde(rename_all = "camelCase")]
struct ItemDto {
    #[serde(rename = "type")]
    doc_type: &'static str,
    current_id: String,
    current_version: u32,
    accepted_version: Option<u32>,
    must_accept: bool,
    title: String,
    change_summary: Option<String>,
    url: String,
}

#[derive(Debug, Serialize, JsonSchema)]
#[schemars(rename = "LegalStatus")]
struct StatusDto {
    items: Vec<ItemDto>,
}

#[route(GET)]
pub async fn legal_status(cx: &Cx) -> Result<Response> {
    let wanted = wanted_locale(cx, query_params::<LegalQuery>(cx)?);
    let user = match signed_in_user(cx).await {
        Ok(user) => user,
        Err(error) => return error.into_response(cx),
    };
    let app = state(cx);
    let items = match app.legal.status_for(user.id).await {
        Ok(items) => items,
        Err(error) => return legal_api_error(error).into_response(cx),
    };
    let locales = &app.site.locales;
    let items = items
        .into_iter()
        .map(|item| {
            let shown = app.legal.shown_locale(&item.current, &wanted);
            let summary = item.current.change_summary.get(&shown, locales);
            ItemDto {
                doc_type: item.doc_type.as_str(),
                current_id: item.current.id.to_string(),
                current_version: item.current.version,
                accepted_version: item.accepted_version,
                must_accept: item.must_accept,
                title: item.current.title.get(&shown, locales).to_owned(),
                change_summary: (!summary.is_empty()).then(|| summary.to_owned()),
                url: format!(
                    "{}{}",
                    app.site.base_url,
                    legal_path(cx, item.doc_type, &shown)
                ),
            }
        })
        .collect();
    no_store(cx, StatusCode::OK, StatusDto { items })
}

/// This route in `openapi.json`.
pub(crate) fn api_doc() -> Vec<Operation> {
    vec![
        Operation::get("/api/v1/legal/status", "legal", "What this user must accept")
            .describe("For each published document, the version in effect and whether the user must accept it. Never cached.")
            .auth(Auth::Bearer)
            .locale()
            .answers::<StatusDto>(200),
    ]
}
