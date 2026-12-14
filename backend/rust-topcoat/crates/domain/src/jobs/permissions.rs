//! What admins may do in this feature. Keys are stored in roles: never rename one.

use crate::shared::{Permission, PermissionGroup, PermissionInfo};

pub const VIEW: Permission = Permission::new("jobs.view");
pub const MANAGE: Permission = Permission::new("jobs.manage");

pub const GROUP: PermissionGroup = PermissionGroup {
    label: "Background jobs",
    permissions: &[
        PermissionInfo {
            permission: VIEW,
            label: "View",
            description: "See queued, running and failed jobs and the schedules.",
        },
        PermissionInfo {
            permission: MANAGE,
            label: "Manage",
            description: "Retry, cancel and start jobs; pause and resume schedules.",
        },
    ],
};
