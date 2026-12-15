//! `GET /admin/media/rows?search=…&cursor=…`: grid tiles for one page, plus
//! a trigger that loads the next page when it scrolls into view. Returned
//! without a layout.

use app_domain::media::MediaItem;
use topcoat::{
    Result,
    context::Cx,
    router::{href, query_params, response::Response, route},
    view::{View, component, view},
};

use super::{MediaQuery, PAGE_SIZE, media_id};
use crate::{
    http::{ResultExt, fragment},
    state::state,
    ui::file_size,
};

#[route(GET)]
pub async fn rows(cx: &Cx) -> Result<Response> {
    let query = query_params::<MediaQuery>(cx)?;
    fragment(cx, view! { media_tiles(query: &query) }).await
}

/// Tiles for one page. Shared by the page, the upload and this fragment.
#[component]
pub async fn media_tiles(cx: &Cx, query: &MediaQuery) -> Result<impl View> {
    let page = state(cx)
        .media
        .list(&query.filter(), &query.page(PAGE_SIZE)?)
        .await
        .or_http()?;
    let next_url = page.next_cursor.clone().map(|cursor| {
        href!(rows)
            .query(MediaQuery {
                cursor: Some(cursor),
                ..query.clone()
            })
            .resolve(cx)
    });
    let first_page = query.cursor.is_none();

    Ok(view! {
        if page.items.is_empty() && first_page {
            <p class="col-span-full rounded-xl border border-dashed border-slate-300 bg-white px-4 py-10 text-center text-sm text-slate-500">
                if query.filter().search.is_some() {
                    "No images match."
                } else {
                    "No images yet. Upload one above."
                }
            </p>
        }
        #[key(item.id().as_u128())]
        for item in &page.items {
            media_tile(item: item)
        }
        if let Some(next_url) = &next_url {
            <div class="col-span-full py-4 text-center text-sm text-slate-500" hx-get=(next_url.as_str()) hx-trigger="revealed" hx-swap="outerHTML">
                "Loading more…"
            </div>
        }
    })
}

#[component]
async fn media_tile(cx: &Cx, item: &MediaItem) -> Result<impl View> {
    let path = item.path();
    let details = [
        item.format(),
        item.dimensions(),
        file_size(item.file.size_bytes),
    ]
    .into_iter()
    .filter(|part| !part.is_empty())
    .collect::<Vec<_>>()
    .join(" · ");
    Ok(view! {
        <a href=(href!(media_id::show, media_id: item.id())) class="group block overflow-hidden rounded-xl border border-slate-200 bg-white shadow-sm hover:border-brand-300 hover:shadow">
            <div class="flex aspect-square items-center justify-center bg-slate-100">
                <img src=(path.as_str()) alt=(item.alt_text.as_str()) loading="lazy" decoding="async" class="max-h-full max-w-full object-contain">
            </div>
            <div class="p-2">
                <p class="truncate text-sm font-medium text-slate-900 group-hover:text-brand-700" title=(item.title.as_str())>(item.title.as_str())</p>
                <p class="truncate text-xs text-slate-500">(details.as_str())</p>
            </div>
        </a>
    })
}
