//! `GET /push?status=sent`: every push, newest first, by status, with the
//! sent and opened counts and infinite scroll (`push/rows.rs`).
//!
//! - `push/new.rs`: write one (a draft), empty or from a template.
//! - `push/templates.rs`: named messages to start pushes from.
//! - `push/push_id.rs`: the push with its stats; edit, test send, send or
//!   schedule, unschedule, stop, duplicate, delete.
//! - `POST /push/preview`: the form, as the notification will look.
//! - `POST /push/audience`: how many devices the form's audience reaches.
//!
//! Docs: `docs/features/push.md`.

pub mod new;
pub mod push_id;
pub mod rows;
pub mod templates;

use app_core::{
    error::{AppError, AppResult, FieldErrors},
    locale::Localized,
    pagination::PageRequest,
};
use app_domain::{
    app_status::Platform,
    push::{
        DeepLinkScreen, MAX_BODY_CHARS, MAX_TITLE_CHARS, PUSH_PLATFORMS, Push, PushAction,
        PushCounts, PushFilter, PushInput, PushStatus, SenderMode,
        permissions::{SEND, VIEW},
    },
};
use serde::Serialize;
use topcoat::{
    Result,
    context::Cx,
    router::{content::Form, href, page, query_params, response::Response, route},
    view::{View, component, view},
};

use crate::{
    auth::can,
    dashboard::{Card, DashboardPart, Group, Summary},
    http::{ResultExt, datetime_local_value, fragment, parse_datetime_local},
    state::state,
    ui::{
        Column, FormNotice, StatusTab, Tone, alert, checkbox_field, data_table, first_error,
        form_status, localized_field, number, page_header, pill_tabs, select_field, submit_button,
        text_field,
    },
};

crate::auth::permission_layer!(VIEW);

/// This section in the sidebar ([`crate::modules`]).
pub const MODULE: crate::modules::WebModule = crate::modules::WebModule {
    key: "push",
    nav: &[crate::modules::NavEntry {
        label: "Push notifications",
        section: crate::modules::NavSection::Engagement,
        permission: Some(VIEW),
        href: |cx| topcoat::router::href!(index).resolve(cx),
        exact: false,
    }],
};

/// On the dashboard ([`crate::dashboard`]).
pub const DASHBOARD: DashboardPart = DashboardPart {
    module: MODULE,
    group: Group::Usage,
    load: |cx| Box::pin(summary(cx)),
};

/// The last one sent.
async fn summary(cx: &Cx) -> AppResult<Summary> {
    let sent = PushFilter {
        status: Some(PushStatus::Sent),
    };
    let page = state(cx).push.list(&sent, &PageRequest::first(1)).await?;
    let counts = page.items.first().map(|push| push.stats.total);
    Ok(counts
        .and_then(|counts| {
            let rate = format!("{}%", counts.open_rate()?);
            let hint = format!(
                "{} of {} devices",
                number(counts.opened),
                number(counts.sent)
            );
            Some(Card::new("Last push opened", rate, hint).into())
        })
        .unwrap_or_default())
}

/// On phones the status, audience and results move under the title.
pub(crate) const HEADERS: [Column; 4] = [
    Column::main("Push"),
    Column::secondary("Status"),
    Column::secondary("Audience"),
    Column::secondary("Results"),
];
const PAGE_SIZE: u32 = 25;

pub const BUTTON: &str = "rounded-lg bg-brand-600 px-4 py-3 text-sm font-semibold text-white shadow-sm hover:bg-brand-700 sm:py-2";
pub const SECONDARY: &str = "rounded-lg bg-white px-4 py-3 text-sm font-semibold ring-1 ring-slate-300 hover:bg-slate-50 sm:py-2";

/// Query string shared by the page and its rows fragment.
#[query_params(error = bad_request)]
#[derive(Serialize)]
pub struct PushQuery {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub status: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cursor: Option<String>,
}

impl PushQuery {
    fn filter(&self) -> Result<PushFilter> {
        let status = self
            .status
            .as_deref()
            .filter(|value| !value.is_empty())
            .map(str::parse::<PushStatus>)
            .transpose()
            .or_http()?;
        Ok(PushFilter { status })
    }

