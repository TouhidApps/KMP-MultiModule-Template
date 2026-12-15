//! `GET /faqs/{faq_id}`, `POST ./save`, `./up`, `./down` and `./delete`.
//!
//! Saving keeps the admin on the page with a "Saved." notice. A save based
//! on an older revision (someone else saved meanwhile) is refused and the
//! admin's text stays in the form, so nothing is lost. Moving answers with
//! the list ([`super::faq_rows`]) for htmx to swap in.

use app_core::error::{AppError, FieldErrors};
use app_domain::faqs::{Faq, Move, permissions::MANAGE};
use topcoat::{
    Result,
    context::Cx,
    router::{content::Form, href, module_param, page, response::Response, route},
    view::{View, component, view},
};
use uuid::Uuid;

use super::{FaqValues, Notice, faq_form, faq_rows, form_outcome, index};
use crate::{
    auth::{can, signed_in},
    http::{ResultExt, fragment, navigate, to_http},
    state::state,
    ui::{date_time, page_header},
};

module_param!(pub faq_id: Uuid else not_found);

#[page]
pub async fn edit(cx: &Cx) -> Result<impl View> {
    let faq = state(cx).faqs.get(*faq_id(cx)?).await.or_http()?;
    let action = href!(save, faq_id: faq.id).resolve(cx);
    let values = FaqValues::from(&faq);
    let errors = FieldErrors::new();
    let can_manage = can(cx, MANAGE);
    let changed = format!("Changed {}", date_time(faq.updated_at));

    Ok(view! {
        page_header(title: "Edit FAQ", subtitle: Some(changed.as_str()))
        faq_form(action: action.as_str(), values: &values, errors: &errors, notice: Notice::None, submit_label: "Save FAQ", read_only: !can_manage)
        if can_manage {
            delete_section(faq: &faq)
        }
    })
}

#[route(POST "./save")]
pub async fn save(cx: &Cx, Form(pairs): Form<Vec<(String, String)>>) -> Result<Response> {
    if !can(cx, MANAGE) {
        return Err(to_http(AppError::Forbidden));
    }
    let id = *faq_id(cx)?;
    let mut values = FaqValues::from_pairs(&pairs);
    let actor = signed_in(cx).actor();
    let result = state(cx)
        .faqs
        .update(&actor, id, values.revision, values.to_input())
        .await;
    let (errors, notice) = match result {
        Ok(faq) => {
            values = FaqValues::from(&faq);
            (FieldErrors::new(), Notice::Saved)
        }
        Err(error) => form_outcome(error)?,
    };
    let action = href!(save, faq_id: id).resolve(cx);
    Box::pin(fragment(
        cx,
        view! { faq_form(action: action.as_str(), values: &values, errors: &errors, notice: notice, submit_label: "Save FAQ") },
    ))
    .await
}

#[route(POST "./up")]
pub async fn move_up(cx: &Cx) -> Result<Response> {
    move_faq(cx, Move::Up).await
}

#[route(POST "./down")]
pub async fn move_down(cx: &Cx) -> Result<Response> {
    move_faq(cx, Move::Down).await
}

async fn move_faq(cx: &Cx, direction: Move) -> Result<Response> {
    let actor = signed_in(cx).actor();
    let faqs = &state(cx).faqs;
    faqs.move_faq(&actor, *faq_id(cx)?, direction)
        .await
        .or_http()?;
    let list = faqs.list().await.or_http()?;
    Box::pin(fragment(cx, view! { faq_rows(faqs: list) })).await
}

#[route(POST "./delete")]
pub async fn delete(cx: &Cx) -> Result<Response> {
    let actor = signed_in(cx).actor();
    state(cx)
        .faqs
        .delete(&actor, *faq_id(cx)?)
        .await
        .or_http()?;
    navigate(cx, &href!(index).resolve(cx))
}

#[component]
async fn delete_section(cx: &Cx, faq: &Faq) -> Result<impl View> {
    let url = href!(delete, faq_id: faq.id).resolve(cx);
    Ok(view! {
        <section class="mt-10 rounded-xl border border-rose-200 bg-white p-4 sm:p-6">
            <h2 class="text-sm font-semibold text-rose-800">"Delete FAQ"</h2>
            <p class="mt-1 text-sm text-slate-600">"It disappears in every language. To hide it for a while, untick Shown instead."</p>
            <form method="post" action=(url.as_str()) class="mt-4">
                <button
                    type="submit"
                    hx-post=(url.as_str())
                    hx-confirm="Delete this FAQ in every language? This cannot be undone."
                    class="rounded-lg px-4 py-3 text-sm font-semibold text-rose-700 ring-1 ring-rose-200 hover:bg-rose-50 sm:py-2"
                >"Delete FAQ"</button>
            </form>
        </section>
    })
}
