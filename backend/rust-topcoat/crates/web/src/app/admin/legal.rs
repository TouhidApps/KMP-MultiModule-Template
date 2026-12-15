//! `GET /legal`: the Privacy policy and Terms: the version in effect, the
//! next one, the draft, every published version and how many users
//! accepted each.
//!
//! - `POST /legal/drafts`: start a draft of one document.
//! - `POST /legal/preview`: render the draft's Markdown.
//! - `legal/version_id.rs`: edit, publish or delete a draft; read a
//!   published version.

pub mod version_id;

use std::collections::BTreeMap;

use app_domain::legal::{
    LegalDocType, LegalDocument,
    permissions::{EDIT, VIEW},
};
use serde::Deserialize;
use topcoat::{
    Result,
    context::Cx,
    router::{content::Form, href, page, response::Response, route},
    view::{View, component, view},
};
use uuid::Uuid;

use crate::{
    auth::{can, signed_in},
    http::{ResultExt, navigate, to_http},
    state::state,
    ui::{Tone, alert, badge, date_time, legal_path, page_header},
};

crate::auth::permission_layer!(VIEW);

/// This section in the sidebar ([`crate::modules`]).
pub const MODULE: crate::modules::WebModule = crate::modules::WebModule {
    key: "legal",
    nav: &[crate::modules::NavEntry {
        label: "Privacy and terms",
        section: crate::modules::NavSection::Content,
        permission: Some(VIEW),
        href: |cx| topcoat::router::href!(index).resolve(cx),
        exact: false,
    }],
};

const BUTTON: &str = "rounded-lg bg-brand-600 px-4 py-3 text-sm font-semibold text-white shadow-sm hover:bg-brand-700 sm:py-2";
const LINK_BUTTON: &str = "inline-block rounded-lg px-3 py-3 text-sm font-semibold ring-1 ring-slate-300 hover:bg-slate-50 sm:py-2 sm:text-xs";

#[page]
pub async fn index(cx: &Cx) -> Result<impl View> {
    let app = state(cx);
    let mut documents = Vec::new();
    for doc_type in LegalDocType::ALL {
        let document = app.legal.document(doc_type).await.or_http()?;
        let mut accepted: BTreeMap<Uuid, u64> = BTreeMap::new();
        for count in app.legal.acceptance_counts(doc_type).await.or_http()? {
            *accepted.entry(count.version_id).or_default() += count.count;
        }
        documents.push((document, accepted));
    }

    Ok(view! {
        page_header(
            title: "Privacy and terms",
            subtitle: Some("Every published version is kept as it was, so you can always show what a user accepted."),
        )
        <div class="space-y-8">
            #[key(document.doc_type.as_str())]
            for (document, accepted) in documents {
                document_card(document: document, accepted: accepted)
            }
        </div>
    })
}

