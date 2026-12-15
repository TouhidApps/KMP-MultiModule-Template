//! What admins may do in this feature. Keys are stored in roles: never rename one.

use crate::shared::{Permission, PermissionGroup, PermissionInfo};

pub const VIEW: Permission = Permission::new("notices.view");
pub const MANAGE: Permission = Permission::new("notices.manage");

pub const GROUP: PermissionGroup = PermissionGroup {
    label: "Notices",
    permissions: &[
        PermissionInfo {
            permission: VIEW,
            label: "View",
            description: "See every notice: live, scheduled, ended and hidden.",
        },
        PermissionInfo {
            permission: MANAGE,
            label: "Manage",
            description: "Create, edit, end and delete notices.",
        },
    ],
};
