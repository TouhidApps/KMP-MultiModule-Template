//! What admins may do in this feature. Keys are stored in roles: never rename one.

use crate::shared::{Permission, PermissionGroup, PermissionInfo};

pub const VIEW: Permission = Permission::new("emails.view");
pub const MANAGE: Permission = Permission::new("emails.manage");

pub const GROUP: PermissionGroup = PermissionGroup {
    label: "Emails",
    permissions: &[
        PermissionInfo {
            permission: VIEW,
            label: "View",
            description: "See the text of every email the server sends.",
        },
        PermissionInfo {
            permission: MANAGE,
            label: "Manage",
            description: "Change email texts, send tests to yourself, go back to the built-in text.",
        },
    ],
};
