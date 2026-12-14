//! What admins may do in this feature. Keys are stored in roles: never rename one.

use crate::shared::{Permission, PermissionGroup, PermissionInfo};

pub const MANAGE: Permission = Permission::new("roles.manage");

pub const GROUP: PermissionGroup = PermissionGroup {
    label: "Roles",
    permissions: &[PermissionInfo {
        permission: MANAGE,
        label: "Manage",
        description: "Create, edit and delete roles. Nobody can grant a permission they do not have.",
    }],
};
