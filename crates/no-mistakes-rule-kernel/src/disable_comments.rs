//! Shared suppression grammar for the core index and standalone rule hosts.
use crate::suppression::SuppressionIndex;
use no_mistakes_ts_facts::comment_parser::{
    comment_body, leading_comment_text, line_comment_start, rule_part_matches, CommentKind,
    LineCommentScanState,
};

mod directives;
mod header;
mod written;
#[doc(hidden)]
pub use directives::{
    comment_rule_part, has_disable_line_comment_tracking, inline_rule_part,
    leading_next_line_rule_part, matching_disable_directive_tracking,
};
pub use directives::{matching_disable_directive, DisableDirective};
#[doc(hidden)]
pub use header::scan_file_directives;
#[doc(hidden)]
pub use written::block_is_alone;
pub use written::written_disable_directive;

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
pub fn named_rule(rule_part: &str) -> &str {
    rule_part
        .split(|ch: char| ch == ':' || ch.is_whitespace())
        .next()
        .unwrap_or("")
}

/// The names after the first in a comma-separated list, which ESLint reads and `check`
/// does not. The list ends at `--`, at `:`, or at an entry of several words: that is a
/// reason, and its words are not rule names.
#[doc(hidden)]
pub fn listed_rules(rule_part: &str) -> impl Iterator<Item = &str> {
    let list = rule_part.split("--").next().unwrap_or("");
    let list = list.split(':').next().unwrap_or("");
    list.split(',')
        .map(str::trim)
        .take_while(|entry| !entry.contains(char::is_whitespace))
        .skip(1)
        .filter(|entry| !entry.is_empty())
}
