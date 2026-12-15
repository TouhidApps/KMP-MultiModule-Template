//! What admins may do in this feature. Keys are stored in roles: never rename one.

use crate::shared::{Permission, PermissionGroup, PermissionInfo};

pub const VIEW: Permission = Permission::new("users.view");
pub const MANAGE: Permission = Permission::new("users.manage");
pub const EXPORT: Permission = Permission::new("users.export");

pub const GROUP: PermissionGroup = PermissionGroup {
    label: "App users",
    permissions: &[
        PermissionInfo {
            permission: VIEW,
            label: "View",
            description: "See the user directory and user details.",
        },
        PermissionInfo {
            permission: MANAGE,
            label: "Manage",
            description: "Suspend and reactivate users, and sign them out everywhere.",
        },
        PermissionInfo {
            permission: EXPORT,
            label: "Export",
            description: "Download the user list as a CSV file (emails and names).",
        },
    ],
};
