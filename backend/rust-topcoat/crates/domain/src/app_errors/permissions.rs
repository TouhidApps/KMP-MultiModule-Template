//! What admins may do in this feature. Keys are stored in roles: never rename one.

use crate::shared::{Permission, PermissionGroup, PermissionInfo};

pub const VIEW: Permission = Permission::new("app_errors.view");
pub const MANAGE: Permission = Permission::new("app_errors.manage");

pub const GROUP: PermissionGroup = PermissionGroup {
    label: "App errors",
    permissions: &[
        PermissionInfo {
            permission: VIEW,
            label: "View",
            description: "See the errors and crashes the app reports, with their stack traces.",
        },
        PermissionInfo {
            permission: MANAGE,
            label: "Manage",
            description: "Resolve, ignore, reopen and delete app errors.",
        },
    ],
};
