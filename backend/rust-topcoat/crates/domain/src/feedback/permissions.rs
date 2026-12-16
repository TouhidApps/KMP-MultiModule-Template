//! What admins may do in this feature. Keys are stored in roles: never rename one.

use crate::shared::{Permission, PermissionGroup, PermissionInfo};

pub const VIEW: Permission = Permission::new("feedback.view");
pub const MANAGE: Permission = Permission::new("feedback.manage");

pub const GROUP: PermissionGroup = PermissionGroup {
    label: "Feedback",
    permissions: &[
        PermissionInfo {
            permission: VIEW,
            label: "View",
            description: "Read feedback, its screenshots and the private notes.",
        },
        PermissionInfo {
            permission: MANAGE,
            label: "Manage",
            description: "Change the status, add private notes, delete feedback.",
        },
    ],
};
