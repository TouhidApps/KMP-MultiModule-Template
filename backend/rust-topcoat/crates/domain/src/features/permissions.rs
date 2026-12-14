//! What admins may do in this feature. Keys are stored in roles: never rename one.

use crate::shared::{Permission, PermissionGroup, PermissionInfo};

pub const VIEW: Permission = Permission::new("features.view");
pub const MANAGE: Permission = Permission::new("features.manage");

pub const GROUP: PermissionGroup = PermissionGroup {
    label: "Feature switches",
    permissions: &[
        PermissionInfo {
            permission: VIEW,
            label: "View",
            description: "See which app features are on, and for whom.",
        },
        PermissionInfo {
            permission: MANAGE,
            label: "Manage",
            description: "Turn app features on or off, by platform, build and rollout.",
        },
    ],
};