#[component]
async fn document_card(
    cx: &Cx,
    document: LegalDocument,
    accepted: BTreeMap<Uuid, u64>,
) -> Result<impl View> {
    let app = state(cx);
    let now = app.legal.now();
    let doc_type = document.doc_type;
    let public = legal_path(cx, doc_type, app.site.locales.default_locale());
    let can_edit = can(cx, EDIT);
    let start = href!(start_draft).resolve(cx);
    let current_label = document
        .current
        .as_ref()
        .map(|current| format!("Version {} in effect", current.version));
    let upcoming_message = document.upcoming.as_ref().map(|upcoming| {
        format!(
            "Version {} takes effect on {}{}.",
            upcoming.version,
            upcoming.effective_at.map(date_time).unwrap_or_default(),
            if upcoming.requires_acceptance {
                "; users will be asked to accept it"
            } else {
                ""
            },
        )
    });

    Ok(view! {
        <section class="rounded-xl border border-slate-200 bg-white shadow-sm">
            <div class="flex flex-wrap items-start justify-between gap-4 border-b border-slate-100 p-4 sm:p-6">
                <div>
                    <h2 class="flex flex-wrap items-center gap-2 text-lg font-semibold">
                        (doc_type.label())
                        if let Some(label) = &current_label {
                            badge(label: label.as_str(), tone: Tone::Success)
                        } else {
                            badge(label: "Not published", tone: Tone::Warning)
                        }
                    </h2>
                    <a href=(public.as_str()) target="_blank" rel="noopener" class="font-mono text-xs text-brand-700 hover:underline">(public.as_str()) " ↗"</a>
                </div>
                if let Some(draft) = &document.draft {
                    <a href=(href!(version_id::show, version_id: draft.id)) class=(BUTTON)>(format!("Edit draft of version {}", draft.version))</a>
                } else if can_edit {
                    <form method="post" action=(start.as_str())>
                        <input type="hidden" name="doc_type" value=(doc_type.as_str())>
                        <button type="submit" class=(BUTTON)>"Start a draft"</button>
                    </form>
                }
            </div>
            <div class="space-y-3 p-4 sm:p-6">
                if document.current.is_none() {
                    alert(message: "The website shows the built-in template text until you publish a version. Start a draft from the template, fill in the placeholders, have it reviewed and publish it.", tone: Tone::Info)
                }
                if let Some(message) = &upcoming_message {
                    alert(message: message.as_str(), tone: Tone::Info)
                }
                if !document.published.is_empty() {
                    <div class="overflow-x-auto">
                        <table class="min-w-full divide-y divide-slate-200 text-sm">
                            <thead>
                                <tr class="text-left text-slate-600">
                                    <th scope="col" class="py-2 pr-4 font-semibold">"Version"</th>
                                    <th scope="col" class="py-2 pr-4 font-semibold">"In effect from"</th>
                                    <th scope="col" class="py-2 pr-4 font-semibold">"Consent"</th>
                                    <th scope="col" class="py-2 pr-4 font-semibold">"Accepted by"</th>
                                    <th scope="col" class="py-2"></th>
                                </tr>
                            </thead>
                            <tbody class="divide-y divide-slate-100">
                                #[key(version.id.as_u128())]
                                for version in &document.published {
                                    <tr>
                                        <td class="py-2 pr-4 font-medium">
                                            (version.version.to_string())
                                            if !version.is_in_effect(now) {
                                                " " badge(label: "Upcoming", tone: Tone::Info)
                                            } else if document.current.as_ref().is_some_and(|current| current.id == version.id) {
                                                " " badge(label: "Current", tone: Tone::Success)
                                            }
                                        </td>
                                        <td class="py-2 pr-4 whitespace-nowrap text-slate-600">(version.effective_at.map(date_time).unwrap_or_default())</td>
                                        <td class="py-2 pr-4 text-slate-600">
                                            if version.requires_acceptance { "Users must accept" } else { "Not asked again" }
                                        </td>
                                        <td class="py-2 pr-4 text-slate-600">(users(accepted.get(&version.id).copied().unwrap_or_default()))</td>
                                        <td class="py-2 text-right">
                                            <a href=(href!(version_id::show, version_id: version.id)) class=(LINK_BUTTON)>"View"</a>
                                        </td>
                                    </tr>
                                }
                            </tbody>
                        </table>
                    </div>
                }
            </div>
        </section>
    })
}

fn users(count: u64) -> String {
    if count == 1 {
        "1 user".to_owned()
    } else {
        format!("{count} users")
    }
}

#[derive(Debug, Deserialize)]
pub struct StartDraft {
    doc_type: String,
}

/// `POST /legal/drafts`: a draft from the newest text, or the template.
#[route(POST "./drafts")]
pub async fn start_draft(cx: &Cx, Form(form): Form<StartDraft>) -> Result<Response> {
    let doc_type = form.doc_type.parse::<LegalDocType>().map_err(to_http)?;
    let actor = signed_in(cx).actor();
    let draft = state(cx)
        .legal
        .create_draft(&actor, doc_type)
        .await
        .or_http()?;
    navigate(
        cx,
        &href!(version_id::show, version_id: draft.id).resolve(cx),
    )
}

/// `POST /legal/preview`: the draft's text, rendered per language.
#[route(POST "./preview")]
pub async fn preview(cx: &Cx, Form(pairs): Form<Vec<(String, String)>>) -> Result<Response> {
    crate::app::admin::pages::markdown_preview(cx, &pairs, "title", "body").await
}
