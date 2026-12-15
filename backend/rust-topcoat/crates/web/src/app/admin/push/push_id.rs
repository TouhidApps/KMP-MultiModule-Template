//! `GET /push/{push_id}`: the push as a phone shows it, its stats, and what
//! can be done with it now:
//!
//! | Status | Actions |
//! |---|---|
//! | Draft | edit, test send, send or schedule, duplicate, delete |
//! | Scheduled | edit (a new time moves it), unschedule, duplicate |
//! | Sending | stop, duplicate |
//! | Sent, Stopped | duplicate |
//!
//! Any push can be saved as a template (`POST ./template`).
//!
//! Every action but viewing needs `push.send`.

use app_core::error::{AppError, FieldErrors};
use app_domain::{
    app_status::Platform,
    push::{
        MAX_TEST_DEVICES, Push, PushCounts, PushInput, PushStatus, SenderMode, TemplateInput,
        TestTarget, permissions::SEND,
    },
};
use topcoat::{
    Result,
    context::Cx,
    router::{content::Form, href, module_param, page, response::Response, route},
    view::{View, component, view},
};
use uuid::Uuid;

use super::{
    BUTTON, PushValues, SECONDARY, index, notification_card, push_form, sender_banner, status_tone,
    templates::{self, template_id},
};
use crate::{
    auth::{can, signed_in},
    http::{ResultExt, fragment, navigate, to_http},
    state::state,
    ui::{
        FormNotice, Tone, alert, badge, date_time, form_outcome, page_header, stat_card, text_field,
    },
};

module_param!(pub push_id: Uuid else not_found);

const DANGER: &str = "rounded-lg bg-white px-4 py-3 text-sm font-semibold text-rose-700 ring-1 ring-rose-200 hover:bg-rose-50 sm:py-2";

#[page]
pub async fn show(cx: &Cx) -> Result<impl View> {
    let app = state(cx);
    let push = app.push.get(*push_id(cx)?).await.or_http()?;
    let locales = &app.site.locales;
    let default = locales.default_locale().clone();
    let title = push.title.get(&default, locales).to_owned();
    let body = push.body.get(&default, locales).to_owned();
    let subtitle = timeline(&push);
    let can_send = can(cx, SEND);
    let editable = push.status.is_editable();
    let action = href!(save, push_id: push.id).resolve(cx);
    let values = PushValues::from(&push);
    let errors = FieldErrors::new();
    let audience = push.audience.summary(locales);
    let last_problem = push
        .last_error
        .as_ref()
        .map(|error| format!("Last problem: {error}"));
    let reach = if push.status == PushStatus::Draft || push.status == PushStatus::Scheduled {
        app.push
            .audience_size(PushInput::from(&push))
            .await
            .or_http()?
    } else {
        None
    };

    Ok(view! {
        page_header(title: title.as_str(), subtitle: Some(subtitle.as_str()),
            <a href=(href!(index)) class="inline-flex min-h-11 items-center text-sm font-medium text-slate-600 hover:text-slate-900 sm:min-h-0">"← Pushes"</a>
        )
        sender_banner()
        if let Some(problem) = &last_problem {
            <div class="mb-4">alert(message: problem.as_str(), tone: Tone::Danger)</div>
        }
        <section class="mb-6 grid gap-6 lg:grid-cols-[minmax(0,24rem)_1fr]">
            <div class="space-y-3">
                notification_card(title: title.as_str(), body: body.as_str(), image_url: push.image_url.as_deref(), lang: default.as_str())
                <dl class="grid grid-cols-[auto_1fr] gap-x-4 gap-y-1 text-sm">
                    <dt class="text-slate-500">"Status"</dt>
                    <dd>badge(label: push.status.label(), tone: status_tone(push.status))</dd>
                    <dt class="text-slate-500">"When tapped"</dt>
                    <dd class="text-slate-800">(push.action.summary())</dd>
                    <dt class="text-slate-500">"Audience"</dt>
                    <dd class="text-slate-800">(audience.as_str())
                        if let Some(reach) = reach {
                            <span class="text-slate-500">" (" (reach.to_string()) " devices now)"</span>
                        }
                    </dd>
                </dl>
            </div>
            if can_send {
                actions(push: &push, reach: reach)
            }
        </section>
        if push.status != PushStatus::Draft && push.status != PushStatus::Scheduled {
            stats_section(push: &push)
        }
        if editable {
            <h2 class="mb-3 text-base font-semibold text-slate-900">"Edit"</h2>
            push_form(action: action.as_str(), values: &values, errors: &errors, notice: FormNotice::None, submit_label: "Save changes", read_only: !can_send)
        }
        if can_send && push.status == PushStatus::Draft {
            delete_section(push: &push)
        }
    })
}

