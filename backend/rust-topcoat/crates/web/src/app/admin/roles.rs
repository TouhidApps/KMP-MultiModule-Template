//! `GET /roles`: roles and how many admins have each. Needs `roles.manage`.
//!
//! - `roles/new.rs`: create a role.
//! - `roles/role_id.rs`: edit or delete one.
//!
//! The permission matrix comes from `app_domain::registry::permission_catalog`,
//! so a new feature's permissions appear here without UI changes.

pub mod new;
pub mod role_id;

use std::collections::BTreeSet;

use app_core::error::{AppError, FieldErrors};
use app_domain::{
    access::{Role, RoleInput, permissions::MANAGE},
    shared::PermissionSet,
};
use topcoat::{
    Result,
    context::Cx,
    router::{href, page},
    view::{View, component, element_id, view},
};

use crate::{
    auth::signed_in,
    http::{ResultExt, to_http},
    state::state,
    ui::{
        Column, PHONE_ONLY, SECONDARY_CELL, Tone, alert, badge, data_table, first_error,
        page_header, submit_button, text_field, textarea_field,
    },
};

crate::auth::permission_layer!(MANAGE);

/// This section in the sidebar ([`crate::modules`]).
pub const MODULE: crate::modules::WebModule = crate::modules::WebModule {
    key: "roles",
    nav: &[crate::modules::NavEntry {
        label: "Roles",
        section: crate::modules::NavSection::Administration,
        permission: Some(MANAGE),
        href: |cx| topcoat::router::href!(index).resolve(cx),
        exact: false,
    }],
};

const HEADERS: [Column; 4] = [
    Column::main("Role"),
    Column::secondary("Permissions"),
    Column::secondary("Admins"),
    Column::main(""),
];

#[page]
pub async fn index(cx: &Cx) -> Result<impl View> {
    let roles = state(cx).roles.list().await.or_http()?;

    Ok(view! {
        page_header(title: "Roles", subtitle: Some("What each admin can see and change."),
            <a href=(href!(new::page)) class="rounded-lg bg-brand-600 px-4 py-3 text-sm font-semibold text-white shadow-sm hover:bg-brand-700 sm:py-2">
                "New role"
            </a>
        )
        data_table(columns: &HEADERS, body_id: "role-rows",
            #[key(summary.role.id.as_u128())]
            for summary in &roles {
                <tr class="hover:bg-slate-50">
                    <td class="px-4 py-3">
                        <p class="flex items-center gap-2 font-medium">
                            (summary.role.name.as_str())
                            if summary.role.builtin.is_some() {
                                badge(label: "Built-in")
                            }
                        </p>
                        <p class="text-xs text-slate-500">(summary.role.description.as_str())</p>
                        <p class=(format!("mt-1 text-xs text-slate-500 {PHONE_ONLY}"))>
                            (permission_summary(&summary.role.permissions)) " · " (admin_count(summary.admin_count))
                        </p>
                    </td>
                    <td class=(format!("px-4 py-3 text-slate-600 {SECONDARY_CELL}"))>(permission_summary(&summary.role.permissions))</td>
                    <td class=(format!("px-4 py-3 text-slate-600 {SECONDARY_CELL}"))>(summary.admin_count.to_string())</td>
                    <td class="px-4 py-3 text-right">
                        <a
                            href=(href!(role_id::edit, role_id: summary.role.id))
                            class="inline-block rounded-lg px-3 py-3 text-sm font-semibold ring-1 ring-slate-300 hover:bg-slate-50 sm:py-2 sm:text-xs"
                        >
                            if summary.role.is_owner() { "View" } else { "Edit" }
                        </a>
                    </td>
                </tr>
            }
        )
    })
}

fn permission_summary(permissions: &PermissionSet) -> String {
    match permissions {
        PermissionSet::All => "Every permission".to_owned(),
        PermissionSet::Only(keys) if keys.len() == 1 => "1 permission".to_owned(),
        PermissionSet::Only(keys) => format!("{} permissions", keys.len()),
    }
}

fn admin_count(count: u64) -> String {
    if count == 1 {
        "1 admin".to_owned()
    } else {
        format!("{count} admins")
    }
}

/// The form values, kept as typed so a failed submit shows them again.
#[derive(Debug, Default)]
pub struct RoleValues {
    pub name: String,
    pub description: String,
    pub permissions: BTreeSet<String>,
}

