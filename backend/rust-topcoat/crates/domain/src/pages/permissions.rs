//! What admins may do in this feature. Keys are stored in roles: never rename one.

use crate::shared::{Permission, PermissionGroup, PermissionInfo};

pub const VIEW: Permission = Permission::new("pages.view");
pub const MANAGE: Permission = Permission::new("pages.manage");

pub const GROUP: PermissionGroup = PermissionGroup {
    label: "Pages",
    permissions: &[
        PermissionInfo {
            permission: VIEW,
            label: "View",
            description: "See every page, drafts included.",
        },
        PermissionInfo {
            permission: MANAGE,
            label: "Manage",
            description: "Create, edit, publish and delete pages.",
        },
    ],
};
