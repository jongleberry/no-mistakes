use super::{Hit, HitKind, Word};

pub(super) fn dynamic_abstention(line: usize, token: &str, command: &str) -> Hit {
    Hit {
        line,
        kind: HitKind::Unanalyzable {
            token: token.to_string(),
            detail: format!(
                "passes dynamic expansion `{token}` to `{command}`, so required arguments cannot be verified statically. Pass literal arguments or quote scalar values."
            ),
        },
    }
}

pub(super) fn positional_abstention(word: &Word, command: &str) -> Hit {
    Hit {
        line: word.line,
        kind: HitKind::Unanalyzable {
            token: word.text.clone(),
            detail: format!(
                "cannot determine whether `{}` is positional in `{command}` because expansion may change which arguments are options or option values.",
                word.text
            ),
        },
    }
}
