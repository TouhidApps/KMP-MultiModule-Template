//! `GET /admin/media/{media_id}`, `POST ./save` and `./delete`.
//!
//! One image: the picture, its facts, the address and Markdown to paste,
//! where it is used, the title and alt text form, and delete. An image in
//! use cannot be deleted: the page lists the places to change first.

use app_core::error::{AppError, FieldErrors};
use app_domain::media::{MediaEdit, MediaItem, MediaUse, UsedIn, permissions::MANAGE};
use topcoat::{
    Result,
    context::Cx,
    router::{content::Form, href, module_param, page, response::Response, route},
    view::{View, component, view},
};
use uuid::Uuid;

use super::index;
use crate::{
    app::admin::{
        banners::banner_id, faqs::faq_id, landing, legal::version_id, notices::notice_id,
        pages::page_id,
    },
    auth::{can, signed_in},
    http::{ResultExt, fragment, navigate, to_http},
    state::state,
    ui::{
        FormNotice, date_time, file_size, first_error, form_outcome, form_status, page_header,
        submit_button, text_field, textarea_field,
    },
};

module_param!(pub media_id: Uuid else not_found);

const READ_ONLY_INPUT: &str = "block w-full rounded-lg border-0 bg-slate-50 px-3 py-2 font-mono text-xs text-slate-700 ring-1 ring-slate-200 ring-inset";

#[page]
pub async fn show(cx: &Cx) -> Result<impl View> {
    let app = state(cx);
    let item = app.media.get(*media_id(cx)?).await.or_http()?;
    let uses = app.media.uses(&item).await.or_http()?;
    let can_manage = can(cx, MANAGE);
    let path = item.path();
    let full_url = format!("{}{path}", app.site.base_url);
    let markdown = item.markdown();
    let facts = [
        ("File", item.file.original_name.clone()),
        ("Type", item.format()),
        ("Size", file_size(item.file.size_bytes)),
        ("Dimensions", item.dimensions()),
        ("Uploaded", date_time(item.file.created_at)),
    ];
    let values = MediaEdit {
        title: item.title.clone(),
        alt_text: item.alt_text.clone(),
    };
    let errors = FieldErrors::new();

    Ok(view! {
        page_header(title: item.title.as_str(), subtitle: Some(item.file.original_name.as_str()),
            <a href=(href!(index)) class="inline-flex min-h-11 items-center text-sm font-medium text-slate-600 hover:text-slate-900 sm:min-h-0">"← Media library"</a>
        )
        <div class="grid gap-6 lg:grid-cols-[minmax(0,3fr)_minmax(0,2fr)]">
            <section class="flex min-h-64 items-center justify-center rounded-xl border border-slate-200 bg-slate-100 p-4">
                <img src=(path.as_str()) alt=(item.alt_text.as_str()) class="max-h-[32rem] max-w-full rounded object-contain">
            </section>
            <div class="space-y-6">
                <section class="rounded-xl border border-slate-200 bg-white p-4 shadow-sm sm:p-6">
                    <dl class="grid grid-cols-[auto_minmax(0,1fr)] gap-x-4 gap-y-2 text-sm">
                        for (label, value) in &facts {
                            if !value.is_empty() {
                                <dt class="text-slate-500">(*label)</dt>
                                <dd class="truncate text-slate-900" title=(value.as_str())>(value.as_str())</dd>
                            }
                        }
                    </dl>
                </section>
                <section class="space-y-3 rounded-xl border border-slate-200 bg-white p-4 shadow-sm sm:p-6">
                    copy_field(label: "Address for image fields", value: path.as_str())
                    copy_field(label: "Markdown for pages and FAQs", value: markdown.as_str())
                    copy_field(label: "Full URL", value: full_url.as_str())
                </section>
                where_used(uses: &uses)
            </div>
        </div>
        <div class="mt-6">
            media_form(item: &item, values: &values, errors: &errors, notice: FormNotice::None, read_only: !can_manage)
        </div>
        if can_manage {
            delete_section(item: &item, in_use: uses.len())
        }
    })
}

/// A labelled read-only input: select it and copy.
#[component]
async fn copy_field(cx: &Cx, label: &str, value: &str) -> Result<impl View> {
    let id = topcoat::view::element_id(cx);
    Ok(view! {
        <div>
            <label for=(&id) class="mb-1 block text-xs font-medium text-slate-600">(label)</label>
            <input id=(&id) readonly=(true) value=(value) class=(READ_ONLY_INPUT)>
        </div>
    })
}

#[component]
async fn where_used(cx: &Cx, uses: &[MediaUse]) -> Result<impl View> {
    let links: Vec<(String, &str, String)> = uses
        .iter()
        .map(|place| {
            (
                use_href(cx, place),
                place.used_in.label(),
                place.label.clone(),
            )
        })
        .collect();
    Ok(view! {
        <section class="rounded-xl border border-slate-200 bg-white p-4 shadow-sm sm:p-6">
            <h2 class="text-sm font-semibold text-slate-900">"Where it is used"</h2>
            if links.is_empty() {
                <p class="mt-2 text-sm text-slate-500">"Not used yet."</p>
            } else {
                <ul class="mt-2 space-y-1 text-sm">
                    for (url, kind, label) in &links {
                        <li>
                            <span class="text-slate-500">(*kind) ": "</span>
                            <a href=(url.as_str()) class="font-medium text-brand-700 hover:text-brand-800">
                                (if label.is_empty() { "(untitled)" } else { label.as_str() })
                            </a>
                        </li>
                    }
                </ul>
            }
        </section>
    })
}