    fn page(&self) -> Result<PageRequest> {
        PageRequest::from_query(Some(PAGE_SIZE), self.cursor.as_deref()).or_http()
    }
}

/// The badge tone of a status.
#[must_use]
pub fn status_tone(status: PushStatus) -> Tone {
    match status {
        PushStatus::Draft => Tone::Neutral,
        PushStatus::Scheduled => Tone::Info,
        PushStatus::Sending => Tone::Warning,
        PushStatus::Sent => Tone::Success,
        PushStatus::Stopped => Tone::Danger,
    }
}

/// "Sent 1200 · opened 84 (7%)", or the send time of a push not sent yet.
#[must_use]
pub fn results(push: &Push) -> String {
    match push.status {
        PushStatus::Draft => "Not sent".to_owned(),
        PushStatus::Scheduled => push.scheduled_at.map_or_else(String::new, |at| {
            format!("Sends {}", crate::ui::date_time(at))
        }),
        PushStatus::Sending | PushStatus::Sent | PushStatus::Stopped => {
            counts_summary(&push.stats.total)
        }
    }
}

/// "Sent 1200 · opened 84 (7%)".
#[must_use]
pub fn counts_summary(counts: &PushCounts) -> String {
    let rate = counts
        .open_rate()
        .map(|rate| format!(" ({rate}%)"))
        .unwrap_or_default();
    format!("Sent {} · opened {}{rate}", counts.sent, counts.opened)
}

#[page]
pub async fn index(cx: &Cx) -> Result<impl View> {
    let query = query_params::<PushQuery>(cx)?;
    let selected = query.filter()?.status;
    let tabs: Vec<StatusTab> = std::iter::once(None)
        .chain(PushStatus::ALL.into_iter().map(Some))
        .map(|status| {
            let url = href!(index)
                .query(PushQuery {
                    status: status.map(|s| s.as_str().to_owned()),
                    cursor: None,
                })
                .resolve(cx);
            (
                status.map_or("All", PushStatus::label).to_owned(),
                url,
                status == selected,
            )
        })
        .collect();
    let can_send = can(cx, SEND);

    Ok(view! {
        page_header(title: "Push notifications", subtitle: Some("Messages sent to the app's phones through Firebase, with how many arrived and were opened."),
            <div class="flex flex-wrap gap-3">
                <a href=(href!(templates::index)) class=(SECONDARY)>"Templates"</a>
                if can_send {
                    <a href=(href!(new::page)) class=(BUTTON)>"New push"</a>
                }
            </div>
        )
        sender_banner()
        <div class="mb-4">pill_tabs(label: "Status", tabs: &tabs)</div>
        data_table(columns: &HEADERS, body_id: "push-rows",
            rows::push_rows(query: query)
        )
    })
}

/// Says when pushes are not really sent: UAT without Firebase credentials
/// writes them to the log; PROD without them refuses to send.
#[component]
pub async fn sender_banner(cx: &Cx) -> Result<impl View> {
    let mode = state(cx).push.sender_mode();
    Ok(view! {
        match mode {
            SenderMode::Live { .. } => {}
            SenderMode::LogOnly => {
                <div class="mb-4">alert(message: "Firebase is not set up here (FCM_CREDENTIALS_FILE), so pushes are written to the server log instead of being sent. Counts still go up, so you can try the whole flow.", tone: Tone::Warning)</div>
            }
            SenderMode::Off => {
                <div class="mb-4">alert(message: "Push is not set up: set FCM_CREDENTIALS_FILE to this environment's Firebase service account key and restart. Until then nothing can be sent.", tone: Tone::Danger)</div>
            }
        }
    })
}

