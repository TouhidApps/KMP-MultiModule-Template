//! What admins may do in this feature. Keys are stored in roles: never rename one.

use crate::shared::{Permission, PermissionGroup, PermissionInfo};

pub const VIEW: Permission = Permission::new("legal.view");
pub const EDIT: Permission = Permission::new("legal.edit");
/// Give to as few admins as possible: a published version is final.
pub const PUBLISH: Permission = Permission::new("legal.publish");

pub const GROUP: PermissionGroup = PermissionGroup {
    label: "Privacy and terms",
    permissions: &[
        PermissionInfo {
            permission: VIEW,
            label: "View",
            description: "See every version and how many users accepted it.",
        },
        PermissionInfo {
            permission: EDIT,
            label: "Edit drafts",
            description: "Write, change and delete drafts of the Privacy policy and Terms.",
        },
        PermissionInfo {
            permission: PUBLISH,
            label: "Publish",
            description: "Publish a draft. Published versions can never be changed.",
        },
    ],
};
