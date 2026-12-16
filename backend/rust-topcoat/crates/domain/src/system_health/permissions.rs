//! What admins may do in this feature. Keys are stored in roles: never rename one.

use crate::shared::{Permission, PermissionGroup, PermissionInfo};

pub const VIEW: Permission = Permission::new("system_health.view");

pub const GROUP: PermissionGroup = PermissionGroup {
    label: "System health",
    permissions: &[PermissionInfo {
        permission: VIEW,
        label: "View",
        description: "See the version, database, job queue and whether email, push and files work.",
    }],
};
