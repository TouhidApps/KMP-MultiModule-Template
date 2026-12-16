//! Which reports are the same error.

use std::sync::LazyLock;

use regex::Regex;

use crate::shared::sha256;

/// Frames compared. The top ones say where it broke; the rest say how the
/// app got there, which differs between screens.
const FRAMES: usize = 3;

/// What differs between builds and runs: the file position, addresses,
/// offsets and generated numbers.
static FRAME_NOISE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"\([^()]*:[^()]*\)\s*$|0x[0-9a-fA-F]+|\+ \d+|:\d+|\d+").expect("valid pattern")
});
/// Words with a number: ids, offsets, sizes, dates.
static NUMBERED: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\S*\d\S*").expect("valid pattern"));

fn frames(stack_trace: &str) -> Vec<String> {
    stack_trace
        .lines()
        .filter_map(|line| line.trim().strip_prefix("at "))
        .map(|frame| {
            let frame = FRAME_NOISE.replace_all(frame, "");
            frame.split_whitespace().collect::<Vec<_>>().join(" ")
        })
        .take(FRAMES)
        .collect()
}

/// The same class and tag, thrown at the same place. Without a stack trace
/// the message decides, with its numbers left out.
pub(super) fn fingerprint(
    exception_class: Option<&str>,
    tag: Option<&str>,
    message: &str,
    stack_trace: Option<&str>,
) -> [u8; 32] {
    let frames = stack_trace.map(frames).unwrap_or_default();
    let place = if frames.is_empty() {
        NUMBERED.replace_all(message, "#").into_owned()
    } else {
        frames.join("\n")
    };
    sha256(&[
        exception_class.unwrap_or_default(),
        tag.unwrap_or_default(),
        &place,
    ])
}

#[cfg(test)]
mod tests {
    use super::fingerprint;

    const CLASS: Option<&str> = Some("IllegalStateException");
    const TAG: Option<&str> = Some("profile");

    #[test]
    fn the_same_place_is_the_same_error_in_every_build_and_message() {
        let of = |message: &str, stack: &str| fingerprint(CLASS, TAG, message, Some(stack));
        let first = of(
            "User 1 missing",
            "X: User 1\n\tat a.B.c(B.kt:12)\n\tat a.D.e(D.kt:9)",
        );
        let newer = of(
            "User 2 missing",
            "X: User 2\n\tat a.B.c(B.kt:15)\n\tat a.D.e(D.kt:9)",
        );
        let elsewhere = of("User 1 missing", "X: User 1\n\tat a.B.other(B.kt:12)");
        let native = |address, offset| {
            of(
                "x",
                &format!("    at 0   App  {address}  kfun:a.B#c(){{}} + {offset} (/b/B.kt:1:2)"),
            )
        };

        assert_eq!(first, newer);
        assert_ne!(first, elsewhere);
        assert_eq!(native("0x104a", "12"), native("0x99ff", "40"));
    }

    #[test]
    fn without_a_stack_the_message_decides() {
        let of = |tag, message| fingerprint(None, tag, message, None);

        assert_eq!(of(TAG, "save 12 failed"), of(TAG, "save 99 failed"));
        assert_ne!(of(TAG, "save failed"), of(TAG, "load failed"));
        assert_ne!(of(TAG, "save failed"), of(Some("chat"), "save failed"));
    }
}
