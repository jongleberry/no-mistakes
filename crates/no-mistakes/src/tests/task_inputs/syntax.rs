//! Rewrites each tool's glob syntax the way the tool does before matching.
//!
//! Turbo parses with `wax`, so `compile` hands it the rewritten text. Nx turns its extended
//! groups into `globset` syntax by rules of its own (`+(a|b)` matches one of them, once), in
//! native code it does not publish: `globset`, `wax`, `glob` and `fast-glob` read no such
//! groups, and shell `extglob` crates such as `ferralk-glob` read `+(...)` as a repetition. So
//! that rewrite is repeated here. `Err` names a construct it does not cover.

use regex::Regex;
use std::sync::LazyLock;

/// The rewrites Turbo's `fix_glob_pattern` applies to a `**` that shares a path segment.
static GLOBSTAR_REWRITES: LazyLock<[(Regex, &str); 3]> = LazyLock::new(|| {
    let rewrite = |pattern, with| (Regex::new(pattern).expect("static regex"), with);
    [
        rewrite(r"\*\*(?:/\*\*)+", "**"),
        rewrite(r"\*\*(?P<suffix>[^*/]+)", "**/*${suffix}"),
        rewrite(r"(?P<prefix>[^*/]+)\*\*", "${prefix}*/**"),
    ]
});

/// What Turbo's walker parses: its `**` rewrites applied.
pub(super) fn turbo_spelling(pattern: &str) -> String {
    let mut rewritten = pattern.to_string();
    for (regex, with) in GLOBSTAR_REWRITES.iter() {
        rewritten = regex.replace(&rewritten, *with).into_owned();
    }
    rewritten
}

/// Nx matches with `globset` after rewriting its extended groups.
pub(super) fn nx_spellings(pattern: &str, negated: bool) -> Result<Vec<String>, String> {
    let unsupported = |what: &str| Err(format!("{what} is not supported"));
    let mut out = String::with_capacity(pattern.len());
    let mut rest = pattern;
    while let Some(next) = rest.chars().next() {
        let mut taken = next.len_utf8();
        let operator = rest[taken..].starts_with('(').then_some(next);
        match (next, operator) {
            ('\\', _) => {
                taken += rest[taken..].chars().next().map_or(0, char::len_utf8);
                out.push_str(&rest[..taken]);
            }
            ('[', _) => {
                // The first member may itself be `]`.
                taken = rest
                    .char_indices()
                    .skip(2)
                    .find(|(_, c)| *c == ']')
                    .map_or(rest.len(), |(index, _)| index + 1);
                if rest[..taken].contains("[:") {
                    return unsupported("a POSIX character class");
                }
                out.push_str(&rest[..taken]);
            }
            ('{', _) if rest.split('}').next().unwrap_or(rest).contains("..") => {
                return unsupported("a brace range");
            }
            (_, Some('!')) => return unsupported("a negated `!(...)` group"),
            (_, Some('*')) => return unsupported("a `*(...)` group"),
            (_, Some('?' | '@' | '+')) | ('(', _) => {
                let open = usize::from(next != '(');
                let Some(close) = rest.find(')') else {
                    return unsupported("an unclosed group");
                };
                let inner = &rest[open + 1..close];
                if inner.contains('(') {
                    return unsupported("a nested group");
                }
                let items = inner.replace('|', ",");
                out.push('{');
                if next == '?' {
                    out.push(',');
                }
                out.push_str(&items);
                // Nx reads a bare `(a|b)` as a choice. Keep matching the parentheses
                // literally too, except in an exclusion.
                if next == '(' && !negated {
                    out.push_str(&format!(",({inner})"));
                }
                out.push('}');
                taken = close + 1;
            }
            _ => out.push(next),
        }
        rest = &rest[taken..];
    }
    Ok(vec![out])
}
