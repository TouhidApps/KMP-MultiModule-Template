//! What admins may do in this feature. Keys are stored in roles: never rename one.

use crate::shared::{Permission, PermissionGroup, PermissionInfo};

pub const VIEW: Permission = Permission::new("app_status.view");
pub const MANAGE: Permission = Permission::new("app_status.manage");

pub const GROUP: PermissionGroup = PermissionGroup {
    label: "App status",
    permissions: &[
        PermissionInfo {
            permission: VIEW,
            label: "View",
            description: "See maintenance mode and the update policy.",
        },
        PermissionInfo {
            permission: MANAGE,
            label: "Manage",
            description: "Turn maintenance on or off and change the update policy.",
        },
    ],
};