/// The form values, kept as typed so a failed submit shows them again.
#[derive(Debug, Clone, Default)]
pub struct PushValues {
    pub title: Localized,
    pub body: Localized,
    pub image_url: String,
    pub action: String,
    pub screen: String,
    pub param: String,
    pub url: String,
    pub platforms: Vec<Platform>,
    pub locales: Vec<String>,
    pub user_email: String,
    pub signed_in_only: bool,
    /// `datetime-local` text in UTC; empty means "send at once".
    pub scheduled_at: String,
    /// The revision the admin started from (edit only).
    pub revision: u32,
    /// The template a new push was started from, counted when it is saved.
    pub template: Option<String>,
}

impl PushValues {
    /// A new push: opens the app's notification list when tapped.
    #[must_use]
    pub fn new_push() -> Self {
        Self {
            action: PushAction::Inbox.kind().to_owned(),
            ..Self::default()
        }
    }

    /// Reads the urlencoded pairs; translated fields come as `title[en]`,
    /// platforms and languages as repeated values.
    #[must_use]
    pub fn from_pairs(pairs: &[(String, String)]) -> Self {
        let value = |name: &str| {
            pairs
                .iter()
                .find(|(key, _)| key == name)
                .map(|(_, value)| value.clone())
                .unwrap_or_default()
        };
        let all = |name: &str| {
            pairs
                .iter()
                .filter(|(key, _)| key == name)
                .map(|(_, value)| value.clone())
                .collect::<Vec<_>>()
        };
        Self {
            title: Localized::from_form("title", pairs).unwrap_or_default(),
            body: Localized::from_form("body", pairs).unwrap_or_default(),
            image_url: value("image_url"),
            action: value("action"),
            screen: value("screen"),
            param: value("param"),
            url: value("url"),
            platforms: all("platforms")
                .iter()
                .filter_map(|value| value.parse().ok())
                .collect(),
            locales: all("locales"),
            user_email: value("user_email"),
            signed_in_only: value("signed_in_only") == "true",
            scheduled_at: value("scheduled_at"),
            revision: value("revision").parse().unwrap_or_default(),
            template: Some(value("template")).filter(|id| !id.is_empty()),
        }
    }

    /// The domain input; an unreadable time is a field error.
    pub fn to_input(&self) -> std::result::Result<PushInput, AppError> {
        let scheduled_at =
            parse_datetime_local(&self.scheduled_at, "scheduled_at", "sending at once")?;
        Ok(PushInput {
            title: self.title.clone(),
            body: self.body.clone(),
            image_url: self.image_url.clone(),
            action: self.action.clone(),
            screen: self.screen.clone(),
            param: self.param.clone(),
            url: self.url.clone(),
            platforms: self.platforms.clone(),
            locales: self.locales.clone(),
            user_email: self.user_email.clone(),
            signed_in_only: self.signed_in_only,
            scheduled_at,
        })
    }
}

impl From<&Push> for PushValues {
    fn from(push: &Push) -> Self {
        Self {
            revision: push.revision,
            ..Self::from(&PushInput::from(push))
        }
    }
}

/// The form filled with `input`, as a new push (revision 0).
impl From<&PushInput> for PushValues {
    fn from(input: &PushInput) -> Self {
        let input = input.clone();
        Self {
            title: input.title,
            body: input.body,
            image_url: input.image_url,
            action: input.action,
            screen: input.screen,
            param: input.param,
            url: input.url,
            platforms: input.platforms,
            locales: input.locales,
            user_email: input.user_email,
            signed_in_only: input.signed_in_only,
            scheduled_at: datetime_local_value(input.scheduled_at),
            revision: 0,
            template: None,
        }
    }
}

const ACTION_HINTS: [&str; 4] = [
    "The app's notification list, with this push highlighted.",
    "A page of the app, such as a notice.",
    "This app's page in Google Play or the App Store.",
    "A web page, in the app's built-in browser.",
];

