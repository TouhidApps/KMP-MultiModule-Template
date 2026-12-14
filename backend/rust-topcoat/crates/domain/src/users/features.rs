//! Feature switches of the users module (`docs/features/feature-switches.md`).

use crate::features::FeatureDef;

/// New accounts. Off: the app hides sign-up and the API refuses to create
/// an account (`403 sign_up_closed`); people with an account still sign in.
pub const SIGN_UP: FeatureDef = FeatureDef {
    key: "users.sign_up",
    label: "New sign-ups",
    help: "When off, the app hides sign-up and the server creates no new accounts. People who already have one can still sign in.",
    default_on: true,
};

pub const ALL: &[FeatureDef] = &[SIGN_UP];
