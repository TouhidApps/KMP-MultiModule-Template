//! `GET /admin/system-health/services`: email, Firebase and file storage,
//! tried for real. Returned without a layout.

use app_domain::shared::ServiceState;
use topcoat::{
    Result,
    context::Cx,
    router::{href, response::Response, route},
    view::view,
};

use crate::{
    auth::signed_in,
    http::{ResultExt, fragment},
    state::state,
    ui::{SECONDARY_BUTTON, Tone, badge, date_time, number},
};

fn shown(state: &ServiceState) -> (&'static str, Tone, &str) {
    match state {
        ServiceState::Working(text) => ("Working", Tone::Success, text),
        ServiceState::Off(text) => ("Off", Tone::Neutral, text),
        ServiceState::Failed(text) => ("Failed", Tone::Danger, text),
    }
}

#[route(GET)]
pub async fn services(cx: &Cx) -> Result<Response> {
    let checked = state(cx)
        .system_health
        .services(&signed_in(cx).actor())
        .await
        .or_http()?;
    let when = date_time(checked.checked_at);
    fragment(
        cx,
        view! {
            <ul class="divide-y divide-slate-200 rounded-xl border border-slate-200 bg-white shadow-sm">
                for service in &checked.services {
                    let (label, tone, text) = shown(&service.state);
                    let took = format!("{}\u{a0}ms", number(service.took_ms));
                    <li class="flex items-start justify-between gap-4 px-4 py-3">
                        <div class="min-w-0">
                            <p class="font-medium text-slate-900">(service.name)</p>
                            <p class="mt-0.5 text-sm break-words text-slate-500">(text)</p>
                        </div>
                        <div class="shrink-0 text-right">
                            badge(label: label, tone: tone)
                            if !matches!(service.state, ServiceState::Off(_)) {
                                <p class="mt-1 text-xs text-slate-400">(took.as_str())</p>
                            }
                        </div>
                    </li>
                }
            </ul>
            <div class="mt-3 flex flex-wrap items-center gap-3">
                <button type="button" class=(SECONDARY_BUTTON) hx-get=(href!(services)) hx-target="#services" hx-swap="innerHTML">"Check again"</button>
                <p class="text-xs text-slate-500">"Checked " (when.as_str()) ", at most once a minute."</p>
            </div>
        },
    )
    .await
}
