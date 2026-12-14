//! What admins may do in this feature. Keys are stored in roles: never rename one.

use crate::shared::{Permission, PermissionGroup, PermissionInfo};

pub const VIEW: Permission = Permission::new("settings.view");
pub const MANAGE: Permission = Permission::new("settings.manage");

pub const GROUP: PermissionGroup = PermissionGroup {
    label: "Settings",
    permissions: &[
        PermissionInfo {
            permission: VIEW,
            label: "View",
            description: "See every setting.",
        },
        PermissionInfo {
            permission: MANAGE,
            label: "Manage",
            description: "Change settings. Some are sent to the app at once.",
        },
    ],
};
