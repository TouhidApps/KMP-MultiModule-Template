//! `GET /pages`: the site's pages (About, help, …), drafts included.
//!
//! - `pages/new.rs`: create a page.
//! - `pages/page_id.rs`: edit, publish or delete one.
//! - `POST /pages/preview`: the form's Markdown, rendered as on the site.
//!
//! Pages are written in Markdown (`app_domain::shared::check_markdown`), one
//! text per language, and shown at `/{slug}` and `/{language}/{slug}`.

pub mod new;
pub mod page_id;

use app_core::{
    error::{AppError, FieldErrors},
    locale::Localized,
};
use app_domain::pages::{
    MAX_PAGES, Page, PageInput,
    permissions::{MANAGE, VIEW},
};
use topcoat::{
    Result,
    context::Cx,
    router::{content::Form, href, page, response::Response, route},
    view::{View, component, view},
};

use crate::{
    app::_site::lang_or_slug::page_path,
    auth::can,
    http::{ResultExt, fragment, to_http},
    state::state,
    ui::{
        Column, PHONE_ONLY, SECONDARY_CELL, Tone, alert, badge, checkbox_field, data_table,
        date_time, empty_state, first_error, localized_field, page_header, prose, submit_button,
        text_field,
    },
};

crate::auth::permission_layer!(VIEW);

/// This section in the sidebar ([`crate::modules`]).
pub const MODULE: crate::modules::WebModule = crate::modules::WebModule {
    key: "pages",
    nav: &[crate::modules::NavEntry {
        label: "Pages",
        section: crate::modules::NavSection::Content,
        permission: Some(VIEW),
        href: |cx| topcoat::router::href!(index).resolve(cx),
        exact: false,
    }],
};

const HEADERS: [Column; 4] = [
    Column::main("Page"),
    Column::secondary("Languages"),
    Column::secondary("Updated"),
    Column::main(""),
];

const BUTTON: &str = "rounded-lg bg-brand-600 px-4 py-3 text-sm font-semibold text-white shadow-sm hover:bg-brand-700 sm:py-2";
const ROW_BUTTON: &str = "inline-block rounded-lg px-3 py-3 text-sm font-semibold ring-1 ring-slate-300 hover:bg-slate-50 sm:py-2 sm:text-xs";

#[page]
pub async fn index(cx: &Cx) -> Result<impl View> {
    let app = state(cx);
    let pages = app.pages.list().await.or_http()?;
    let default = app.site.locales.default_locale().clone();
    let can_manage = can(cx, MANAGE);
    let subtitle =
        format!("About, help and other pages, on the website and in the app. Up to {MAX_PAGES}.");

    Ok(view! {
        page_header(title: "Pages", subtitle: Some(subtitle.as_str()),
            if can_manage {
                <a href=(href!(new::page)) class=(BUTTON)>"New page"</a>
            }
        )
        if pages.is_empty() {
            empty_state(title: "No pages yet", message: "Create an About page, a help page or anything else people should be able to read.")
        } else {
            data_table(columns: &HEADERS, body_id: "page-rows",
                #[key(summary.id.as_u128())]
                for summary in &pages {
                    let path = page_path(cx, &summary.slug, &default);
                    let languages = language_names(cx, &summary.languages);
                    <tr class="hover:bg-slate-50">
                        <td class="px-4 py-3">
                            <p class="flex flex-wrap items-center gap-2 font-medium">
                                (summary.title.get(&default, &app.site.locales))
                                if summary.published {
                                    badge(label: "Published", tone: Tone::Success)
                                } else {
                                    badge(label: "Draft")
                                }
                            </p>
                            <p class="font-mono text-xs text-slate-500">(path.as_str())</p>
                            <p class=(format!("mt-1 text-xs text-slate-500 {PHONE_ONLY}"))>
                                (languages.as_str()) " · " (date_time(summary.updated_at))
                            </p>
                        </td>
                        <td class=(format!("px-4 py-3 text-slate-600 {SECONDARY_CELL}"))>(languages.as_str())</td>
                        <td class=(format!("px-4 py-3 whitespace-nowrap text-slate-600 {SECONDARY_CELL}"))>(date_time(summary.updated_at))</td>
                        <td class="px-4 py-3 text-right whitespace-nowrap">
                            if summary.published {
                                <a href=(path.as_str()) target="_blank" rel="noopener" class=(format!("{ROW_BUTTON} mr-2"))>"Open"</a>
                            }
                            <a href=(href!(page_id::edit, page_id: summary.id)) class=(ROW_BUTTON)>
                                if can_manage { "Edit" } else { "View" }
                            </a>
                        </td>
                    </tr>
                }
            )
        }
    })
}

