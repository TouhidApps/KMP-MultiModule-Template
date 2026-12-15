//! `GET /admin/media?search=sale`: the media library. Images uploaded once
//! and reused in pages, FAQs, notices and banners (and later pushes), newest
//! first, with search and infinite scroll (`media/rows.rs`).
//!
//! - `POST /admin/media/upload`: up to 10 images, 25 MB in all. Each one is
//!   added, found already in the library (same bytes), or refused with the
//!   reason. The grid refreshes in place.
//! - `media/media_id.rs`: one image: its address, Markdown, where it is
//!   used, title and alt text, delete.
//! - `media/picker.rs`: the picker under image fields elsewhere.

pub mod media_id;
pub mod picker;
pub mod rows;

use app_core::{error::AppError, pagination::PageRequest};
use app_domain::media::{
    MAX_FILES_PER_UPLOAD, MAX_UPLOAD_BYTES, MediaFilter, NewImage, UploadResult,
    permissions::{MANAGE, VIEW},
};
use serde::Serialize;
use topcoat::{
    Result,
    context::Cx,
    router::{
        BodyLimit, content::multipart::Multipart, href, page, query_params, response::Response,
        route,
    },
    view::{View, component, view},
};

use crate::{
    auth::{can, signed_in},
    http::{ResultExt, fragment, to_http},
    state::state,
    ui::{Tone, alert, page_header},
};

crate::auth::permission_layer!(VIEW);

/// This section in the sidebar ([`crate::modules`]).
pub const MODULE: crate::modules::WebModule = crate::modules::WebModule {
    key: "media",
    nav: &[crate::modules::NavEntry {
        label: "Media library",
        section: crate::modules::NavSection::Content,
        permission: Some(VIEW),
        href: |cx| topcoat::router::href!(index).resolve(cx),
        exact: false,
    }],
};

const PAGE_SIZE: u32 = 30;
/// The images the grid shows: anything the upload policy accepts.
const ACCEPT: &str = "image/png,image/jpeg,image/webp,image/gif";

/// Query string shared by the page and its tiles fragment.
#[query_params(error = bad_request)]
#[derive(Serialize, Clone, Default)]
pub struct MediaQuery {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub search: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cursor: Option<String>,
}

impl MediaQuery {
    #[must_use]
    pub fn filter(&self) -> MediaFilter {
        MediaFilter {
            search: self
                .search
                .as_deref()
                .map(str::trim)
                .filter(|search| !search.is_empty())
                .map(str::to_owned),
        }
    }

    pub fn page(&self, size: u32) -> Result<PageRequest> {
        PageRequest::from_query(Some(size), self.cursor.as_deref()).or_http()
    }
}

#[page]
pub async fn index(cx: &Cx) -> Result<impl View> {
    let query = query_params::<MediaQuery>(cx)?;
    let can_manage = can(cx, MANAGE);
    let rows_url = href!(rows::rows).resolve(cx);
    let search = query.search.clone().unwrap_or_default();

    Ok(view! {
        page_header(title: "Media library", subtitle: Some("Upload an image once, then use it in pages, FAQs, notices and banners."))
        if can_manage {
            upload_panel(results: &[], problem: None)
        }
        <form method="get" action=(href!(index)) class="mb-4" role="search">
            <label for="media-search" class="sr-only">"Search images"</label>
            <input
                id="media-search"
                type="search"
                name="search"
                value=(search.as_str())
                placeholder="Search by title or file name"
                hx-get=(rows_url.as_str())
                hx-trigger="input changed delay:300ms, search"
                hx-target="#media-grid"
                hx-swap="innerHTML"
                hx-push-url="false"
                class="block w-full max-w-md rounded-lg border-0 px-3 py-2.5 text-base shadow-sm ring-1 ring-slate-300 ring-inset placeholder:text-slate-400 focus:ring-2 focus:ring-brand-600 sm:py-2 sm:text-sm"
            >
        </form>
        <div id="media-grid" class="grid grid-cols-2 gap-3 sm:grid-cols-3 lg:grid-cols-4 xl:grid-cols-6">
            rows::media_tiles(query: &query)
        </div>
    })
}

