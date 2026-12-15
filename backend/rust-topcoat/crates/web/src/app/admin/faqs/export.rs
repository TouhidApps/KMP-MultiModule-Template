//! `GET /faqs/export`: every FAQ as CSV, in order, in the format
//! `import.rs` reads: edit it in a spreadsheet and import it with
//! "Replace". Needs `faqs.view`.

use app_domain::faqs::import::columns;
use topcoat::{
    Result,
    context::Cx,
    router::{
        HeaderName, HeaderValue,
        header::{CACHE_CONTROL, CONTENT_DISPOSITION, CONTENT_TYPE, X_CONTENT_TYPE_OPTIONS},
        route,
    },
};

use crate::{
    http::{ResultExt, csv_document, push_row},
    state::state,
};

type CsvResponse = ([(HeaderName, HeaderValue); 4], Vec<u8>);

#[route(GET)]
pub async fn export(cx: &Cx) -> Result<CsvResponse> {
    let app = state(cx);
    let locales = &app.site.locales;
    let faqs = app.faqs.list().await.or_http()?;
    let header = columns(locales);
    let mut csv = csv_document(&header.iter().map(String::as_str).collect::<Vec<_>>());
    for faq in &faqs {
        let mut cells: Vec<&str> = Vec::with_capacity(header.len());
        for locale in locales.all() {
            cells.push(faq.question.exact(locale.as_str()).unwrap_or_default());
            cells.push(faq.answer.exact(locale.as_str()).unwrap_or_default());
        }
        cells.push(if faq.active { "yes" } else { "no" });
        push_row(&mut csv, cells);
    }

    let today = chrono::Utc::now().format("%Y-%m-%d");
    let disposition = format!("attachment; filename=\"faqs-{today}.csv\"");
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
