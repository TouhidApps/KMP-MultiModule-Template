//! What admins may do in this feature. Keys are stored in roles: never rename one.

use crate::shared::{Permission, PermissionGroup, PermissionInfo};

pub const VIEW: Permission = Permission::new("media.view");
pub const MANAGE: Permission = Permission::new("media.manage");

pub const GROUP: PermissionGroup = PermissionGroup {
    label: "Media library",
    permissions: &[
        PermissionInfo {
            permission: VIEW,
            label: "View",
            description: "Browse the library and pick images for pages, notices and banners.",
        },
        PermissionInfo {
            permission: MANAGE,
            label: "Manage",
            description: "Upload images, rename them and delete unused ones.",
        },
    ],
};
