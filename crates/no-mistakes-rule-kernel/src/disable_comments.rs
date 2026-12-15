//! Shared suppression grammar for the core index and standalone rule hosts.
use crate::suppression::SuppressionIndex;
use no_mistakes_ts_facts::comment_parser::{
    comment_body, is_word_char, leading_comment_text, line_comment_start, rule_part_matches,
    CommentKind, LineCommentScanState,
};

mod directives;
#[doc(hidden)]
pub use directives::{
    comment_rule_part, has_disable_line_comment_tracking, inline_rule_part,
    leading_next_line_rule_part, matching_disable_directive_tracking,
};
pub use directives::{matching_disable_directive, DisableDirective};

/// Direct lookup for hosts that do not maintain a cached line index.
pub struct DirectiveSource<S>(pub S);

impl<S: AsRef<str>> SuppressionIndex for DirectiveSource<S> {
    fn matching(
        &self,
        rule: &str,
        line: Option<u32>,
        track_quotes: bool,
    ) -> Option<DisableDirective> {
        matching_disable_directive_tracking(self.0.as_ref(), line, rule, track_quotes)
    }
}

const DISABLE_FILE: &str = "no-mistakes-disable-file ";
pub const DISABLE_LINE: &str = "no-mistakes-disable-line ";
pub const DISABLE_NEXT_LINE: &str = "no-mistakes-disable-next-line ";

/// Returns `true` if the line immediately before `stmt_line` (1-based) contains
/// a `no-mistakes-disable-next-line <rule_id>` directive comment.
///
/// Matches:
/// - `// no-mistakes-disable-next-line <rule_id>`
/// - `// no-mistakes-disable-next-line <rule_id>: <reason>`
/// - `// no-mistakes-disable-next-line <rule_id> <reason>`
pub fn has_disable_comment(source: &str, stmt_line: u32, rule_id: &str) -> bool {
    if stmt_line < 2 {
        return false;
    }
    source
        .trim_start_matches('\u{FEFF}')
        .lines()
        .nth((stmt_line - 2) as usize)
        .and_then(next_line_rule_part)
        .is_some_and(|part| rule_part_matches(part, rule_id))
}

#[doc(hidden)]
pub fn next_line_rule_part(line: &str) -> Option<&str> {
    leading_comment_text(line.trim())?
        .strip_prefix(DISABLE_NEXT_LINE)
        .map(str::trim)
}

/// Returns `true` if `stmt_line` (1-based) contains a
/// `no-mistakes-disable-line <rule_id>` directive comment.
///
/// Matches:
/// - `// no-mistakes-disable-line <rule_id>`
/// - `// no-mistakes-disable-line <rule_id>: <reason>`
/// - `// no-mistakes-disable-line <rule_id> <reason>`
pub fn has_disable_line_comment(source: &str, stmt_line: u32, rule_id: &str) -> bool {
    directives::has_disable_line_comment_tracking(source, stmt_line, rule_id, true)
}

/// Returns `true` if a leading comment disables `rule_id` for the whole file.
///
/// Matches:
/// - `// no-mistakes-disable-file <rule_id>`
/// - `// no-mistakes-disable-file <rule_id>: <reason>`
/// - `// no-mistakes-disable-file <rule_id> <reason>`
pub fn has_disable_file_comment(source: &str, rule_id: &str) -> bool {
    disable_file_directive_line(source, rule_id).is_some()
}

fn disable_file_directive_line(source: &str, rule_id: &str) -> Option<u32> {
    disable_file_directive_line_at(source, rule_id, None)
}

#[doc(hidden)]
pub fn disable_file_directive_line_at(
    source: &str,
    rule_id: &str,
    expected: Option<u32>,
) -> Option<u32> {
    scan_file_directives(source, |line, part| {
        expected.is_none_or(|expected| expected == line) && rule_part_matches(part, rule_id)
    })
}

#[doc(hidden)]
pub fn scan_file_directives(
    source: &str,
    mut accept: impl FnMut(u32, &str) -> bool,
) -> Option<u32> {
    let mut in_block_comment = false;
    let mut saw_hash_attribute = false;

    for (index, line) in source.trim_start_matches('\u{FEFF}').lines().enumerate() {
        let mut rest = line.trim();

        loop {
            if rest.is_empty() {
                break;
            }

            if in_block_comment {
                let Some(end) = rest.find("*/") else {
                    break;
                };
                in_block_comment = false;
                rest = rest[end + 2..].trim();
                continue;
            }

            if rest.starts_with("/*") {
                let Some(end) = rest.find("*/") else {
                    in_block_comment = true;
                    break;
                };
                rest = rest[end + 2..].trim();
                continue;
            }

            let comment_prefix_is_slash = rest.starts_with("//");
            saw_hash_attribute |= hash_attribute_comment_line(rest);
            let rest = leading_comment_text(rest)?;
            let Some(after_directive) = rest.strip_prefix(DISABLE_FILE) else {
                break;
            };
            if saw_hash_attribute && comment_prefix_is_slash {
                return None;
            }
            let line = (index + 1) as u32;
            if accept(line, after_directive.trim()) {
                return Some(line);
            }
            break;
        }
    }

    None
}

fn hash_attribute_comment_line(line: &str) -> bool {
    line.starts_with("#![")
        || line
            .strip_prefix("#[")
            .and_then(|rest| rest.chars().next())
            .is_some_and(is_word_char)
}

#[doc(hidden)]
pub fn named_rule(rule_part: &str) -> &str {
    rule_part
        .split(|ch: char| ch == ':' || ch.is_whitespace())
        .next()
        .unwrap_or("")
}
