//! What admins may do in this feature. Keys are stored in roles: never rename one.

use crate::shared::{Permission, PermissionGroup, PermissionInfo};

pub const VIEW: Permission = Permission::new("server_errors.view");
pub const MANAGE: Permission = Permission::new("server_errors.manage");

pub const GROUP: PermissionGroup = PermissionGroup {
    label: "Server errors",
    permissions: &[
        PermissionInfo {
            permission: VIEW,
            label: "View",
            description: "See the errors of this server, with technical details such as database messages.",
        },
        PermissionInfo {
            permission: MANAGE,
            label: "Manage",
            description: "Resolve, ignore, reopen and delete server errors.",
        },
    ],
};