/// "English, বাংলা" in the order of `LOCALES`.
fn language_names(cx: &Cx, codes: &[String]) -> String {
    state(cx)
        .site
        .locales
        .all()
        .iter()
        .filter(|locale| codes.iter().any(|code| code == locale.as_str()))
        .map(|locale| locale.native_name().to_owned())
        .collect::<Vec<_>>()
        .join(", ")
}

/// The form values, kept as typed so a failed submit shows them again.
#[derive(Debug, Clone, Default)]
pub struct PageValues {
    pub slug: String,
    pub title: Localized,
    pub description: Localized,
    pub body: Localized,
    pub published: bool,
    /// The revision the admin started from (edit only).
    pub revision: u32,
}

impl PageValues {
    /// Reads the urlencoded pairs; translated fields come as `title[en]`.
    #[must_use]
    pub fn from_pairs(pairs: &[(String, String)]) -> Self {
        let value = |name: &str| {
            pairs
                .iter()
                .find(|(key, _)| key == name)
                .map(|(_, value)| value.clone())
        };
        Self {
            slug: value("slug").unwrap_or_default(),
            title: Localized::from_form("title", pairs).unwrap_or_default(),
            description: Localized::from_form("description", pairs).unwrap_or_default(),
            body: Localized::from_form("body", pairs).unwrap_or_default(),
            published: value("published").as_deref() == Some("true"),
            revision: value("revision")
                .and_then(|raw| raw.parse().ok())
                .unwrap_or_default(),
        }
    }

    #[must_use]
    pub fn to_input(&self) -> PageInput {
        PageInput {
            slug: self.slug.clone(),
            title: self.title.clone(),
            description: self.description.clone(),
            body: self.body.clone(),
            published: self.published,
        }
    }
}

impl From<&Page> for PageValues {
    fn from(page: &Page) -> Self {
        Self {
            slug: page.slug.clone(),
            title: page.title.clone(),
            description: page.description.clone(),
            body: page.body.clone(),
            published: page.published,
            revision: page.revision,
        }
    }
}

/// What the form shows above its fields after a submit.
#[derive(Debug, Default)]
pub enum Notice {
    #[default]
    None,
    Saved,
    /// Not a field problem: someone else saved, or the page limit.
    Problem(String),
}

/// Field errors stay in the form, a conflict becomes a notice, anything
/// else an HTTP error.
pub fn form_outcome(error: AppError) -> Result<(FieldErrors, Notice)> {
    match error {
        AppError::Validation(fields) => Ok((fields, Notice::None)),
        AppError::Conflict(message) => Ok((FieldErrors::new(), Notice::Problem(message))),
        other => Err(to_http(other)),
    }
}

const MARKDOWN_HINT: &str = "Markdown: ## and ### headings, - lists, **bold**, *italic*, [links](https://…), mailto: and /about links. No HTML or images.";

