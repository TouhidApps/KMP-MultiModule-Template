//! `GET /banners/{banner_id}`, `POST ./save`, `./end` and `./delete`.
//!
//! The page shows the banner as the app does, its status and click count,
//! then the form. Saving keeps the admin on the page with "Saved."; a save
//! from an older revision is refused and the text stays in the form. "End
//! now" (live banners only) takes it out of the app at its next check.
//! Saves never change the click count.

use app_core::error::{AppError, FieldErrors};
use app_domain::banners::{Banner, BannerStatus, permissions::MANAGE};
use topcoat::{
    Result,
    context::Cx,
    router::{content::Form, href, module_param, page, response::Response, route},
    view::{View, component, view},
};
use uuid::Uuid;

use super::{BannerValues, banner_form, index};
use crate::{
    auth::{can, signed_in},
    http::{ResultExt, fragment, navigate, to_http},
    state::state,
    ui::{
        FormNotice, badge, banner_card, banner_link_text, form_outcome, page_header,
        schedule_dates, schedule_tone,
    },
};

module_param!(pub banner_id: Uuid else not_found);

#[page]
pub async fn edit(cx: &Cx) -> Result<impl View> {
    let app = state(cx);
    let banner = app.banners.get(*banner_id(cx)?).await.or_http()?;
    let locales = &app.site.locales;
    let default = locales.default_locale().clone();
    let status = banner.status(app.banners.now());
    let title = banner.title.get(&default, locales).to_owned();
    let image = banner.image_url.get(&default, locales).to_owned();
    let link_text = banner_link_text(banner.link.as_ref());
    let subtitle = format!(
        "{} · {} · {}",
        banner.placement.label(),
        schedule_dates(banner.starts_at, banner.ends_at),
        banner.platform_names()
    );
    let clicks = format!(
        "{} {}",
        banner.clicks,
        if banner.clicks == 1 {
            "click"
        } else {
            "clicks"
        }
    );
    let action = href!(save, banner_id: banner.id).resolve(cx);
    let values = BannerValues::from(&banner);
    let errors = FieldErrors::new();
    let can_manage = can(cx, MANAGE);

    Ok(view! {
        page_header(title: title.as_str(), subtitle: Some(subtitle.as_str()),
            <a href=(href!(index)) class="inline-flex min-h-11 items-center text-sm font-medium text-slate-600 hover:text-slate-900 sm:min-h-0">"← Banners"</a>
        )
        <section class="mb-6 flex flex-wrap items-start gap-6">
            banner_card(image_url: image.as_str(), title: title.as_str(), link_text: link_text.as_str(), lang: default.as_str())
            <div class="space-y-3">
                <p class="flex items-center gap-3">
                    badge(label: status.label(), tone: schedule_tone(status))
                    <span class="text-sm text-slate-600 tabular-nums">(clicks.as_str())</span>
                </p>
                if can_manage && status == BannerStatus::Live {
                    end_now(banner: &banner)
                }
            </div>
        </section>
        banner_form(action: action.as_str(), values: &values, errors: &errors, notice: FormNotice::None, submit_label: "Save banner", read_only: !can_manage)
        if can_manage {
            delete_section(banner: &banner)
        }
    })
}

#[route(POST "./save")]
pub async fn save(cx: &Cx, Form(pairs): Form<Vec<(String, String)>>) -> Result<Response> {
    if !can(cx, MANAGE) {
        return Err(to_http(AppError::Forbidden));
    }
    let id = *banner_id(cx)?;
    let mut values = BannerValues::from_pairs(&pairs);
    let actor = signed_in(cx).actor();
    let result = match values.to_input() {
        Ok(input) => {
            state(cx)
                .banners
                .update(&actor, id, values.revision, input)
                .await
        }
        Err(error) => Err(error),
    };
    let (errors, notice) = match result {
        Ok(saved) => {
            values = BannerValues::from(&saved);
            (FieldErrors::new(), FormNotice::Saved)
        }
        Err(error) => form_outcome(error)?,
    };
    let action = href!(save, banner_id: id).resolve(cx);
    Box::pin(fragment(
        cx,
        view! { banner_form(action: action.as_str(), values: &values, errors: &errors, notice: notice, submit_label: "Save banner") },
    ))
    .await
}

#[route(POST "./end")]
pub async fn end(cx: &Cx) -> Result<Response> {
    let actor = signed_in(cx).actor();
    let id = *banner_id(cx)?;
    state(cx).banners.end_now(&actor, id).await.or_http()?;
    navigate(cx, &href!(edit, banner_id: id).resolve(cx))
}

#[route(POST "./delete")]
pub async fn delete(cx: &Cx) -> Result<Response> {
    let actor = signed_in(cx).actor();
    state(cx)
        .banners
        .delete(&actor, *banner_id(cx)?)
        .await
        .or_http()?;
    navigate(cx, &href!(index).resolve(cx))
}

#[component]
async fn end_now(cx: &Cx, banner: &Banner) -> Result<impl View> {
    let url = href!(end, banner_id: banner.id).resolve(cx);
    Ok(view! {
        <form method="post" action=(url.as_str())>
            <button
                type="submit"
                hx-post=(url.as_str())
                hx-confirm="End this banner now? It leaves the app at its next check."
                class="rounded-lg bg-white px-4 py-3 text-sm font-semibold text-rose-700 ring-1 ring-rose-200 hover:bg-rose-50 sm:py-2"
            >"End now"</button>
        </form>
    })
}

#[component]
async fn delete_section(cx: &Cx, banner: &Banner) -> Result<impl View> {
    let url = href!(delete, banner_id: banner.id).resolve(cx);
    Ok(view! {
        <section class="mt-10 rounded-xl border border-rose-200 bg-white p-4 sm:p-6">
            <h2 class="text-sm font-semibold text-rose-800">"Delete banner"</h2>
            <p class="mt-1 text-sm text-slate-600">"This also deletes its click count. To keep it, end the banner instead."</p>
            <form method="post" action=(url.as_str()) class="mt-4">
                <button
                    type="submit"
                    hx-post=(url.as_str())
                    hx-confirm="Delete this banner and its click count? This cannot be undone."
                    class="rounded-lg px-4 py-3 text-sm font-semibold text-rose-700 ring-1 ring-rose-200 hover:bg-rose-50 sm:py-2"
                >"Delete banner"</button>
            </form>
        </section>
    })
}
