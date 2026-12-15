//! `GET /privacy`: the privacy policy. App stores ask for this URL.
//!
//! This is template text, not legal advice. Have it reviewed for your app
//! and the countries you serve. While `APP_ENV=uat` the page says so.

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
    let description = format!("How {app_name} collects, uses and protects your information.");
    let intro = format!(
        "This policy explains what information {app_name} collects when you use the app \
         and the website, why we collect it, and the choices you have."
    );

    Ok(view! {
        site_page(title: "Privacy policy", seo: Seo { description: &description, path: "/privacy", alternates: &[] },
            article(title: "Privacy policy", updated: "Last updated: 1 January 2026",
                <p>(intro)</p>
                <h2>"Information we collect"</h2>
                <p>"Account details you give us, such as your name and email address; basic device information, such as the app version and platform; and usage information that helps us fix problems and improve the app."</p>
                <h2>"How we use it"</h2>
                <p>"To provide and secure your account, to show important notices such as required updates or planned maintenance, to answer your questions, and to improve the app."</p>
                <h2>"Sharing"</h2>
                <p>"We do not sell your information. We share it only with service providers that help us run the app (for example hosting and crash reporting), under contracts that protect it, or when the law requires it."</p>
                <h2>"How long we keep it"</h2>
                <p>"For as long as your account is active, and afterwards only as long as needed for legal or security reasons."</p>
                <h2>"Your choices"</h2>
                <p>"You can ask us to access, correct or delete your information, or close your account, at any time."</p>
                <h2>"Contact"</h2>
                <p>"Questions about this policy? Contact us using the details in the app's store listing."</p>
            )
        )
    })
}