/// "Written 2026-01-02 10:00 UTC · sent 2026-01-02 10:05 UTC · done …".
fn timeline(push: &Push) -> String {
    let mut parts = vec![format!("Written {}", date_time(push.created_at))];
    if let (PushStatus::Scheduled, Some(at)) = (push.status, push.scheduled_at) {
        parts.push(format!("sends {}", date_time(at)));
    }
    if let Some(at) = push.sent_at {
        parts.push(format!("sending started {}", date_time(at)));
    }
    if let Some(at) = push.finished_at {
        let word = if push.status == PushStatus::Stopped {
            "stopped"
        } else {
            "finished"
        };
        parts.push(format!("{word} {}", date_time(at)));
    }
    parts.join(" · ")
}

/// Send or schedule, test, unschedule, stop and duplicate.
#[component]
async fn actions(cx: &Cx, push: &Push, reach: Option<u64>) -> Result<impl View> {
    let mode = state(cx).push.sender_mode();
    let can_deliver = mode != SenderMode::Off;
    let send_url = href!(send, push_id: push.id).resolve(cx);
    let unschedule_url = href!(unschedule, push_id: push.id).resolve(cx);
    let stop_url = href!(stop, push_id: push.id).resolve(cx);
    let duplicate_url = href!(duplicate, push_id: push.id).resolve(cx);
    let devices = reach.map_or_else(|| "its devices".to_owned(), |n| format!("{n} devices"));
    let (send_label, confirm) = match push.scheduled_at {
        Some(at) => (
            format!("Schedule for {}", date_time(at)),
            format!(
                "Schedule this push for {}? It goes to {devices} matching then.",
                date_time(at)
            ),
        ),
        None => (
            "Send now".to_owned(),
            format!("Send this push to {devices} now? It can be stopped but not taken back."),
        ),
    };
    let status = push.status;

    Ok(view! {
        <div class="space-y-4">
            if status == PushStatus::Draft {
                <div class="rounded-xl border border-slate-200 bg-white p-4 shadow-sm sm:p-6">
                    <h2 class="text-sm font-semibold text-slate-900">"Send"</h2>
                    <p class="mt-1 text-sm text-slate-600">"Check it with a test first. Once sending starts, the text can't change."</p>
                    <form method="post" action=(send_url.as_str()) class="mt-4">
                        <input type="hidden" name="revision" value=(push.revision.to_string())>
                        <button type="submit" hx-post=(send_url.as_str()) hx-confirm=(confirm.as_str()) disabled=(!can_deliver) class=(format!("{BUTTON} disabled:cursor-not-allowed disabled:opacity-50"))>(send_label.as_str())</button>
                    </form>
                </div>
                test_send(push: push)
            }
            if status == PushStatus::Scheduled {
                <div class="rounded-xl border border-slate-200 bg-white p-4 shadow-sm sm:p-6">
                    <h2 class="text-sm font-semibold text-slate-900">"Scheduled"</h2>
                    <p class="mt-1 text-sm text-slate-600">"Change the time below to move it, or take it back to a draft."</p>
                    <form method="post" action=(unschedule_url.as_str()) class="mt-4">
                        <button type="submit" hx-post=(unschedule_url.as_str()) class=(SECONDARY)>"Unschedule"</button>
                    </form>
                </div>
            }
            if status == PushStatus::Sending {
                <div class="rounded-xl border border-amber-200 bg-white p-4 shadow-sm sm:p-6">
                    <h2 class="text-sm font-semibold text-slate-900">"Sending"</h2>
                    <p class="mt-1 text-sm text-slate-600">"Devices not reached yet get nothing once you stop it."</p>
                    <form method="post" action=(stop_url.as_str()) class="mt-4">
                        <button type="submit" hx-post=(stop_url.as_str()) hx-confirm="Stop sending this push?" class=(DANGER)>"Stop sending"</button>
                    </form>
                </div>
            }
            <form method="post" action=(duplicate_url.as_str())>
                <button type="submit" hx-post=(duplicate_url.as_str()) class=(SECONDARY)>"Duplicate as a new draft"</button>
            </form>
            save_as_template(push: push)
        </div>
    })
}