/// The upload form, with the results of the last upload above it.
#[component]
async fn upload_panel(
    cx: &Cx,
    results: &[UploadResult],
    problem: Option<&str>,
) -> Result<impl View> {
    let url = href!(upload).resolve(cx);
    let hint = format!(
        "PNG, JPEG, WebP or GIF, up to 10 MB each; at most {MAX_FILES_PER_UPLOAD} files and {} MB at once. The same image twice is kept once.",
        MAX_UPLOAD_BYTES / (1024 * 1024)
    );
    let lines: Vec<(Tone, String)> = results.iter().map(result_line).collect();
    Ok(view! {
        <section id="media-upload" class="mb-6 rounded-xl border border-slate-200 bg-white p-4 shadow-sm sm:p-6">
            <form
                method="post"
                action=(url.as_str())
                enctype="multipart/form-data"
                hx-post=(url.as_str())
                hx-encoding="multipart/form-data"
                hx-target="#media-upload"
                hx-swap="outerHTML"
                class="flex flex-wrap items-end gap-3"
            >
                <div class="min-w-0 grow">
                    <label for="media-files" class="mb-1 block text-sm font-medium text-slate-700">"Upload images"</label>
                    <input
                        id="media-files"
                        type="file"
                        name="files"
                        accept=(ACCEPT)
                        multiple=(true)
                        required=(true)
                        class="block w-full text-sm text-slate-600 file:mr-3 file:rounded-lg file:border-0 file:bg-brand-50 file:px-4 file:py-2 file:text-sm file:font-semibold file:text-brand-700 hover:file:bg-brand-100"
                    >
                    <p class="mt-1 text-xs text-slate-500">(hint.as_str())</p>
                </div>
                <button type="submit" class="rounded-lg bg-brand-600 px-4 py-3 text-sm font-semibold text-white shadow-sm hover:bg-brand-700 sm:py-2">
                    "Upload"
                </button>
            </form>
            if let Some(problem) = problem {
                <div class="mt-4">alert(message: problem, tone: Tone::Danger)</div>
            }
            if !lines.is_empty() {
                <ul class="mt-4 space-y-2" aria-live="polite">
                    for (tone, line) in &lines {
                        <li>alert(message: line.as_str(), tone: *tone)</li>
                    }
                </ul>
            }
        </section>
    })
}

fn result_line(result: &UploadResult) -> (Tone, String) {
    match result {
        UploadResult::Added(item) => (
            Tone::Success,
            format!("Added “{}”.", item.file.original_name),
        ),
        UploadResult::AlreadyInLibrary { name, existing } => (
            Tone::Info,
            format!(
                "“{name}” is already in the library as “{}”.",
                existing.title
            ),
        ),
        UploadResult::Refused { name, problem } => {
            (Tone::Danger, format!("“{name}” was not added: {problem}"))
        }
    }
}

/// `POST /admin/media/upload`: the files of the `files` field.
#[route(POST "./upload", with(BodyLimit::max(MAX_UPLOAD_BYTES)))]
pub async fn upload(cx: &Cx, mut multipart: Multipart) -> Result<Response> {
    if !can(cx, MANAGE) {
        return Err(to_http(AppError::Forbidden));
    }
    let mut images = Vec::new();
    while let Some(field) = multipart.next_field().await? {
        if field.name() != Some("files") {
            continue;
        }
        let original_name = field.file_name().unwrap_or_default().to_owned();
        let bytes = field.bytes().await?;
        // A form with no file chosen still sends one empty part.
        if original_name.is_empty() && bytes.is_empty() {
            continue;
        }
        images.push(NewImage {
            original_name,
            bytes: bytes.to_vec(),
        });
    }
    let actor = signed_in(cx).actor();
    let (results, problem) = match state(cx).media.upload(&actor, images).await {
        Ok(results) => (results, None),
        Err(AppError::Validation(fields)) => {
            let message = fields
                .into_values()
                .flatten()
                .next()
                .unwrap_or_else(|| "Choose one or more images.".into());
            (Vec::new(), Some(message))
        }
        Err(error) => return Err(to_http(error)),
    };
    let query = MediaQuery::default();
    Box::pin(fragment(
        cx,
        view! {
            upload_panel(results: &results, problem: problem.as_deref())
            <div id="media-grid" hx-swap-oob="innerHTML">
                rows::media_tiles(query: &query)
            </div>
        },
    ))
    .await
}
