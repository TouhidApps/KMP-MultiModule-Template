//! Checking a translated form field once for every feature.

use app_core::{
    error::FieldErrors,
    locale::{Locales, Localized},
};

/// Checks one translated field (`title`) and records each problem under the
/// form's field name (`title[bn]`, or `title` for the field as a whole).
/// Returns the trimmed text, or an empty value when there was a problem.
pub fn check_localized(
    errors: &mut FieldErrors,
    name: &str,
    value: Localized,
    locales: &Locales,
    required: bool,
    max_chars: usize,
) -> Localized {
    value
        .validate(locales, required, max_chars)
        .unwrap_or_else(|problems| {
            for problem in problems {
                let field = problem
                    .locale
                    .map_or_else(|| name.to_owned(), |locale| format!("{name}[{locale}]"));
                errors.entry(field).or_default().push(problem.message);
            }
            Localized::new()
        })
}