/// Keeps this push's message (not its audience) as a template.
#[component]
async fn save_as_template(cx: &Cx, push: &Push) -> Result<impl View> {
    let url = href!(template, push_id: push.id).resolve(cx);
    let locales = &state(cx).site.locales;
    let title = push.title.get(locales.default_locale(), locales).to_owned();
    Ok(view! {
        <details class="rounded-xl border border-slate-200 bg-white p-4 shadow-sm sm:p-6">
            <summary class="cursor-pointer text-sm font-semibold text-slate-900">"Save as a template"</summary>
            <form method="post" action=(url.as_str()) hx-post=(url.as_str()) hx-target="#template-result" hx-swap="innerHTML" class="mt-3 space-y-3">
                <p class="text-xs text-slate-500">"Keeps the text in each language, the image and what a tap opens; not the audience."</p>
                text_field(label: "Template name", name: "name", value: title.as_str(), required: true)
                <button type="submit" class=(SECONDARY)>"Save template"</button>
                <div id="template-result" aria-live="polite"></div>
            </form>
        </details>
    })
}

/// Who a test send can go to: test devices (all, or one platform's), or
/// one app user's phones by email. Like the tap action, the radio buttons
/// show the email field only when it is chosen (`app.css`, "test send").
#[component]
async fn test_send(cx: &Cx, push: &Push) -> Result<impl View> {
    let url = href!(test, push_id: push.id).resolve(cx);
    let counts = state(cx).push.test_device_counts().await.or_http()?;
    let devices_url = href!(crate::app::admin::devices::index).resolve(cx);
    let first = if counts.total() > 0 {
        "test_all"
    } else {
        "user"
    };
    let choices = [
        (
            "test_all",
            "All test devices".to_owned(),
            Some(counts.total()),
        ),
        (
            "test_android",
            "Android test devices".to_owned(),
            Some(counts.android),
        ),
        ("test_ios", "iOS test devices".to_owned(), Some(counts.ios)),
        ("user", "One app user's phones".to_owned(), None),
    ];
    let email_hint = format!("Their phones (up to {MAX_TEST_DEVICES}) get it.");
    Ok(view! {
        <form method="post" action=(url.as_str()) hx-post=(url.as_str()) hx-target="#test-result" hx-swap="innerHTML" class="test-send rounded-xl border border-slate-200 bg-white p-4 shadow-sm sm:p-6">
            <h2 class="text-sm font-semibold text-slate-900">"Test send"</h2>
            <p class="mt-1 text-xs text-slate-500">
                "Goes out now and changes nothing here: not the status, not the stats. Test devices are UAT and debug builds of the app, and phones marked in "
                <a href=(devices_url.as_str()) class="text-brand-600 hover:text-brand-700">"Devices"</a>
                "."
            </p>
            <fieldset class="mt-3">
                <legend class="sr-only">"Send the test to"</legend>
                <div class="grid gap-2 sm:grid-cols-2">
                    for (value, label, count) in &choices {
                        <label class="flex cursor-pointer items-center gap-2 rounded-lg border border-slate-200 px-3 py-2 text-sm has-[:checked]:border-brand-600 has-[:checked]:bg-brand-50">
                            <input type="radio" name="test_target" value=(*value) checked=(*value == first) class="text-brand-600 focus:ring-brand-600">
                            <span class="flex-1">(label.as_str())</span>
                            if let Some(count) = count {
                                <span class="text-xs text-slate-500 tabular-nums">(count.to_string())</span>
                            }
                        </label>
                    }
                </div>
            </fieldset>
            <div class="test-send-email mt-3">
                text_field(label: "App user's email", name: "test_email", input_type: "email", hint: Some(email_hint.as_str()))
            </div>
            <div class="mt-3">
                <button type="submit" class=(SECONDARY)>"Send test"</button>
            </div>
            <div id="test-result" class="mt-3" aria-live="polite"></div>
        </form>
    })
}

