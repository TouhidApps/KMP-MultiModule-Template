//! `GET /notices/{notice_id}`, `POST ./save`, `./end` and `./delete`.
//!
//! The page shows the notice as the app does, then the form. Saving keeps
//! the admin on the page with "Saved."; a save from an older revision is
//! refused and the text stays in the form. "End now" (live notices only)
//! takes it out of the app at its next check.

use app_core::error::{AppError, FieldErrors};
use app_domain::notices::{Notice, NoticeStatus, permissions::MANAGE};
use topcoat::{
    Result,
    context::Cx,
    router::{content::Form, href, module_param, page, response::Response, route},
    view::{View, component, view},
};
use uuid::Uuid;

use super::{NoticeValues, index, notice_form, shows};
use crate::{
    auth::{can, signed_in},
    http::{ResultExt, fragment, navigate, to_http},
    state::state,
    ui::{FormNotice, badge, form_outcome, notice_card, page_header, schedule_tone},
};

module_param!(pub notice_id: Uuid else not_found);

#[page]
pub async fn edit(cx: &Cx) -> Result<impl View> {
    let app = state(cx);
    let notice = app.notices.get(*notice_id(cx)?).await.or_http()?;
    let locales = &app.site.locales;
    let default = locales.default_locale().clone();
    let status = notice.status(app.notices.now());
    let title = notice.title.get(&default, locales).to_owned();
    let body = notice.body.get(&default, locales).to_owned();
    let subtitle = format!("{} · {}", shows(&notice), notice.platform_names());
    let action = href!(save, notice_id: notice.id).resolve(cx);
    let values = NoticeValues::from(&notice);
    let errors = FieldErrors::new();
    let can_manage = can(cx, MANAGE);

    Ok(view! {
        page_header(title: title.as_str(), subtitle: Some(subtitle.as_str()),
            <a href=(href!(index)) class="inline-flex min-h-11 items-center text-sm font-medium text-slate-600 hover:text-slate-900 sm:min-h-0">"← Notices"</a>
        )
        <section class="mb-6 flex flex-wrap items-start gap-6">
            notice_card(severity: notice.severity, title: title.as_str(), body: body.as_str(), image_url: notice.image_url.as_deref(), lang: default.as_str())
            <div class="space-y-3">
                <p>badge(label: status.label(), tone: schedule_tone(status))</p>
                if can_manage && status == NoticeStatus::Live {
                    end_now(notice: &notice)
                }
            </div>
        </section>
        notice_form(action: action.as_str(), values: &values, errors: &errors, notice: FormNotice::None, submit_label: "Save notice", read_only: !can_manage)
        if can_manage {
            delete_section(notice: &notice)
        }
    })
}

#[route(POST "./save")]
pub async fn save(cx: &Cx, Form(pairs): Form<Vec<(String, String)>>) -> Result<Response> {
    if !can(cx, MANAGE) {
        return Err(to_http(AppError::Forbidden));
    }
    let id = *notice_id(cx)?;
    let mut values = NoticeValues::from_pairs(&pairs);
    let actor = signed_in(cx).actor();
    let result = match values.to_input() {
        Ok(input) => {
            state(cx)
                .notices
                .update(&actor, id, values.revision, input)
                .await
        }
        Err(error) => Err(error),
    };
    let (errors, notice) = match result {
        Ok(saved) => {
            values = NoticeValues::from(&saved);
            (FieldErrors::new(), FormNotice::Saved)
        }
        Err(error) => form_outcome(error)?,
    };
    let action = href!(save, notice_id: id).resolve(cx);
    Box::pin(fragment(
        cx,
        view! { notice_form(action: action.as_str(), values: &values, errors: &errors, notice: notice, submit_label: "Save notice") },
    ))
    .await
}

#[route(POST "./end")]
pub async fn end(cx: &Cx) -> Result<Response> {
    let actor = signed_in(cx).actor();
    let id = *notice_id(cx)?;
    state(cx).notices.end_now(&actor, id).await.or_http()?;
    navigate(cx, &href!(edit, notice_id: id).resolve(cx))
}

#[route(POST "./delete")]
pub async fn delete(cx: &Cx) -> Result<Response> {
    let actor = signed_in(cx).actor();
    state(cx)
        .notices
        .delete(&actor, *notice_id(cx)?)
        .await
        .or_http()?;
    navigate(cx, &href!(index).resolve(cx))
}

#[component]
async fn end_now(cx: &Cx, notice: &Notice) -> Result<impl View> {
    let url = href!(end, notice_id: notice.id).resolve(cx);
    Ok(view! {
        <form method="post" action=(url.as_str())>
            <button
                type="submit"
                hx-post=(url.as_str())
                hx-confirm="End this notice now? It leaves the app at its next check."
                class="rounded-lg bg-white px-4 py-3 text-sm font-semibold text-rose-700 ring-1 ring-rose-200 hover:bg-rose-50 sm:py-2"
            >"End now"</button>
        </form>
    })
}

#[component]
async fn delete_section(cx: &Cx, notice: &Notice) -> Result<impl View> {
    let url = href!(delete, notice_id: notice.id).resolve(cx);
    Ok(view! {
        <section class="mt-10 rounded-xl border border-rose-200 bg-white p-4 sm:p-6">
            <h2 class="text-sm font-semibold text-rose-800">"Delete notice"</h2>
            <p class="mt-1 text-sm text-slate-600">"To keep a record of what was shown, end it instead."</p>
            <form method="post" action=(url.as_str()) class="mt-4">
                <button
                    type="submit"
                    hx-post=(url.as_str())
                    hx-confirm="Delete this notice in every language? This cannot be undone."
                    class="rounded-lg px-4 py-3 text-sm font-semibold text-rose-700 ring-1 ring-rose-200 hover:bg-rose-50 sm:py-2"
                >"Delete notice"</button>
            </form>
        </section>
    })
}
