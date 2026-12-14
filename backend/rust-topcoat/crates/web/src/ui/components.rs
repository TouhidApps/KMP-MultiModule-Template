use topcoat::{
    Result,
    context::Cx,
    view::{Child, View, class, component, view},
};

/// Colour intent shared by badges and alerts.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Tone {
    #[default]
    Neutral,
    Info,
    Success,
    Warning,
    Danger,
}

impl Tone {
    fn badge_classes(self) -> &'static str {
        match self {
            Self::Neutral => "bg-slate-100 text-slate-700 ring-slate-500/20",
            Self::Info => "bg-brand-50 text-brand-700 ring-brand-600/20",
            Self::Success => "bg-emerald-50 text-emerald-700 ring-emerald-600/20",
            Self::Warning => "bg-amber-50 text-amber-800 ring-amber-600/20",
            Self::Danger => "bg-rose-50 text-rose-700 ring-rose-600/20",
        }
    }

    fn alert_classes(self) -> &'static str {
        match self {
            Self::Neutral => "border-slate-200 bg-white text-slate-700",
            Self::Info => "border-brand-100 bg-brand-50 text-brand-700",
            Self::Success => "border-emerald-200 bg-emerald-50 text-emerald-800",
            Self::Warning => "border-amber-200 bg-amber-50 text-amber-900",
            Self::Danger => "border-rose-200 bg-rose-50 text-rose-800",
        }
    }
}

/// A small status pill, e.g. "Active" or "Suspended".
#[component]
pub async fn badge(cx: &Cx, label: &str, #[default] tone: Tone) -> Result<impl View> {
    Ok(view! {
        <span class=(class!(
            "inline-flex items-center rounded-md px-2 py-0.5 text-xs font-medium ring-1 ring-inset",
            tone.badge_classes(),
        ))>
            (label)
        </span>
    })
}

/// A message box. `role="alert"` makes screen readers announce it.
#[component]
pub async fn alert(cx: &Cx, message: &str, #[default] tone: Tone) -> Result<impl View> {
    Ok(view! {
        <div role="alert" class=(class!("rounded-lg border px-4 py-3 text-sm", tone.alert_classes()))>
            (message)
        </div>
    })
}

/// Page title, optional subtitle and optional actions on the right.
#[component]
pub async fn page_header(
    cx: &Cx,
    title: &str,
    #[default] subtitle: Option<&str>,
    #[default] child: Child<'_>,
) -> Result<impl View> {
    Ok(view! {
        <div class="mb-6 flex flex-wrap items-end justify-between gap-4">
            <div>
                <h1 class="text-2xl font-semibold tracking-tight">(title)</h1>
                if let Some(subtitle) = subtitle {
                    <p class="mt-1 text-sm text-slate-500">(subtitle)</p>
                }
            </div>
            <div class="flex items-center gap-2">(child)</div>
        </div>
    })
}

/// A KPI tile for the dashboard.
#[component]
pub async fn stat_card(
    cx: &Cx,
    label: &str,
    #[into] value: String,
    #[default] hint: Option<&str>,
) -> Result<impl View> {
    Ok(view! {
        <div class="card-lift rounded-xl border border-slate-200 bg-white p-4 shadow-sm sm:p-5">
            <p class="text-sm font-medium text-slate-500">(label)</p>
            <p class="mt-2 text-2xl font-semibold tracking-tight sm:text-3xl">(value)</p>
            if let Some(hint) = hint {
                <p class="mt-1 text-xs text-slate-400">(hint)</p>
            }
        </div>
    })
}

/// Shown instead of an empty table or list.
#[component]
pub async fn empty_state(cx: &Cx, title: &str, message: &str) -> Result<impl View> {
    Ok(view! {
        <div class="rounded-xl border border-dashed border-slate-300 bg-white px-6 py-12 text-center">
            <p class="text-sm font-semibold">(title)</p>
            <p class="mt-1 text-sm text-slate-500">(message)</p>
        </div>
    })
}