/// Counts for the whole push, then per platform.
#[component]
async fn stats_section(cx: &Cx, push: &Push) -> Result<impl View> {
    let total = push.stats.total;
    let rate = total
        .open_rate()
        .map_or_else(|| "–".to_owned(), |rate| format!("{rate}%"));
    let rows: Vec<(Platform, PushCounts)> = push.stats.by_platform.clone();
    Ok(view! {
        <section class="mb-8">
            <h2 class="mb-3 text-base font-semibold text-slate-900">"Results"</h2>
            <div class="grid grid-cols-2 gap-3 sm:grid-cols-3 lg:grid-cols-6">
                stat_card(label: "Devices", value: total.targeted.to_string(), hint: Some("Chosen when sending started."))
                stat_card(label: "Sent", value: total.sent.to_string(), hint: Some("Accepted by Firebase."))
                stat_card(label: "Failed", value: total.failed.to_string(), hint: Some("Mostly uninstalled apps."))
                stat_card(label: "Received", value: total.received.to_string(), hint: Some("Android only."))
                stat_card(label: "Opened", value: total.opened.to_string(), hint: Some("Tapped in the tray or the app's list."))
                stat_card(label: "Open rate", value: rate, hint: Some("Opened ÷ sent."))
            </div>
            if total.pending() > 0 {
                <p class="mt-2 text-xs text-slate-500">(total.pending().to_string()) " devices still waiting."</p>
            }
            if !rows.is_empty() {
                <div class="mt-4 overflow-x-auto rounded-xl border border-slate-200 bg-white shadow-sm">
                    <table class="min-w-full divide-y divide-slate-200 text-sm">
                        <thead class="bg-slate-50 text-left text-xs font-semibold tracking-wide text-slate-500 uppercase">
                            <tr>
                                <th scope="col" class="px-4 py-2">"Platform"</th>
                                <th scope="col" class="px-4 py-2 text-right">"Devices"</th>
                                <th scope="col" class="px-4 py-2 text-right">"Sent"</th>
                                <th scope="col" class="px-4 py-2 text-right">"Failed"</th>
                                <th scope="col" class="px-4 py-2 text-right">"Received"</th>
                                <th scope="col" class="px-4 py-2 text-right">"Opened"</th>
                                <th scope="col" class="px-4 py-2 text-right">"Open rate"</th>
                            </tr>
                        </thead>
                        <tbody class="divide-y divide-slate-100">
                            for (platform, counts) in &rows {
                                <tr>
                                    <td class="px-4 py-2 font-medium">(platform.label())</td>
                                    <td class="px-4 py-2 text-right tabular-nums">(counts.targeted.to_string())</td>
                                    <td class="px-4 py-2 text-right tabular-nums">(counts.sent.to_string())</td>
                                    <td class="px-4 py-2 text-right tabular-nums">(counts.failed.to_string())</td>
                                    <td class="px-4 py-2 text-right tabular-nums">
                                        if *platform == Platform::Ios { "–" } else { (counts.received.to_string()) }
                                    </td>
                                    <td class="px-4 py-2 text-right tabular-nums">(counts.opened.to_string())</td>
                                    <td class="px-4 py-2 text-right tabular-nums">(counts.open_rate().map_or_else(|| "–".to_owned(), |rate| format!("{rate}%")))</td>
                                </tr>
                            }
                        </tbody>
                    </table>
                </div>
            }
        </section>
    })
}

