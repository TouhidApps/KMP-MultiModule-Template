//! What admins may do in this feature. Keys are stored in roles: never rename one.

use crate::shared::{Permission, PermissionGroup, PermissionInfo};

pub const VIEW: Permission = Permission::new("web_analytics.view");

pub const GROUP: PermissionGroup = PermissionGroup {
    label: "Web analytics",
    permissions: &[PermissionInfo {
        permission: VIEW,
        label: "View",
        description: "See visits, page views, traffic sources and store button clicks of the website.",
    }],
};
