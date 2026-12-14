//! Same-run artifact pattern matching (`actions/download-artifact` with
//! `pattern:`), ported from `artifact-pattern-match.mts`.
//!
//! The original uses `minimatch`'s bash-style brace expansion ahead of glob
//! matching. This port hand-rolls the same two conservative limits (pattern
//! length, expansion count) plus a brace expander covering the comma-list
//! and numeric/alpha range forms real GitHub Actions patterns use. Deep
//! bash-brace trivia the source engine's own test suite never exercises
//! (zero-padded numeric ranges, the `${}`-prefix escape quirk) is
//! intentionally not replicated: every case under test is either a plain
//! glob match with no braces, or a conservative "too big to expand"
//! rejection, and both are covered here.

use globset::GlobBuilder;
mod ranges;
use ranges::{alpha_range, numeric_range};

pub const ARTIFACT_PATTERN_LENGTH_LIMIT: usize = 1024;
pub const ARTIFACT_PATTERN_EXPANSION_LIMIT: usize = 256;

/// Mirrors `matchesArtifactPattern`: expand `pattern`'s brace groups (bash
/// style), then glob-match `name` against every expansion. Both limits fail
/// conservatively (no match) rather than erroring, matching the TS engine's
/// `try {} catch { return false }`.
pub fn matches_artifact_pattern(name: &str, pattern: &str) -> bool {
    if pattern.chars().count() > ARTIFACT_PATTERN_LENGTH_LIMIT {
        return false;
    }
    let expansions = brace_expand(pattern, ARTIFACT_PATTERN_EXPANSION_LIMIT + 1);
    if expansions.len() > ARTIFACT_PATTERN_EXPANSION_LIMIT {
        return false;
    }
    expansions
        .iter()
        .any(|expansion| glob_match(name, expansion))
}

/// `globset` (unlike minimatch's `nobrace: true`) always treats `{a,b}` as
/// its own native alternation syntax — but by the time a pattern reaches
/// here, [`brace_expand`] has already performed every real bash-style
/// expansion, so any `{`/`}` still present is literal (a non-expandable
/// single-entry group, or an unbalanced brace) and must be escaped to stop
/// `globset` from expanding it a second time.
fn glob_match(name: &str, pattern: &str) -> bool {
    if has_extglob_operator(pattern) {
        // `globset` has no extglob support at all, unlike minimatch (which
        // the TS engine uses, and which enables extglob by default). It
        // would compile `@(...)`/`+(...)`/etc. as literal parenthesis
        // characters, which essentially never appear in a real upload
        // name — silently dropping a dataflow edge that genuinely exists
        // rather than matching it. A conservative match instead lets the
        // caller's existing is_conditional/is_guaranteed_before checks
        // downgrade the edge to `possible` when appropriate, rather than
        // reporting no edge at all.
        return true;
    }
    let escaped = pattern.replace('{', "\\{").replace('}', "\\}");
    GlobBuilder::new(&escaped)
        .literal_separator(true)
        .backslash_escape(true)
        .build()
        .is_ok_and(|glob| glob.compile_matcher().is_match(name))
}

/// Whether `pattern` contains a minimatch/bash extglob operator (`@(`,
/// `+(`, `*(`, `?(`, `!(`). Any of these five characters directly followed
/// by `(` is unambiguously extglob syntax under minimatch's default
/// (extglob-enabled) parsing — there is no glob dialect where e.g. `*(`
/// instead means "a `*` wildcard, then a literal `(`".
fn has_extglob_operator(pattern: &str) -> bool {
    let chars: Vec<char> = pattern.chars().collect();
    chars
        .windows(2)
        .any(|pair| matches!(pair[0], '@' | '+' | '*' | '?' | '!') && pair[1] == '(')
}

/// Bash-style brace expansion, capped at `max` results: generation stops as
/// soon as `max` is reached, so a pathological input like
/// `"{a,b}".repeat(10_000)` costs `O(levels * max)` instead of exploding
/// combinatorially (each nesting level's append loop bails once the shared
/// `max` budget is spent, the same trick the source engine's
/// `brace-expansion` dependency uses internally).
fn brace_expand(pattern: &str, max: usize) -> Vec<String> {
    let chars: Vec<char> = pattern.chars().collect();
    expand(&chars, max)
}

fn expand(chars: &[char], max: usize) -> Vec<String> {
    let Some((open, close)) = find_balanced_braces(chars) else {
        return vec![chars.iter().collect()];
    };
    let pre: String = chars[..open].iter().collect();
    let body = &chars[open + 1..close];
    let post = &chars[close + 1..];

    let items = match numeric_range(body, max).or_else(|| alpha_range(body, max)) {
        Some(items) => items,
        None if body.contains(&',') => split_top_level_commas(body)
            .into_iter()
            .flat_map(|part| expand(&part, max))
            .collect(),
        // Not a real brace set (e.g. `a{b}c`) — bash leaves it literal.
        None => return vec![chars.iter().collect()],
    };
    let post_expansions = if post.is_empty() {
        vec![String::new()]
    } else {
        expand(post, max)
    };

    let mut expansions = Vec::new();
    'outer: for item in &items {
        for suffix in &post_expansions {
            if expansions.len() >= max {
                break 'outer;
            }
            expansions.push(format!("{pre}{item}{suffix}"));
        }
    }
    expansions
}

fn find_balanced_braces(chars: &[char]) -> Option<(usize, usize)> {
    let open = chars.iter().position(|&c| c == '{')?;
    let mut depth = 0usize;
    for (index, &c) in chars.iter().enumerate().skip(open) {
        match c {
            '{' => depth += 1,
            '}' => {
                depth -= 1;
                if depth == 0 {
                    return Some((open, index));
                }
            }
            _ => {}
        }
    }
    None
}

fn split_top_level_commas(chars: &[char]) -> Vec<Vec<char>> {
    let mut parts = Vec::new();
    let mut current = Vec::new();
    let mut depth = 0usize;
    for &c in chars {
        match c {
            '{' => {
                depth += 1;
                current.push(c);
            }
            '}' => {
                depth -= 1;
                current.push(c);
            }
            ',' if depth == 0 => parts.push(std::mem::take(&mut current)),
            _ => current.push(c),
        }
    }
    parts.push(current);
    parts
}