fn require_send(cx: &Cx) -> Result<()> {
    if can(cx, SEND) {
        Ok(())
    } else {
        Err(to_http(AppError::Forbidden))
    }
}

/// The page again after an action; a refused one shows its reason.
async fn after(cx: &Cx, id: Uuid, outcome: app_core::error::AppResult<Push>) -> Result<Response> {
    match outcome {
        Ok(_) | Err(AppError::Conflict(_)) => {
            if let Err(AppError::Conflict(message)) = outcome {
                return Box::pin(fragment(
                    cx,
                    view! { alert(message: message.as_str(), tone: Tone::Danger) },
                ))
                .await;
            }
            navigate(cx, &href!(show, push_id: id).resolve(cx))
        }
        Err(other) => Err(to_http(other)),
    }
}

#[route(POST "./save")]
pub async fn save(cx: &Cx, Form(pairs): Form<Vec<(String, String)>>) -> Result<Response> {
    require_send(cx)?;
    let id = *push_id(cx)?;
    let values = PushValues::from_pairs(&pairs);
    let actor = signed_in(cx).actor();
    let result = match values.to_input() {
        Ok(input) => {
            state(cx)
                .push
                .update(&actor, id, values.revision, input)
                .await
        }
        Err(error) => Err(error),
    };
    match result {
        // The summary, buttons and counts above the form change too.
        Ok(_) => navigate(cx, &href!(show, push_id: id).resolve(cx)),
        Err(error) => {
            let (errors, notice) = form_outcome(error)?;
            let action = href!(save, push_id: id).resolve(cx);
            Box::pin(fragment(
                cx,
                view! { push_form(action: action.as_str(), values: &values, errors: &errors, notice: notice, submit_label: "Save changes") },
            ))
            .await
        }
    }
}

#[route(POST "./send")]
pub async fn send(cx: &Cx, Form(pairs): Form<Vec<(String, String)>>) -> Result<Response> {
    require_send(cx)?;
    let id = *push_id(cx)?;
    let revision = pairs
        .iter()
        .find(|(key, _)| key == "revision")
        .and_then(|(_, value)| value.parse().ok())
        .unwrap_or_default();
    let actor = signed_in(cx).actor();
    let outcome = state(cx).push.send(&actor, id, revision).await;
    after(cx, id, outcome).await
}

#[route(POST "./unschedule")]
pub async fn unschedule(cx: &Cx) -> Result<Response> {
    require_send(cx)?;
    let id = *push_id(cx)?;
    let actor = signed_in(cx).actor();
    let outcome = state(cx).push.unschedule(&actor, id).await;
    after(cx, id, outcome).await
}

#[route(POST "./stop")]
pub async fn stop(cx: &Cx) -> Result<Response> {
    require_send(cx)?;
    let id = *push_id(cx)?;
    let actor = signed_in(cx).actor();
    let outcome = state(cx).push.stop(&actor, id).await;
    after(cx, id, outcome).await
}

#[route(POST "./duplicate")]
pub async fn duplicate(cx: &Cx) -> Result<Response> {
    require_send(cx)?;
    let actor = signed_in(cx).actor();
    let copy = state(cx)
        .push
        .duplicate(&actor, *push_id(cx)?)
        .await
        .or_http()?;
    navigate(cx, &href!(show, push_id: copy.id).resolve(cx))
}

#[route(POST "./delete")]
pub async fn delete(cx: &Cx) -> Result<Response> {
    require_send(cx)?;
    let actor = signed_in(cx).actor();
    state(cx)
        .push
        .delete(&actor, *push_id(cx)?)
        .await
        .or_http()?;
    navigate(cx, &href!(index).resolve(cx))
}