#[component]
pub async fn page_form(
    cx: &Cx,
    action: &str,
    values: &PageValues,
    errors: &FieldErrors,
    notice: Notice,
    submit_label: &str,
    #[default] read_only: bool,
) -> Result<impl View> {
    let locales = &state(cx).site.locales;
    let preview_url = href!(preview).resolve(cx);
    let has_errors = !errors.is_empty();

    Ok(view! {
        <form method="post" action=(action) hx-post=(action) hx-swap="outerHTML" class="space-y-6">
            <input type="hidden" name="revision" value=(values.revision.to_string())>
            match &notice {
                Notice::Saved => alert(message: "Saved.", tone: Tone::Success),
                Notice::Problem(message) => alert(message: message.as_str(), tone: Tone::Danger),
                Notice::None => {
                    if has_errors {
                        alert(message: "Check the fields marked in red; a red dot marks a language with a problem.", tone: Tone::Danger)
                    }
                }
            }
            <fieldset disabled=(read_only) class="space-y-6">
                <div class="grid gap-4 rounded-xl border border-slate-200 bg-white p-4 shadow-sm sm:p-6">
                    text_field(label: "Address", name: "slug", value: values.slug.as_str(), required: true, error: first_error(errors, "slug"), hint: Some("The end of the page's URL, such as about for /about. Lower-case letters, digits and dashes."))
                    localized_field(label: "Title", name: "title", locales: locales, value: &values.title, errors: errors, required: true)
                    localized_field(label: "Description", name: "description", locales: locales, value: &values.description, errors: errors, multiline: true, rows: Some(2), hint: Some("One or two sentences for search results and link previews. Optional."))
                </div>
                <div class="grid gap-4 rounded-xl border border-slate-200 bg-white p-4 shadow-sm sm:p-6">
                    localized_field(label: "Text", name: "body", locales: locales, value: &values.body, errors: errors, multiline: true, required: true, rows: Some(16), hint: Some(MARKDOWN_HINT))
                    <div class="flex flex-wrap items-center gap-3">
                        <button
                            type="button"
                            hx-post=(preview_url.as_str())
                            hx-include="closest form"
                            hx-target="#page-preview"
                            hx-swap="innerHTML"
                            class="rounded-lg px-4 py-3 text-sm font-semibold ring-1 ring-slate-300 hover:bg-slate-50 sm:py-2"
                        >"Preview"</button>
                        <p class="text-xs text-slate-500">"Shows every language as the website will."</p>
                    </div>
                    <div id="page-preview" aria-live="polite"></div>
                </div>
                <div class="flex flex-wrap items-center justify-between gap-3 rounded-xl border border-slate-200 bg-white p-4 shadow-sm sm:p-6">
                    <div>
                        checkbox_field(label: "Published", name: "published", checked: values.published)
                        <p class="text-xs text-slate-500">"Drafts are only seen here."</p>
                    </div>
                    <div class="flex flex-wrap items-center gap-3">
                        <a href=(href!(index)) class="px-3 py-3 text-sm font-medium text-slate-600 hover:text-slate-900 sm:py-2">"Back to pages"</a>
                        submit_button(label: submit_label, disabled: read_only)
                    </div>
                </div>
            </fieldset>
        </form>
    })
}

/// `POST /pages/preview`: the submitted text of every language, rendered.
#[route(POST "./preview")]
pub async fn preview(cx: &Cx, Form(pairs): Form<Vec<(String, String)>>) -> Result<Response> {
    markdown_preview(cx, &pairs, "title", "body").await
}

/// The `{title}[…]` and `{body}[…]` fields of a form, rendered per language
/// as the website shows them, with any Markdown problem. Shared with
/// `/admin/legal` and `/admin/faqs`.
pub async fn markdown_preview(
    cx: &Cx,
    pairs: &[(String, String)],
    title: &str,
    body: &str,
) -> Result<Response> {
    let titles = Localized::from_form(title, pairs).unwrap_or_default();
    let bodies = Localized::from_form(body, pairs).unwrap_or_default();
    let locales = state(cx).site.locales.clone();
    let parts: Vec<(String, String, String, Option<String>)> = locales
        .all()
        .iter()
        .filter_map(|locale| {
            let body = bodies.exact(locale.as_str())?;
            Some((
                locale.native_name().to_owned(),
                titles.exact(locale.as_str()).unwrap_or_default().to_owned(),
                body.to_owned(),
                app_domain::shared::check_markdown(body).err(),
            ))
        })
        .collect();

    fragment(
        cx,
        view! {
            if parts.is_empty() {
                <p class="text-sm text-slate-500">"Write some text to preview it."</p>
            }
            <div class="space-y-6">
                for (language, title, body, problem) in &parts {
                    <section class="rounded-lg border border-dashed border-slate-300 p-4 sm:p-6">
                        <p class="text-xs font-semibold tracking-wide text-slate-500 uppercase">(language.as_str())</p>
                        if let Some(problem) = problem {
                            <div class="mt-2">alert(message: problem.as_str(), tone: Tone::Warning)</div>
                        }
                        <h2 class="mt-2 text-2xl font-semibold tracking-tight">(title.as_str())</h2>
                        <div class="mt-4">prose(source: body.as_str())</div>
                    </section>
                }
            </div>
        },
    )
    .await
}
