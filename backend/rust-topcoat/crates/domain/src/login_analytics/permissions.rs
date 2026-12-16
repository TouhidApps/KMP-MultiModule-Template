//! What admins may do in this feature. Keys are stored in roles: never rename one.

use crate::shared::{Permission, PermissionGroup, PermissionInfo};

pub const VIEW: Permission = Permission::new("login_analytics.view");

pub const GROUP: PermissionGroup = PermissionGroup {
    label: "Login analytics",
    permissions: &[PermissionInfo {
        permission: VIEW,
        label: "View",
        description: "See who tried to sign in, with IP addresses and devices, and the sign-up funnel.",
    }],
};
