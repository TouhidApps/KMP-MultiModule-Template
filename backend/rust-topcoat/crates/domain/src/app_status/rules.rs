use super::model::{ReleasePolicy, UpdateType};

/// Decides which update dialog an install with `build` must show.
///
/// Builds are compared as integers, never as version strings
/// (`"1.10.0" < "1.9.0"` as text).
#[must_use]
pub fn resolve_update(policy: Option<&ReleasePolicy>, build: u32) -> UpdateType {
    let Some(policy) = policy else {
        return UpdateType::None;
    };
    if build < policy.min_supported_build {
        UpdateType::Force
    } else if build < policy.latest_build && policy.soft_update_enabled {
        UpdateType::Soft
    } else {
        UpdateType::None
    }
}

#[cfg(test)]
mod tests {
    use chrono::Utc;

    use super::*;
    use crate::app_status::Platform;

    fn policy(soft_update_enabled: bool) -> ReleasePolicy {
        ReleasePolicy {
            platform: Platform::Android,
            latest_version: "1.2.0".into(),
            latest_build: 15,
            min_supported_build: 10,
            store_url: "https://example.com".into(),
            soft_update_enabled,
            remind_after_hours: 24,
            message: None,
            updated_at: Utc::now(),
        }
    }

    #[test]
    fn no_policy_means_no_update() {
        assert_eq!(resolve_update(None, 1), UpdateType::None);
    }

    #[test]
    fn below_minimum_is_forced() {
        assert_eq!(resolve_update(Some(&policy(true)), 9), UpdateType::Force);
        assert_eq!(resolve_update(Some(&policy(false)), 9), UpdateType::Force);
    }

    #[test]
    fn between_minimum_and_latest_is_soft_only_when_enabled() {
        assert_eq!(resolve_update(Some(&policy(true)), 10), UpdateType::Soft);
        assert_eq!(resolve_update(Some(&policy(false)), 14), UpdateType::None);
    }

    #[test]
    fn latest_or_newer_needs_nothing() {
        assert_eq!(resolve_update(Some(&policy(true)), 15), UpdateType::None);
        assert_eq!(resolve_update(Some(&policy(true)), 99), UpdateType::None);
    }
}
