//! Value objects and ports used by more than one feature.

mod actor;
mod csv;
mod email;
mod localized_input;
mod mail;
mod markdown;
mod schedule;
mod secrets;

pub use actor::{Actor, Permission, PermissionGroup, PermissionInfo, PermissionSet};
pub use csv::{CsvRecord, parse_csv};
pub use email::Email;
pub use localized_input::check_localized;
pub use mail::{Mailer, OutgoingEmail};
pub use markdown::{check_markdown, is_allowed_link, markdown_options};
pub use schedule::{
    ScheduleStatus, check_image_url, check_schedule, is_https_url, is_image_url,
    normalize_platforms, platform_names, shows_on,
};
pub use secrets::{SecretGenerator, hashes_match, sha256};
