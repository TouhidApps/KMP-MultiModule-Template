//! A notice as the app shows it, for the admin preview. The KMP app styles
//! its own card the same way: colour by severity, no close button when
//! critical.

use app_domain::notices::Severity;
use topcoat::{
    Result,
    context::Cx,
    view::{View, component, view},
};

use super::prose;

/// Border, background and accent per severity.
fn classes(severity: Severity) -> (&'static str, &'static str) {
    match severity {
        Severity::Info => ("border-brand-200 bg-brand-50", "text-brand-700"),
        Severity::Warning => ("border-amber-200 bg-amber-50", "text-amber-800"),
        Severity::Critical => ("border-rose-300 bg-rose-50", "text-rose-800"),
    }
}

fn icon(severity: Severity) -> &'static str {
    match severity {
        Severity::Info => "ℹ️",
        Severity::Warning => "⚠️",
        Severity::Critical => "⛔",
    }
}

#[component]
pub async fn notice_card(
    cx: &Cx,
    severity: Severity,
    title: &str,
    body: &str,
    image_url: Option<&str>,
    /// The language of the text, for `lang`.
    lang: &str,
) -> Result<impl View> {
    let (box_classes, accent) = classes(severity);
    Ok(view! {
        <article class=(format!("max-w-sm overflow-hidden rounded-2xl border shadow-sm {box_classes}")) lang=(lang)>
            if let Some(url) = image_url {
                <img src=(url) alt="" loading="lazy" class="aspect-[2/1] w-full object-cover">
            }
            <div class="p-4">
                <div class="flex items-start gap-3">
                    <span class="text-lg leading-6" aria-hidden="true">(icon(severity))</span>
                    <div class="min-w-0 flex-1">
                        <p class=(format!("text-xs font-semibold tracking-wide uppercase {accent}"))>(severity.label())</p>
                        <h3 class="mt-0.5 font-semibold text-slate-900">(title)</h3>
                        <div class="mt-1 text-sm">prose(source: body)</div>
                    </div>
                    if severity.dismissible() {
                        <span class="text-slate-400" title="Users can close it">"✕"</span>
                    }
                </div>
            </div>
        </article>
    })
}
