//! What admins may do in this feature. Keys are stored in roles: never rename one.

use crate::shared::{Permission, PermissionGroup, PermissionInfo};

pub const VIEW: Permission = Permission::new("backups.view");
pub const MANAGE: Permission = Permission::new("backups.manage");

pub const GROUP: PermissionGroup = PermissionGroup {
    label: "Backups",
    permissions: &[
        PermissionInfo {
            permission: VIEW,
            label: "View",
            description: "See when the database was backed up. Only the Owner can download a backup.",
        },
        PermissionInfo {
            permission: MANAGE,
            label: "Back up now",
            description: "Start a backup outside the schedule.",
        },
    ],
};
