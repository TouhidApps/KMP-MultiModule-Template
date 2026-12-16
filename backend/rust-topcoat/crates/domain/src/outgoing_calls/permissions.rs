//! What admins may do in this feature. Keys are stored in roles: never rename one.

use crate::shared::{Permission, PermissionGroup, PermissionInfo};

pub const VIEW: Permission = Permission::new("outgoing_calls.view");

pub const GROUP: PermissionGroup = PermissionGroup {
    label: "Outgoing calls",
    permissions: &[PermissionInfo {
        permission: VIEW,
        label: "View",
        description: "See the calls to push, email, sign-in and storage services, with their errors.",
    }],
};
