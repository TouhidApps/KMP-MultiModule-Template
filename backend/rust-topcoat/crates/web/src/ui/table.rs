use topcoat::{
    Result,
    context::Cx,
    view::{Child, View, class, component, view},
};

/// Hides a cell of a [`Column::secondary`] column on phones. Use it on the
/// row's `<td>` so cells line up with the header.
pub const SECONDARY_CELL: &str = "hidden md:table-cell";

/// Shows content on phones only: the secondary columns' content, moved under
/// the main cell of the row.
pub const PHONE_ONLY: &str = "md:hidden";

/// A table column.
#[derive(Debug, Clone, Copy)]
pub struct Column {
    label: &'static str,
    on_phones: bool,
}

impl Column {
    /// Always shown.
    #[must_use]
    pub const fn main(label: &'static str) -> Self {
        Self {
            label,
            on_phones: true,
        }
    }

    /// Hidden below the `md` breakpoint (768px).
    #[must_use]
    pub const fn secondary(label: &'static str) -> Self {
        Self {
            label,
            on_phones: false,
        }
    }
}

/// A table shell. Pass the columns and the `<tr>` rows as children.
///
/// On phones, secondary columns are hidden and the table scrolls sideways if
/// it is still too wide, so no cell (and no action button) is ever cut off.
#[component]
pub async fn data_table(
    cx: &Cx,
    columns: &[Column],
    body_id: &str,
    #[default] child: Child<'_>,
) -> Result<impl View> {
    Ok(view! {
        <div class="overflow-hidden rounded-xl border border-slate-200 bg-white shadow-sm">
            <div class="overflow-x-auto">
                <table class="min-w-full divide-y divide-slate-200 text-sm">
                    <thead class="bg-slate-50">
                        <tr>
                            for column in columns {
                                <th scope="col" class=(class!(
                                    "px-4 py-3 text-left font-semibold whitespace-nowrap text-slate-600",
                                    SECONDARY_CELL if !column.on_phones,
                                ))>(column.label)</th>
                            }
                        </tr>
                    </thead>
                    <tbody id=(body_id) class="divide-y divide-slate-100">(child)</tbody>
                </table>
            </div>
        </div>
    })
}

/// The last row of a page: when it scrolls into view, htmx replaces it with
/// the next page of rows (infinite scroll). Renders nothing on the last page.
#[component]
pub async fn load_more_row(cx: &Cx, next_url: Option<String>, colspan: u32) -> Result<impl View> {
    Ok(view! {
        if let Some(url) = next_url {
            <tr hx-get=(url) hx-trigger="revealed" hx-swap="outerHTML">
                <td colspan=(colspan.to_string()) class="px-4 py-4 text-center text-sm text-slate-400">
                    <span class="htmx-indicator">"Loading more…"</span>
                </td>
            </tr>
        }
    })
}
