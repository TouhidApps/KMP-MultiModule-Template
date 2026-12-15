//! What admins may do in this feature. Keys are stored in roles: never rename one.

use crate::shared::{Permission, PermissionGroup, PermissionInfo};

pub const VIEW: Permission = Permission::new("faqs.view");
pub const MANAGE: Permission = Permission::new("faqs.manage");

pub const GROUP: PermissionGroup = PermissionGroup {
    label: "FAQs",
    permissions: &[
        PermissionInfo {
            permission: VIEW,
            label: "View",
            description: "See every FAQ, hidden ones included, and export them.",
        },
        PermissionInfo {
            permission: MANAGE,
            label: "Manage",
            description: "Add, edit, reorder, hide, delete and import FAQs.",
        },
    ],
};
