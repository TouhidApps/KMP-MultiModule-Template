//! What admins may do in this feature. Keys are stored in roles: never rename one.

use crate::shared::{Permission, PermissionGroup, PermissionInfo};

pub const VIEW: Permission = Permission::new("admins.view");
pub const MANAGE: Permission = Permission::new("admins.manage");

pub const GROUP: PermissionGroup = PermissionGroup {
    label: "Admins",
    permissions: &[
        PermissionInfo {
            permission: VIEW,
            label: "View",
            description: "See admin accounts.",
        },
        PermissionInfo {
            permission: MANAGE,
            label: "Manage",
            description: "Approve, disable and enable admins and change their role.",
        },
    ],
};