#[component]
pub async fn push_form(
    cx: &Cx,
    action: &str,
    values: &PushValues,
    errors: &FieldErrors,
    notice: FormNotice,
    submit_label: &str,
    #[default] read_only: bool,
) -> Result<impl View> {
    Ok(view! {
        <form method="post" action=(action) hx-post=(action) hx-swap="outerHTML" class="space-y-6">
            <input type="hidden" name="revision" value=(values.revision.to_string())>
            if let Some(template) = &values.template {
                <input type="hidden" name="template" value=(template.as_str())>
            }
            form_status(notice: &notice, errors: errors)
            <fieldset disabled=(read_only) class="space-y-6">
                message_fields(values: values, errors: errors)
                tap_action_fields(values: values, errors: errors)
                audience_fields(values: values, errors: errors)
                <div class="flex flex-wrap items-end justify-between gap-4 rounded-xl border border-slate-200 bg-white p-4 shadow-sm sm:p-6">
                    <div class="w-full sm:w-72">
                        text_field(label: "Send at (UTC, optional)", name: "scheduled_at", value: values.scheduled_at.as_str(), input_type: "datetime-local", error: first_error(errors, "scheduled_at"), hint: Some("Empty: send when you press Send."))
                    </div>
                    <div class="flex flex-wrap items-center gap-3">
                        <a href=(href!(index)) class="px-3 py-3 text-sm font-medium text-slate-600 hover:text-slate-900 sm:py-2">"Back to pushes"</a>
                        submit_button(label: submit_label, disabled: read_only)
                    </div>
                </div>
            </fieldset>
        </form>
    })
}

/// The message: title and text in each language, image, and a preview.
/// Shared by pushes and push templates.
#[component]
pub(crate) async fn message_fields(
    cx: &Cx,
    values: &PushValues,
    errors: &FieldErrors,
) -> Result<impl View> {
    let locales = &state(cx).site.locales;
    let preview_url = href!(preview).resolve(cx);
    let title_hint = format!("Up to {MAX_TITLE_CHARS} characters; phones cut longer ones.");
    let body_hint = format!(
        "Plain text, up to {MAX_BODY_CHARS} characters. Languages left empty use the default one."
    );
    Ok(view! {
                <div class="grid gap-4 rounded-xl border border-slate-200 bg-white p-4 shadow-sm sm:p-6">
                    <h2 class="text-sm font-semibold text-slate-900">"Message"</h2>
                    localized_field(label: "Title", name: "title", locales: locales, value: &values.title, errors: errors, required: true, hint: Some(title_hint.as_str()))
                    localized_field(label: "Text", name: "body", locales: locales, value: &values.body, errors: errors, multiline: true, required: true, rows: Some(3), hint: Some(body_hint.as_str()))
                    text_field(label: "Image (optional)", name: "image_url", value: values.image_url.as_str(), error: first_error(errors, "image_url"), hint: Some("Shown big in the expanded notification; about 2:1, under 1 MB. iOS needs the app's notification extension to show it."), image_picker: true)
                    <div class="flex flex-wrap items-center gap-3">
                        <button
                            type="button"
                            hx-post=(preview_url.as_str())
                            hx-include="closest form"
                            hx-target="#push-preview"
                            hx-swap="innerHTML"
                            class=(SECONDARY)
                        >"Preview"</button>
                        <p class="text-xs text-slate-500">"Shows each language as a phone will."</p>
                    </div>
                    <div id="push-preview" aria-live="polite"></div>
                </div>
    })
}

