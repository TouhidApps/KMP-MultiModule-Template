//! What admins may do in this feature. Keys are stored in roles: never rename one.

use crate::shared::{Permission, PermissionGroup, PermissionInfo};

pub const VIEW: Permission = Permission::new("app_analytics.view");

pub const GROUP: PermissionGroup = PermissionGroup {
    label: "App analytics",
    permissions: &[PermissionInfo {
        permission: VIEW,
        label: "View",
        description: "See active installs, top screens, clicks, events and app versions.",
    }],
};
