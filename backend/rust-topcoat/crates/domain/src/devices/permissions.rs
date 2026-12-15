//! What admins may do in this feature. Keys are stored in roles: never rename one.

use crate::shared::{Permission, PermissionGroup, PermissionInfo};

pub const VIEW: Permission = Permission::new("devices.view");
pub const MANAGE: Permission = Permission::new("devices.manage");

pub const GROUP: PermissionGroup = PermissionGroup {
    label: "Devices",
    permissions: &[
        PermissionInfo {
            permission: VIEW,
            label: "View",
            description: "See app installs: platform, app version, language and push status.",
        },
        PermissionInfo {
            permission: MANAGE,
            label: "Mark test devices",
            description: "Mark phones as test devices, which get test sends of pushes.",
        },
    ],
};
