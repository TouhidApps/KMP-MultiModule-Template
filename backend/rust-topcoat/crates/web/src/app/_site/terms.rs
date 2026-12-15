//! `GET /terms`: the terms of service, as published on `/admin/legal` (the version
//! in effect). `/terms/v/{version}` shows an older one; `/bn/terms` a
//! translation (`lang_or_slug/slug.rs`); `?view=app` hides the site frame.
//!
//! Until a version is published, [`builtin`] shows template text, so the
//! store listing's URL works from day one. It is not legal advice; while
//! `APP_ENV=uat` the page says so.

pub mod v;

use topcoat::{
    Result,
    context::Cx,
    router::page,
    view::{View, component, view},
};

use app_domain::legal::LegalDocType;

use super::lang_or_slug::in_app_view;
use crate::{
    state::state,
    ui::{Seo, article, legal_or_builtin, site_page},
};

#[page]
pub async fn page(cx: &Cx) -> Result<impl View> {
    let locale = state(cx).site.locales.default_locale().clone();
    let bare = in_app_view(cx)?;
    Ok(view! { legal_or_builtin(doc_type: LegalDocType::Terms, locale: locale, bare: bare) })
}

/// Template text, shown until a version is published on `/admin/legal`.
#[component]
pub async fn builtin(cx: &Cx, bare: bool) -> Result<impl View> {
    let app_name = state(cx).site.app_name.as_str();
    let description = format!("The terms that apply when you use {app_name}.");
    let intro =
        format!("These terms apply when you use {app_name}. By using the app you agree to them.");

    Ok(view! {
        site_page(title: "Terms of service", seo: Seo { description: &description, path: "/terms", alternates: &[] }, bare: bare,
            article(title: "Terms of service", updated: "Last updated: 1 January 2026",
                <p>(intro)</p>
                <h2>"Your account"</h2>
                <p>"Keep your sign-in details safe and tell us if you think someone else has used your account. You are responsible for what happens in your account."</p>
                <h2>"Acceptable use"</h2>
                <p>"Do not misuse the app: no breaking the law, harming other people, or trying to get around its security or limits."</p>
                <h2>"Updates and availability"</h2>
                <p>"We improve the app over time. Some updates may be required to keep using it, and the app may be unavailable during planned maintenance, which we announce in advance where we can."</p>
                <h2>"Ending your use"</h2>
                <p>"You can stop using the app at any time. We may suspend accounts that break these terms."</p>
                <h2>"Liability"</h2>
                <p>"The app is provided as is, to the extent the law allows."</p>
                <h2>"Changes"</h2>
                <p>"If we change these terms, we will update the date above and, for important changes, tell you in the app."</p>
            )
        )
    })
}