/// What a tap opens; only the chosen action's fields show (`app.css`).
#[component]
pub(crate) async fn tap_action_fields(
    cx: &Cx,
    values: &PushValues,
    errors: &FieldErrors,
) -> Result<impl View> {
    let screens: Vec<(&str, &str)> = DeepLinkScreen::ALL
        .iter()
        .map(|screen| (screen.key(), screen.label()))
        .collect();
    let param_hint = DeepLinkScreen::ALL
        .iter()
        .filter_map(|screen| {
            screen
                .param()
                .map(|(_, label)| format!("{}: {label}", screen.label()))
        })
        .collect::<Vec<_>>()
        .join(". ");
    let param_hint = format!("Only for pages that need one. {param_hint}.");

    Ok(view! {
        <div class="push-action grid gap-4 rounded-xl border border-slate-200 bg-white p-4 shadow-sm sm:p-6">
            <fieldset>
                <legend class="mb-2 text-sm font-semibold text-slate-900">"When tapped, open"</legend>
                <div class="grid gap-2 sm:grid-cols-2">
                    for ((kind, label), hint) in PushAction::KINDS.iter().zip(ACTION_HINTS) {
                        <label class="flex cursor-pointer gap-3 rounded-lg p-3 ring-1 ring-slate-200 has-[:checked]:ring-2 has-[:checked]:ring-brand-600">
                            <input type="radio" name="action" value=(*kind) checked=(values.action == *kind) class="mt-0.5 size-5 border-slate-300 text-brand-600 sm:size-4">
                            <span>
                                <span class="block text-sm font-medium">(*label)</span>
                                <span class="block text-xs text-slate-500">(hint)</span>
                            </span>
                        </label>
                    }
                </div>
                if let Some(error) = first_error(errors, "action") {
                    <p class="mt-1 text-xs text-rose-600">(error)</p>
                }
            </fieldset>
            <div class="push-action-fields">
                <div class="push-deeplink gap-4 sm:grid-cols-2">
                    select_field(label: "App page", name: "screen", options: &screens, value: values.screen.as_str(), error: first_error(errors, "screen"))
                    text_field(label: "Page parameter", name: "param", value: values.param.as_str(), error: first_error(errors, "param"), hint: Some(param_hint.as_str()))
                </div>
                <div class="push-web-url gap-4">
                    text_field(label: "Web address", name: "url", value: values.url.as_str(), input_type: "url", error: first_error(errors, "url"), hint: Some("https:// only."))
                </div>
            </div>
        </div>
    })
}

/// Who gets it, with a live count of the devices it reaches.
#[component]
async fn audience_fields(cx: &Cx, values: &PushValues, errors: &FieldErrors) -> Result<impl View> {
    let locales = &state(cx).site.locales;
    let audience_url = href!(audience).resolve(cx);
    Ok(view! {
        <div class="grid gap-4 rounded-xl border border-slate-200 bg-white p-4 shadow-sm sm:grid-cols-2 sm:p-6">
            <h2 class="text-sm font-semibold text-slate-900 sm:col-span-2">"Audience"</h2>
            <fieldset>
                <legend class="mb-2 text-sm font-medium text-slate-700">"Platforms"</legend>
                <div class="flex flex-wrap gap-x-6 gap-y-2 text-sm">
                    for platform in PUSH_PLATFORMS {
                        <label class="flex min-h-11 items-center gap-2 sm:min-h-0">
                            <input type="checkbox" name="platforms" value=(platform.as_str()) checked=(values.platforms.contains(&platform)) class="size-5 rounded border-slate-300 text-brand-600 sm:size-4">
                            (platform.label())
                        </label>
                    }
                </div>
                if let Some(error) = first_error(errors, "platforms") {
                    <p class="mt-1 text-xs text-rose-600">(error)</p>
                } else {
                    <p class="mt-1 text-xs text-slate-500">"None ticked: both. Desktop and web apps get no push."</p>
                }
            </fieldset>
            <fieldset>
                <legend class="mb-2 text-sm font-medium text-slate-700">"Device language"</legend>
                <div class="flex flex-wrap gap-x-6 gap-y-2 text-sm">
                    for locale in locales.all() {
                        <label class="flex min-h-11 items-center gap-2 sm:min-h-0">
                            <input type="checkbox" name="locales" value=(locale.as_str()) checked=(values.locales.iter().any(|code| code == locale.as_str())) class="size-5 rounded border-slate-300 text-brand-600 sm:size-4">
                            (locale.native_name())
                        </label>
                    }
                </div>
                if let Some(error) = first_error(errors, "locales") {
                    <p class="mt-1 text-xs text-rose-600">(error)</p>
                } else {
                    <p class="mt-1 text-xs text-slate-500">"None ticked: every language."</p>
                }
            </fieldset>
            text_field(label: "One user (optional)", name: "user_email", value: values.user_email.as_str(), input_type: "email", error: first_error(errors, "user_email"), hint: Some("An app user's email: only their devices get it."))
            <div class="self-center">
                checkbox_field(label: "Only signed-in users", name: "signed_in_only", checked: values.signed_in_only)
            </div>
            <p
                id="push-audience"
                class="text-sm text-slate-600 sm:col-span-2"
                aria-live="polite"
                hx-post=(audience_url.as_str())
                hx-include="closest form"
                hx-trigger="load, change from:closest form delay:300ms"
                hx-swap="innerHTML"
            >"Counting devices…"</p>
        </div>
    })
}

