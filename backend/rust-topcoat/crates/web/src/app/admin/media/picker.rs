//! The media picker under image fields (`ui::media_picker`).
//!
//! - `GET /admin/media/picker?input=…&name=…&label=…&search=…`: a search box
//!   and the newest images, each a button.
//! - `GET /admin/media/picker/pick?…&path=…`: the field's input again, with
//!   the chosen image's path in it; htmx swaps it in by id.

use app_core::pagination::PageRequest;
use app_domain::{files::is_library_path, media::MediaFilter};
use serde::Serialize;
use topcoat::{
    Result,
    context::Cx,
    router::{error::bad_request, href, query_params, response::Response, route},
    view::view,
};

use super::index;
use crate::{
    http::{ResultExt, fragment},
    state::state,
    ui::picked_input,
};

/// Images shown at once; search finds the rest.
const PICKER_SIZE: u32 = 18;

/// Which input the picker fills, and what it searches.
#[query_params(error = bad_request)]
#[derive(Serialize, Clone)]
pub struct PickerQuery {
    /// The input's element id.
    pub input: String,
    /// The input's form name, such as `image_url[en]`.
    pub name: String,
    /// The input's accessible label.
    pub label: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub search: Option<String>,
    /// The chosen image (`pick` only).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
}

impl PickerQuery {
    #[must_use]
    pub fn for_input(input: &str, name: &str, label: &str) -> Self {
        Self {
            input: input.to_owned(),
            name: name.to_owned(),
            label: label.to_owned(),
            search: None,
            path: None,
        }
    }

    /// An id or name with anything but letters, digits, `-`, `_`, `[` and
    /// `]` could break out of the selector htmx targets.
    fn is_safe(&self) -> bool {
        let safe = |text: &str| {
            !text.is_empty()
                && text
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '[' | ']'))
        };
        safe(&self.input) && safe(&self.name)
    }
}

#[route(GET)]
pub async fn picker(cx: &Cx) -> Result<Response> {
    let query = query_params::<PickerQuery>(cx)?;
    if !query.is_safe() {
        return Err(bad_request("Not a picker field or library image.").into());
    }
    let filter = MediaFilter {
        search: query
            .search
            .as_deref()
            .map(str::trim)
            .filter(|search| !search.is_empty())
            .map(str::to_owned),
    };
    let page = state(cx)
        .media
        .list(
            &filter,
            &PageRequest::from_query(Some(PICKER_SIZE), None).or_http()?,
        )
        .await
        .or_http()?;
    let picker_url = href!(picker).resolve(cx);
    let target = format!("#{}", query.input);
    let search = query.search.clone().unwrap_or_default();
    let more = page.next_cursor.is_some();
    let tiles: Vec<(String, String, String)> = page
        .items
        .iter()
        .map(|item| {
            let url = href!(pick)
                .query(PickerQuery {
                    path: Some(item.path()),
                    search: None,
                    ..query.clone()
                })
                .resolve(cx);
            (item.path(), item.title.clone(), url)
        })
        .collect();

    Box::pin(fragment(
        cx,
        view! {
            <div class="mb-3 flex flex-wrap items-center gap-3">
                <input
                    type="search"
                    name="search"
                    form="media-picker-search-only"
                    value=(search.as_str())
                    placeholder="Search images"
                    aria-label="Search images"
                    hx-get=(picker_url.as_str())
                    hx-vals=(serde_json::json!({"input": query.input, "name": query.name, "label": query.label}).to_string())
                    hx-trigger="input changed delay:300ms, search"
                    hx-target="closest .picker-body"
                    class="block w-full max-w-xs rounded-lg border-0 px-3 py-2 text-sm shadow-sm ring-1 ring-slate-300 ring-inset focus:ring-2 focus:ring-brand-600"
                >
                <a href=(href!(index)) target="_blank" rel="noopener" class="text-xs font-medium text-brand-700 hover:text-brand-800">"Upload in the media library ↗"</a>
            </div>
            if tiles.is_empty() {
                <p class="text-sm text-slate-500">"No images found."</p>
            }
            <div class="grid grid-cols-3 gap-2 sm:grid-cols-6">
                for (path, title, url) in &tiles {
                    <button
                        type="button"
                        hx-get=(url.as_str())
                        hx-target=(target.as_str())
                        hx-swap="outerHTML"
                        title=(title.as_str())
                        class="flex aspect-square items-center justify-center overflow-hidden rounded-lg bg-white ring-1 ring-slate-200 hover:ring-2 hover:ring-brand-500 focus:ring-2 focus:ring-brand-600 focus:outline-none"
                    >
                        <img src=(path.as_str()) alt=(format!("Use {title}")) loading="lazy" class="max-h-full max-w-full object-contain">
                    </button>
                }
            </div>
            if more {
                <p class="mt-2 text-xs text-slate-500">"Showing the newest images. Search to find older ones."</p>
            }
        },
    ))
    .await
}

/// `GET /admin/media/picker/pick`: the input with the chosen path.
#[route(GET "./pick")]
pub async fn pick(cx: &Cx) -> Result<Response> {
    let query = query_params::<PickerQuery>(cx)?;
    let path = query.path.as_deref().unwrap_or_default();
    if !query.is_safe() || !is_library_path(path) {
        return Err(bad_request("Not a picker field or library image.").into());
    }
    fragment(
        cx,
        view! { picked_input(input_id: query.input.as_str(), name: query.name.as_str(), label: query.label.as_str(), value: path) },
    )
    .await
}
