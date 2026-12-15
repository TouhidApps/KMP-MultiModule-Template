//! `GET /users/export?q=&status=`: the user list as a CSV file, with the
//! same search and status filter as the page. Needs `users.export` and
//! writes an audit entry, because it hands out emails and names.

use app_domain::users::MAX_EXPORT_ROWS;
use chrono::SecondsFormat;
use topcoat::{
    Result,
    context::Cx,
    router::{
        HeaderName, HeaderValue,
        header::{CACHE_CONTROL, CONTENT_DISPOSITION, CONTENT_TYPE, X_CONTENT_TYPE_OPTIONS},
        query_params, route,
    },
};

use super::UsersQuery;
use crate::{
    auth::signed_in,
    http::{ResultExt, csv_document, push_row},
    state::state,
};

type CsvResponse = ([(HeaderName, HeaderValue); 4], Vec<u8>);

/// The columns, in order. Stable: spreadsheets and scripts rely on them.
pub const COLUMNS: [&str; 6] = [
    "id",
    "email",
    "name",
    "status",
    "joined_at",
    "last_sign_in_at",
];

#[route(GET)]
pub async fn export(cx: &Cx) -> Result<CsvResponse> {
    let query = query_params::<UsersQuery>(cx)?;
    let filter = query.filter()?;
    let actor = signed_in(cx).actor();
    let app = state(cx);
    let result = app.users.export(&actor, &filter).await.or_http()?;

    let mut csv = csv_document(&COLUMNS);
    let iso = |at: chrono::DateTime<chrono::Utc>| at.to_rfc3339_opts(SecondsFormat::Secs, true);
    for user in &result.users {
        let id = user.id.to_string();
        let joined = iso(user.created_at);
        let last = user.last_sign_in_at.map(iso).unwrap_or_default();
        push_row(
            &mut csv,
            [
                id.as_str(),
                user.email.as_str(),
                user.name.as_deref().unwrap_or_default(),
                user.status.as_str(),
                joined.as_str(),
                last.as_str(),
            ],
        );
    }
    if result.truncated {
        tracing::warn!(
            rows = MAX_EXPORT_ROWS,
            "user export cut at the row limit; narrow the filter"
        );
    }

    let today = chrono::Utc::now().format("%Y-%m-%d");
    let disposition = format!("attachment; filename=\"users-{today}.csv\"");
    Ok((
        [
            (
                CONTENT_TYPE,
                HeaderValue::from_static("text/csv; charset=utf-8"),
            ),
            (
                CONTENT_DISPOSITION,
                HeaderValue::from_str(&disposition).expect("ASCII file name"),
            ),
            (CACHE_CONTROL, HeaderValue::from_static("no-store")),
            (X_CONTENT_TYPE_OPTIONS, HeaderValue::from_static("nosniff")),
        ],
        csv.into_bytes(),
    ))
}