/// The admin page of the content that uses an image.
fn use_href(cx: &Cx, place: &MediaUse) -> String {
    match place.used_in {
        UsedIn::Page => href!(page_id::edit, page_id: place.id).resolve(cx),
        UsedIn::Faq => href!(faq_id::edit, faq_id: place.id).resolve(cx),
        UsedIn::Legal => href!(version_id::show, version_id: place.id).resolve(cx),
        UsedIn::Notice => href!(notice_id::edit, notice_id: place.id).resolve(cx),
        UsedIn::Banner => href!(banner_id::edit, banner_id: place.id).resolve(cx),
        UsedIn::Landing => href!(landing::index).resolve(cx),
    }
}

#[component]
async fn media_form(
    cx: &Cx,
    item: &MediaItem,
    values: &MediaEdit,
    errors: &FieldErrors,
    notice: FormNotice,
    #[default] read_only: bool,
) -> Result<impl View> {
    let action = href!(save, media_id: item.id()).resolve(cx);
    Ok(view! {
        <form method="post" action=(action.as_str()) hx-post=(action.as_str()) hx-swap="outerHTML" class="space-y-4 rounded-xl border border-slate-200 bg-white p-4 shadow-sm sm:p-6">
            <input type="hidden" name="revision" value=(item.revision.to_string())>
            form_status(notice: &notice, errors: errors)
            <fieldset disabled=(read_only) class="space-y-4">
                text_field(label: "Title", name: "title", value: values.title.as_str(), required: true, error: first_error(errors, "title"), hint: Some("For finding it here. The app never shows it."))
                textarea_field(label: "Alt text", name: "alt_text", value: values.alt_text.as_str(), error: first_error(errors, "alt_text"), hint: Some("What the picture shows, for screen readers. Used in the Markdown above."))
                <div class="flex justify-end">
                    submit_button(label: "Save image", disabled: read_only)
                </div>
            </fieldset>
        </form>
    })
}

#[route(POST "./save")]
pub async fn save(cx: &Cx, Form(pairs): Form<Vec<(String, String)>>) -> Result<Response> {
    if !can(cx, MANAGE) {
        return Err(to_http(AppError::Forbidden));
    }
    let value = |name: &str| {
        pairs
            .iter()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value.clone())
            .unwrap_or_default()
    };
    let id = *media_id(cx)?;
    let revision = value("revision").parse().unwrap_or_default();
    let mut values = MediaEdit {
        title: value("title"),
        alt_text: value("alt_text"),
    };
    let actor = signed_in(cx).actor();
    let app = state(cx);
    let (item, errors, notice) = match app.media.update(&actor, id, revision, values.clone()).await
    {
        Ok(saved) => {
            values = MediaEdit {
                title: saved.title.clone(),
                alt_text: saved.alt_text.clone(),
            };
            (saved, FieldErrors::new(), FormNotice::Saved)
        }
        Err(error) => {
            let (errors, notice) = form_outcome(error)?;
            let mut current = app.media.get(id).await.or_http()?;
            // Keep the revision the admin started from, so a conflict stays one.
            current.revision = revision;
            (current, errors, notice)
        }
    };
    Box::pin(fragment(
        cx,
        view! { media_form(item: &item, values: &values, errors: &errors, notice: notice) },
    ))
    .await
}

#[route(POST "./delete")]
pub async fn delete(cx: &Cx) -> Result<Response> {
    let actor = signed_in(cx).actor();
    state(cx)
        .media
        .delete(&actor, *media_id(cx)?)
        .await
        .or_http()?;
    navigate(cx, &href!(index).resolve(cx))
}

#[component]
async fn delete_section(cx: &Cx, item: &MediaItem, in_use: usize) -> Result<impl View> {
    let url = href!(delete, media_id: item.id()).resolve(cx);
    let blocked = in_use > 0;
    Ok(view! {
        <section class="mt-10 rounded-xl border border-rose-200 bg-white p-4 sm:p-6">
            <h2 class="text-sm font-semibold text-rose-800">"Delete image"</h2>
            if blocked {
                <p class="mt-1 text-sm text-slate-600">(app_domain::media::in_use_message(in_use))</p>
            } else {
                <p class="mt-1 text-sm text-slate-600">"Nothing uses it. Its address stops working."</p>
                <form method="post" action=(url.as_str()) class="mt-4">
                    <button
                        type="submit"
                        hx-post=(url.as_str())
                        hx-confirm="Delete this image? This cannot be undone."
                        class="rounded-lg px-4 py-3 text-sm font-semibold text-rose-700 ring-1 ring-rose-200 hover:bg-rose-50 sm:py-2"
                    >"Delete image"</button>
                </form>
            }
        </section>
    })
}
