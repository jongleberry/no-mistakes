use crate::download_integrity::words::case_patterns;
use std::borrow::Cow;

/// Blank the `case` patterns of `script` in `text`, which holds the same
/// characters at the same offsets, and end the command at each pattern's `)`.
/// A pattern with a substitution stays, because that runs a command.
pub(super) fn mask<'a>(script: &str, text: Cow<'a, str>) -> Cow<'a, str> {
    let patterns = case_patterns(script);
    if patterns.is_empty() {
        return text;
    }
    let mut chars: Vec<_> = text.chars().collect();
    for (start, close) in patterns {
        let pattern = &mut chars[start..close];
        let runs = pattern.contains(&'`') || pattern.windows(2).any(|pair| pair == ['$', '(']);
        if !runs {
            for ch in pattern {
                if *ch != '\n' {
                    *ch = ' ';
                }
            }
        }
        chars[close] = ';';
    }
    Cow::Owned(chars.into_iter().collect())
}
