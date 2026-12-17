//! What admins may do in this feature. Keys are stored in roles: never rename one.

use crate::shared::{Permission, PermissionGroup, PermissionInfo};

pub const VIEW: Permission = Permission::new("landing.view");
pub const MANAGE: Permission = Permission::new("landing.manage");

pub const GROUP: PermissionGroup = PermissionGroup {
    label: "Landing page",
    permissions: &[
        PermissionInfo {
            permission: VIEW,
            label: "View",
            description: "See the content of the landing page in the admin.",
        },
        PermissionInfo {
            permission: MANAGE,
            label: "Edit",
            description: "Change the public landing page.",
        },
    ],
};