/// `POST ./template`: a new template from this push's message, named by
/// the form; opens it, or says why not (for `#template-result`).
#[route(POST "./template")]
pub async fn template(cx: &Cx, Form(pairs): Form<Vec<(String, String)>>) -> Result<Response> {
    require_send(cx)?;
    let name = pairs
        .iter()
        .find(|(key, _)| key == "name")
        .map(|(_, value)| value.as_str())
        .unwrap_or_default();
    let push = state(cx).push.get(*push_id(cx)?).await.or_http()?;
    let actor = signed_in(cx).actor();
    match state(cx)
        .push_templates
        .create(&actor, TemplateInput::from_push(name, &push))
        .await
    {
        Ok(created) => navigate(
            cx,
            &href!(template_id::show, template_id: created.id).resolve(cx),
        ),
        Err(error) => {
            let message = templates::name_error(&error).ok_or_else(|| to_http(error))?;
            fragment(
                cx,
                view! { <div class="mt-1">alert(message: message.as_str(), tone: Tone::Danger)</div> },
            )
            .await
        }
    }
}

/// Reads `test_target` (and `test_email`) from the test send form. No
/// target means one user, as before test devices existed.
fn test_target(pairs: &[(String, String)]) -> TestTarget {
    let value = |name: &str| {
        pairs
            .iter()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value.as_str())
    };
    match value("test_target") {
        Some("test_all") => TestTarget::TestDevices(None),
        Some("test_android") => TestTarget::TestDevices(Some(Platform::Android)),
        Some("test_ios") => TestTarget::TestDevices(Some(Platform::Ios)),
        _ => TestTarget::User(value("test_email").unwrap_or_default().to_owned()),
    }
}

/// `POST ./test`: sends the push now to test devices or one user's devices;
/// answers with what happened, for `#test-result`.
#[route(POST "./test")]
pub async fn test(cx: &Cx, Form(pairs): Form<Vec<(String, String)>>) -> Result<Response> {
    require_send(cx)?;
    let target = test_target(&pairs);
    let actor = signed_in(cx).actor();
    let result = state(cx)
        .push
        .test_send(&actor, *push_id(cx)?, &target)
        .await;
    let (message, tone, failures) = match result {
        Ok(report) if report.failures.is_empty() => (
            format!(
                "Sent to {} of {}. It should arrive within a few seconds.",
                report.sent,
                devices(report.devices)
            ),
            Tone::Success,
            Vec::new(),
        ),
        Ok(report) => (
            format!(
                "Sent to {} of {}. The others failed:",
                report.sent,
                devices(report.devices)
            ),
            Tone::Warning,
            report.failures,
        ),
        Err(AppError::Validation(fields)) => (
            fields
                .values()
                .flatten()
                .next()
                .cloned()
                .unwrap_or_else(|| "Check who the test goes to.".to_owned()),
            Tone::Danger,
            Vec::new(),
        ),
        Err(AppError::Conflict(message)) => (message, Tone::Danger, Vec::new()),
        Err(other) => return Err(to_http(other)),
    };
    fragment(
        cx,
        view! {
            alert(message: message.as_str(), tone: tone)
            if !failures.is_empty() {
                <ul class="mt-2 list-disc pl-5 text-xs text-slate-600">
                    for failure in &failures {
                        <li>(failure.as_str())</li>
                    }
                </ul>
            }
        },
    )
    .await
}

/// "1 device", "3 devices".
fn devices(count: usize) -> String {
    if count == 1 {
        "1 device".to_owned()
    } else {
        format!("{count} devices")
    }
}

#[component]
async fn delete_section(cx: &Cx, push: &Push) -> Result<impl View> {
    let url = href!(delete, push_id: push.id).resolve(cx);
    Ok(view! {
        <section class="mt-10 rounded-xl border border-rose-200 bg-white p-4 sm:p-6">
            <h2 class="text-sm font-semibold text-rose-800">"Delete draft"</h2>
            <p class="mt-1 text-sm text-slate-600">"Only drafts can be deleted; sent pushes stay for their stats."</p>
            <form method="post" action=(url.as_str()) class="mt-4">
                <button
                    type="submit"
                    hx-post=(url.as_str())
                    hx-confirm="Delete this draft? This cannot be undone."
                    class=(DANGER)
                >"Delete draft"</button>
            </form>
        </section>
    })
}