/// `POST /push/audience`: "Reaches 1200 devices now."
#[route(POST "./audience")]
pub async fn audience(cx: &Cx, Form(pairs): Form<Vec<(String, String)>>) -> Result<Response> {
    let values = PushValues::from_pairs(&pairs);
    let size = match values.to_input() {
        Ok(input) => state(cx).push.audience_size(input).await.or_http()?,
        Err(_) => None,
    };
    let text = match size {
        None => "Fix the audience fields to count its devices.".to_owned(),
        Some(0) => "Reaches no device yet: no phone with notifications on matches.".to_owned(),
        Some(1) => "Reaches 1 device now.".to_owned(),
        Some(count) => format!("Reaches {count} devices now."),
    };
    fragment(cx, view! { (text) }).await
}

/// `POST /push/preview`: each language of the form, as a phone shows it.
#[route(POST "./preview")]
pub async fn preview(cx: &Cx, Form(pairs): Form<Vec<(String, String)>>) -> Result<Response> {
    let values = PushValues::from_pairs(&pairs);
    let image = values.image_url.trim();
    let image = app_domain::shared::is_image_url(image).then_some(image.to_owned());
    let locales = &state(cx).site.locales;
    let default = locales.default_locale().as_str();
    let cards: Vec<(String, String, String, String)> = locales
        .all()
        .iter()
        .filter_map(|locale| {
            let title = values
                .title
                .exact(locale.as_str())
                .or_else(|| values.title.exact(default))?;
            let body = values
                .body
                .exact(locale.as_str())
                .or_else(|| values.body.exact(default))
                .unwrap_or_default();
            Some((
                locale.to_string(),
                locale.native_name().to_owned(),
                title.to_owned(),
                body.to_owned(),
            ))
        })
        .collect();

    Box::pin(fragment(
        cx,
        view! {
            if cards.is_empty() {
                <p class="text-sm text-slate-500">"Write a title to preview it."</p>
            }
            <div class="grid gap-6 sm:grid-cols-2">
                for (code, language, title, body) in &cards {
                    <section>
                        <p class="mb-2 text-xs font-semibold tracking-wide text-slate-500 uppercase">(language.as_str())</p>
                        notification_card(title: title.as_str(), body: body.as_str(), image_url: image.as_deref(), lang: code.as_str())
                    </section>
                }
            </div>
        },
    ))
    .await
}

/// A push as a phone's notification shade shows it: the app's name, the
/// title, two lines of text and the image.
#[component]
pub async fn notification_card(
    cx: &Cx,
    title: &str,
    body: &str,
    image_url: Option<&str>,
    lang: &str,
) -> Result<impl View> {
    let app_name = state(cx).site.app_name.clone();
    Ok(view! {
        <article lang=(lang) class="w-full max-w-sm rounded-2xl bg-slate-100 p-3 shadow-sm ring-1 ring-slate-200">
            <div class="flex items-center gap-2 text-xs text-slate-500">
                <span class="size-4 rounded bg-brand-600" aria-hidden="true"></span>
                <span class="font-medium text-slate-600">(app_name)</span>
                <span aria-hidden="true">"·"</span>
                <span>"now"</span>
            </div>
            <p class="mt-1.5 text-sm font-semibold text-slate-900">(title)</p>
            <p class="line-clamp-2 text-sm text-slate-700">(body)</p>
            if let Some(image) = image_url {
                <img src=(image) alt="" loading="lazy" class="mt-2 aspect-[2/1] w-full rounded-lg object-cover">
            }
        </article>
    })
}
