//! What admins may do in this feature. Keys are stored in roles: never rename one.

use crate::shared::{Permission, PermissionGroup, PermissionInfo};

pub const VIEW: Permission = Permission::new("push.view");
pub const SEND: Permission = Permission::new("push.send");

pub const GROUP: PermissionGroup = PermissionGroup {
    label: "Push notifications",
    permissions: &[
        PermissionInfo {
            permission: VIEW,
            label: "View",
            description: "See pushes, their audience and their sent and opened counts.",
        },
        PermissionInfo {
            permission: SEND,
            label: "Write and send",
            description: "Write pushes, send tests, send or schedule them to app users, and stop them.",
        },
    ],
};
