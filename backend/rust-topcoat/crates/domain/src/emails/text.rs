//! `{{name}}` in a text.

/// One piece of a text.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Piece<'a> {
    Plain(&'a str),
    /// The name between the braces, trimmed.
    Value(&'a str),
    /// `{{` without `}}`: the rest of the text.
    Unclosed(&'a str),
}

pub(super) fn pieces(text: &str) -> Vec<Piece<'_>> {
    let mut found = Vec::new();
    let mut rest = text;
    while let Some(start) = rest.find("{{") {
        if start > 0 {
            found.push(Piece::Plain(&rest[..start]));
        }
        let Some(end) = rest[start..].find("}}") else {
            found.push(Piece::Unclosed(&rest[start..]));
            return found;
        };
        found.push(Piece::Value(rest[start + 2..start + end].trim()));
        rest = &rest[start + end + 2..];
    }
    if !rest.is_empty() {
        found.push(Piece::Plain(rest));
    }
    found
}

/// The text with its values filled in, in one pass: a value that itself
/// contains `{{…}}` is shown as it is. Unknown names stay visible.
pub(super) fn fill(text: &str, values: &[(&str, &str)]) -> String {
    pieces(text)
        .into_iter()
        .map(|piece| match piece {
            Piece::Plain(plain) | Piece::Unclosed(plain) => plain.to_owned(),
            Piece::Value(name) => values
                .iter()
                .find(|(key, _)| *key == name)
                .map_or_else(|| format!("{{{{{name}}}}}"), |(_, value)| (*value).into()),
        })
        .collect()
}

/// Whether the text shows this value.
pub(super) fn shows(text: &str, name: &str) -> bool {
    pieces(text).contains(&Piece::Value(name))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fills_values_once_and_keeps_what_it_does_not_know() {
        let values = [("code", "{{app}}"), ("app", "KMP")];

        assert_eq!(fill("{{code}} for {{ app }}!", &values), "{{app}} for KMP!");
        assert_eq!(fill("{{nope}} {{app", &values), "{{nope}} {{app");
        assert_eq!(fill("কোড {{app}}", &values), "কোড KMP");
        assert!(shows("a {{ code }}", "code"));
        assert!(!shows("a code", "code"));
    }
}
