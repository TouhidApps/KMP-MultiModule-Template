//! `GET /pages/{page_id}`, `POST ./save` and `POST ./delete`.
//!
//! Saving keeps the admin on the page with a "Saved." notice. A save based
//! on an older revision (someone else saved meanwhile) is refused and the
//! admin's text stays in the form, so nothing is lost.

use app_core::error::FieldErrors;
use app_domain::pages::{Page, permissions::MANAGE};
use topcoat::{
    Result,
    context::Cx,
    router::{content::Form, href, module_param, page, response::Response, route},
    view::{View, component, view},
};
use uuid::Uuid;

use super::{Notice, PageValues, form_outcome, index, page_form};
use crate::{
    app::_site::lang_or_slug::page_path,
    auth::{can, signed_in},
    http::{ResultExt, fragment, navigate, to_http},
    state::state,
    ui::{date_time, page_header},
};

module_param!(pub page_id: Uuid else not_found);

#[page]
pub async fn edit(cx: &Cx) -> Result<impl View> {
    let app = state(cx);
    let page = app.pages.get(*page_id(cx)?).await.or_http()?;
    let default = app.site.locales.default_locale().clone();
    let title = page.title.get(&default, &app.site.locales).to_owned();
    let path = page_path(cx, &page.slug, &default);
    let action = href!(save, page_id: page.id).resolve(cx);
    let values = PageValues::from(&page);
    let errors = FieldErrors::new();
    let can_manage = can(cx, MANAGE);
    let changed = format!("Changed {}", date_time(page.updated_at));

    Ok(view! {
        page_header(title: title.as_str(), subtitle: Some(changed.as_str()),
            if page.published {
                <a href=(path.as_str()) target="_blank" rel="noopener" class="inline-flex min-h-11 items-center font-mono text-sm text-brand-700 hover:underline sm:min-h-0">(path.as_str()) " ↗"</a>
            }
        )
        page_form(action: action.as_str(), values: &values, errors: &errors, notice: Notice::None, submit_label: "Save page", read_only: !can_manage)
        if can_manage {
            delete_section(page: &page)
        }
    })
}

#[route(POST "./save")]
pub async fn save(cx: &Cx, Form(pairs): Form<Vec<(String, String)>>) -> Result<Response> {
    if !can(cx, MANAGE) {
        return Err(to_http(app_core::error::AppError::Forbidden));
    }
    let id = *page_id(cx)?;
    let mut values = PageValues::from_pairs(&pairs);
    let actor = signed_in(cx).actor();
    let result = state(cx)
        .pages
        .update(&actor, id, values.revision, values.to_input())
        .await;
    let (errors, notice) = match result {
        Ok(page) => {
            values = PageValues::from(&page);
            (FieldErrors::new(), Notice::Saved)
        }
        Err(error) => form_outcome(error)?,
    };
    let action = href!(save, page_id: id).resolve(cx);
    Box::pin(fragment(
        cx,
        view! { page_form(action: action.as_str(), values: &values, errors: &errors, notice: notice, submit_label: "Save page") },
    ))
    .await
}

#[route(POST "./delete")]
pub async fn delete(cx: &Cx) -> Result<Response> {
    let actor = signed_in(cx).actor();
    state(cx)
        .pages
        .delete(&actor, *page_id(cx)?)
        .await
        .or_http()?;
    navigate(cx, &href!(index).resolve(cx))
}

#[component]
async fn delete_section(cx: &Cx, page: &Page) -> Result<impl View> {
    let url = href!(delete, page_id: page.id).resolve(cx);
    Ok(view! {
        <section class="mt-10 rounded-xl border border-rose-200 bg-white p-4 sm:p-6">
            <h2 class="text-sm font-semibold text-rose-800">"Delete page"</h2>
            <p class="mt-1 text-sm text-slate-600">"Its address stops working, in every language. To hide it for a while, untick Published instead."</p>
            <form method="post" action=(url.as_str()) class="mt-4">
                <button
                    type="submit"
                    hx-post=(url.as_str())
                    hx-confirm="Delete this page in every language? This cannot be undone."
                    class="rounded-lg px-4 py-3 text-sm font-semibold text-rose-700 ring-1 ring-rose-200 hover:bg-rose-50 sm:py-2"
                >"Delete page"</button>
            </form>
        </section>
    })
}
