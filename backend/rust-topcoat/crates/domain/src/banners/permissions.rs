//! What admins may do in this feature. Keys are stored in roles: never rename one.

use crate::shared::{Permission, PermissionGroup, PermissionInfo};

pub const VIEW: Permission = Permission::new("banners.view");
pub const MANAGE: Permission = Permission::new("banners.manage");

pub const GROUP: PermissionGroup = PermissionGroup {
    label: "Promo banners",
    permissions: &[
        PermissionInfo {
            permission: VIEW,
            label: "View",
            description: "See every banner and its click count.",
        },
        PermissionInfo {
            permission: MANAGE,
            label: "Manage",
            description: "Create, edit, end and delete banners.",
        },
    ],
};
