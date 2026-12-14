//! `GET /roles/{role_id}`, `POST ./update` and `POST ./delete`.
//!
//! The Owner role, and roles with permissions the signed-in admin does not
//! hold, are shown read-only.

use app_core::error::FieldErrors;
use app_domain::{access::Role, shared::PermissionSet};
use topcoat::{
    Result,
    context::Cx,
    router::{content::Form, href, module_param, page, response::Response, route},
    view::{View, component, view},
};
use uuid::Uuid;

use super::{RoleValues, field_errors, index, role_form};
use crate::{
    auth::signed_in,
    http::{ResultExt, fragment, navigate},
    state::state,
    ui::{Tone, alert, badge, page_header},
};

module_param!(pub role_id: Uuid else not_found);

#[page]
pub async fn edit(cx: &Cx) -> Result<impl View> {
    let app = state(cx);
    let role = app.roles.get(*role_id(cx)?).await.or_http()?;
    let editable = !role.is_owner() && signed_in(cx).role.permissions.covers(&role.permissions);
    let action = href!(update, role_id: role.id).resolve(cx);
    let subtitle = role.description.clone();
    let values = RoleValues::from(&role);
    let errors = FieldErrors::new();

    Ok(view! {
        page_header(title: role.name.as_str(), subtitle: Some(subtitle.as_str()))
        if editable {
            role_form(action: action.as_str(), values: &values, errors: &errors, submit_label: "Save role")
            if role.builtin.is_none() {
                delete_section(role: &role)
            }
        } else {
            read_only(role: &role)
        }
    })
}

#[route(POST "./update")]
pub async fn update(cx: &Cx, Form(pairs): Form<Vec<(String, String)>>) -> Result<Response> {
    let id = *role_id(cx)?;
    let values = RoleValues::from_pairs(pairs);
    let actor = signed_in(cx).actor();
    match state(cx).roles.update(&actor, id, &values.to_input()).await {
        Ok(_) => navigate(cx, &href!(index).resolve(cx)),
        Err(error) => {
            let errors = field_errors(error)?;
            let action = href!(update, role_id: id).resolve(cx);
            fragment(
                cx,
                view! { role_form(action: action.as_str(), values: &values, errors: &errors, submit_label: "Save role") },
            )
            .await
        }
    }
}

#[route(POST "./delete")]
pub async fn delete(cx: &Cx) -> Result<Response> {
    let actor = signed_in(cx).actor();
    state(cx)
        .roles
        .delete(&actor, *role_id(cx)?)
        .await
        .or_http()?;
    navigate(cx, &href!(index).resolve(cx))
}

#[component]
async fn delete_section(cx: &Cx, role: &Role) -> Result<impl View> {
    let url = href!(delete, role_id: role.id).resolve(cx);
    Ok(view! {
        <section class="mt-10 rounded-xl border border-rose-200 bg-white p-4 sm:p-6">
            <h2 class="text-sm font-semibold text-rose-800">"Delete role"</h2>
            <p class="mt-1 text-sm text-slate-600">"Only roles that no admin has can be deleted."</p>
            <form method="post" action=(url.as_str()) class="mt-4">
                <button
                    type="submit"
                    hx-post=(url.as_str())
                    hx-confirm="Delete this role? This cannot be undone."
                    class="rounded-lg px-4 py-3 text-sm font-semibold text-rose-700 ring-1 ring-rose-200 hover:bg-rose-50 sm:py-2"
                >"Delete role"</button>
            </form>
        </section>
    })
}

/// What the role may do, without a form.
#[component]
async fn read_only(cx: &Cx, role: &Role) -> Result<impl View> {
    let catalog = state(cx).roles.catalog();
    let message = if role.is_owner() {
        "The Owner role always has every permission, including ones added later. It cannot be changed."
    } else {
        "This role has permissions that you do not have, so you cannot change it."
    };
    Ok(view! {
        <div class="mb-6">alert(message: message, tone: Tone::Info)</div>
        <div class="grid gap-4 md:grid-cols-2">
            #[key(group.label)]
            for group in catalog.groups() {
                <section class="rounded-xl border border-slate-200 bg-white p-4 shadow-sm">
                    <h2 class="text-sm font-semibold">(group.label)</h2>
                    <ul class="mt-2 space-y-2">
                        #[key(info.permission.key())]
                        for info in group.permissions {
                            <li class="flex items-center justify-between gap-3 text-sm">
                                <span>(info.label)</span>
                                if role.permissions.contains(info.permission) {
                                    badge(label: "Allowed", tone: Tone::Success)
                                } else {
                                    badge(label: "No")
                                }
                            </li>
                        }
                    </ul>
                </section>
            }
        </div>
        if role.permissions == PermissionSet::All {
            <p class="mt-4 text-xs text-slate-500">"Owners also get every permission that a future feature adds."</p>
        }
    })
}