impl RoleValues {
    /// Reads the urlencoded pairs. Checkboxes repeat the `permissions` key,
    /// which a struct cannot hold, so the form is read as pairs.
    #[must_use]
    pub fn from_pairs(pairs: Vec<(String, String)>) -> Self {
        let mut values = Self::default();
        for (key, value) in pairs {
            match key.as_str() {
                "name" => values.name = value,
                "description" => values.description = value,
                "permissions" => {
                    values.permissions.insert(value);
                }
                _ => {}
            }
        }
        values
    }

    #[must_use]
    pub fn to_input(&self) -> RoleInput {
        RoleInput {
            name: self.name.clone(),
            description: self.description.clone(),
            permissions: self.permissions.iter().cloned().collect(),
        }
    }
}

impl From<&Role> for RoleValues {
    fn from(role: &Role) -> Self {
        Self {
            name: role.name.clone(),
            description: role.description.clone(),
            permissions: role.permissions.keys().map(str::to_owned).collect(),
        }
    }
}

/// Validation errors stay in the form; anything else becomes an HTTP error.
pub fn field_errors(error: AppError) -> Result<FieldErrors> {
    match error {
        AppError::Validation(fields) => Ok(fields),
        other => Err(to_http(other)),
    }
}

/// Name, description and the permission matrix. Posts with htmx and swaps
/// itself on errors; on success the server redirects.
///
/// Permissions the signed-in admin does not hold are shown but disabled:
/// nobody grants what they do not have.
#[component]
pub async fn role_form(
    cx: &Cx,
    action: &str,
    values: &RoleValues,
    errors: &FieldErrors,
    submit_label: &str,
) -> Result<impl View> {
    let mine = &signed_in(cx).role.permissions;
    let catalog = state(cx).roles.catalog();
    let permissions_error = first_error(errors, "permissions");

    Ok(view! {
        <form method="post" action=(action) hx-post=(action) hx-swap="outerHTML" class="space-y-6">
            <div class="grid gap-4 rounded-xl border border-slate-200 bg-white p-4 shadow-sm sm:p-6">
                text_field(label: "Name", name: "name", value: values.name.as_str(), required: true, error: first_error(errors, "name"))
                textarea_field(label: "Description", name: "description", value: values.description.as_str(), error: first_error(errors, "description"), hint: Some("Optional. Shown in the roles list."))
            </div>

            <section class="space-y-3">
                <div>
                    <h2 class="text-lg font-semibold">"Permissions"</h2>
                    <p class="text-sm text-slate-500">"Choosing “Manage” also gives “View”."</p>
                </div>
                if let Some(error) = permissions_error {
                    alert(message: error, tone: Tone::Danger)
                }
                <div class="grid gap-4 md:grid-cols-2">
                    #[key(group.label)]
                    for group in catalog.groups() {
                        <fieldset class="rounded-xl border border-slate-200 bg-white p-4 shadow-sm">
                            <legend class="px-1 text-sm font-semibold">(group.label)</legend>
                            <div class="mt-2 space-y-3">
                                #[key(info.permission.key())]
                                for info in group.permissions {
                                    permission_checkbox(
                                        key: info.permission.key(),
                                        label: info.label,
                                        description: info.description,
                                        checked: values.permissions.contains(info.permission.key()),
                                        allowed: mine.contains(info.permission),
                                    )
                                }
                            </div>
                        </fieldset>
                    }
                </div>
            </section>

            <div class="flex flex-wrap items-center gap-3">
                submit_button(label: submit_label)
                <a href=(href!(index)) class="px-3 py-3 text-sm font-medium text-slate-600 hover:text-slate-900 sm:py-2">"Cancel"</a>
            </div>
        </form>
    })
}

#[component]
async fn permission_checkbox(
    cx: &Cx,
    key: &str,
    label: &str,
    description: &str,
    checked: bool,
    allowed: bool,
) -> Result<impl View> {
    let id = element_id(cx);
    Ok(view! {
        <div class="flex gap-3">
            <input
                id=(&id)
                type="checkbox"
                name="permissions"
                value=(key)
                checked=(checked)
                disabled=(!allowed)
                class="mt-0.5 size-5 shrink-0 rounded border-slate-300 text-brand-600 focus:ring-brand-600 disabled:opacity-40 sm:size-4"
            >
            <label for=(&id) class="text-sm">
                <span class="font-medium text-slate-800">(label)</span>
                <span class="block text-xs text-slate-500">(description)</span>
                if !allowed {
                    <span class="block text-xs text-amber-700">"You do not have this permission, so you cannot give it."</span>
                }
            </label>
        </div>
    })
}
