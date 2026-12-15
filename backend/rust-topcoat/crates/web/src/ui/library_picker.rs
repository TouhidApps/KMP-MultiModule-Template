//! "Choose from the media library" under an image field.
//!
//! A closed `<details>`; opening it loads the newest images
//! (`GET /admin/media/picker`). Clicking one asks the server for the field's
//! input again with the image's path in it (`GET /admin/media/picker/pick`),
//! and htmx swaps it in by id. No JavaScript beyond htmx.
//!
//! Shown only to admins who may see the library (`media.view`).

use app_domain::media::permissions::VIEW;
use topcoat::{
    Result,
    context::Cx,
    router::href,
    view::{View, component, view},
};

use super::form::INPUT;
use crate::{
    app::{self, admin::media::picker::PickerQuery},
    auth::can,
};

#[component]
pub async fn media_picker(cx: &Cx, input_id: &str, name: &str, label: &str) -> Result<impl View> {
    let show = can(cx, VIEW);
    let url = href!(app::admin::media::picker::picker)
        .query(PickerQuery::for_input(input_id, name, label))
        .resolve(cx);
    Ok(view! {
        if show {
            <details class="group mt-2" hx-get=(url.as_str()) hx-trigger="toggle once" hx-target="find .picker-body">
                <summary class="inline-flex min-h-11 cursor-pointer list-none items-center gap-1 text-xs font-medium text-brand-700 hover:text-brand-800 sm:min-h-0">
                    <span class="group-open:hidden">"Choose from the media library"</span>
                    <span class="hidden group-open:inline">"Close the media library"</span>
                </summary>
                <div class="picker-body mt-2 rounded-lg border border-slate-200 bg-slate-50 p-3">
                    <p class="text-xs text-slate-500">"Loading images…"</p>
                </div>
            </details>
        }
    })
}

/// The image field's input with `value` in it, as the picker swaps it in.
#[component]
pub async fn picked_input(
    cx: &Cx,
    input_id: &str,
    name: &str,
    label: &str,
    value: &str,
) -> Result<impl View> {
    let class = format!("{INPUT} ring-emerald-400");
    Ok(view! {
        <input
            id=(input_id)
            name=(name)
            value=(value)
            dir="ltr"
            aria-label=(label)
            class=(class.as_str())
        >
    })
}
