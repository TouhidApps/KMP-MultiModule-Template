//! What admins may do in this feature. Keys are stored in roles: never rename one.

use crate::shared::{Permission, PermissionGroup, PermissionInfo};

pub const VIEW: Permission = Permission::new("rate_limits.view");

pub const GROUP: PermissionGroup = PermissionGroup {
    label: "Rate limits",
    permissions: &[PermissionInfo {
        permission: VIEW,
        label: "View",
        description: "See who calls the API most and which calls were refused, with IP addresses.",
    }],
};
