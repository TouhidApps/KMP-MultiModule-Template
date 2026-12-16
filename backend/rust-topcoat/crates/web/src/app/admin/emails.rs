//! `GET /emails`: every email the server sends, with who gets it and when.
//!
//! - `emails/email_key.rs`: read or change one, preview it, send a test.
//!
//! Docs: `docs/features/emails.md`.

pub mod email_key;

use app_domain::emails::{EmailAudience, EmailTemplate, permissions::VIEW};
use topcoat::{
    Result,
    context::Cx,
    router::{href, page},
    view::{View, component, view},
};

use crate::{
    auth::signed_in,
    http::ResultExt,
    modules::{NavEntry, NavSection, WebModule},
    state::state,
    ui::{Column, PHONE_ONLY, SECONDARY_CELL, Tone, badge, data_table, date_time, page_header},
};

crate::auth::permission_layer!(VIEW);

/// This section in [`crate::modules::modules`].
pub const MODULE: WebModule = WebModule {
    key: "emails",
    nav: &[NavEntry {
        label: "Emails",
        section: NavSection::Engagement,
        permission: Some(VIEW),
        href: |cx| href!(index).resolve(cx),
        exact: false,
    }],
};

const HEADERS: [Column; 3] = [
    Column::main("Email"),
    Column::secondary("Languages"),
    Column::secondary("Last change"),
];

#[page]
pub async fn index(cx: &Cx) -> Result<impl View> {
    let actor = signed_in(cx).actor();
    let emails = state(cx).emails.list(&actor).await.or_http()?;
    Ok(view! {
        page_header(title: "Emails", subtitle: Some("The text of every email the server sends. Each has a built-in text that you can replace."))
        <div class="space-y-8">
            for audience in EmailAudience::ALL {
                <section>
                    <h2 class="mb-3 text-sm font-semibold text-slate-700">(audience.label())</h2>
                    data_table(columns: &HEADERS, body_id: audience_id(audience),
                        #[key(email.def.key)]
                        for email in emails.iter().filter(|email| email.def.audience == audience) {
                            email_row(email: email)
                        }
                    )
                </section>
            }
        </div>
    })
}

fn audience_id(audience: EmailAudience) -> &'static str {
    match audience {
        EmailAudience::AppUsers => "app-email-rows",
        EmailAudience::Admins => "admin-email-rows",
    }
}

#[component]
async fn email_row(cx: &Cx, email: &EmailTemplate) -> Result<impl View> {
    let languages = state(cx)
        .site
        .locales
        .all()
        .iter()
        .filter(|locale| email.body.exact(locale.as_str()).is_some())
        .map(app_core::locale::Locale::native_name)
        .collect::<Vec<_>>()
        .join(", ");
    let changed = email
        .updated_at
        .map_or_else(|| "Never".to_owned(), date_time);
    Ok(view! {
        <tr class="hover:bg-slate-50">
            <td class="px-4 py-3">
                <div class="flex flex-wrap items-center gap-2">
                    <a href=(href!(email_key::show, email_key: email.def.key.to_owned())) class="font-medium text-brand-600 hover:text-brand-700">(email.def.label)</a>
                    email_badges(email: email)
                </div>
                <p class="mt-0.5 text-sm text-slate-600">(email.def.description)</p>
                <p class=(format!("mt-1 text-xs text-slate-500 {PHONE_ONLY}"))>(languages.as_str()) " · changed: " (changed.as_str())</p>
            </td>
            <td class=(format!("px-4 py-3 text-sm text-slate-600 {SECONDARY_CELL}"))>(languages.as_str())</td>
            <td class=(format!("px-4 py-3 text-sm whitespace-nowrap text-slate-500 {SECONDARY_CELL}"))>(changed.as_str())</td>
        </tr>
    })
}

/// "Your text" or "Built-in", and on or off for optional emails.
#[component]
async fn email_badges(cx: &Cx, email: &EmailTemplate) -> Result<impl View> {
    Ok(view! {
        if email.customised {
            badge(label: "Your text", tone: Tone::Info)
        } else {
            badge(label: "Built-in", tone: Tone::Neutral)
        }
        if email.def.optional {
            if email.enabled {
                badge(label: "On", tone: Tone::Success)
            } else {
                badge(label: "Off", tone: Tone::Warning)
            }
        }
    })
}
