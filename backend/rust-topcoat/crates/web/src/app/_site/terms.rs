//! `GET /terms`: the terms of service.
//!
//! This is template text, not legal advice. Have it reviewed before going
//! live. While `APP_ENV=uat` the page says so.

use topcoat::{
    Result,
    context::Cx,
    router::page,
    view::{View, view},
};

use crate::{
    state::state,
    ui::{Seo, article, site_page},
};

#[page]
pub async fn page(cx: &Cx) -> Result<impl View> {
    let app_name = state(cx).site.app_name.as_str();
    let description = format!("The terms that apply when you use {app_name}.");
    let intro =
        format!("These terms apply when you use {app_name}. By using the app you agree to them.");

    Ok(view! {
        site_page(title: "Terms of service", seo: Seo { description: &description, path: "/terms", alternates: &[] },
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
