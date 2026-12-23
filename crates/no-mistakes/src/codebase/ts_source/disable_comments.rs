pub use no_mistakes_ts_analysis::text::byte_offset_to_line;
pub use no_mistakes_rule_kernel::disable_comments::{
    has_disable_comment, has_disable_file_comment, has_disable_line_comment,
    matching_disable_directive, written_disable_directive, DisableDirective,
};
use no_mistakes_rule_kernel::disable_comments::{
    disable_file_directive_line_at, named_rule, next_line_rule_part, scan_file_directives,
    DISABLE_LINE, DISABLE_NEXT_LINE,
};

#[path = "disable_comments/index.rs"]
mod disable_comment_index;
pub(crate) use disable_comment_index::DisableCommentIndex;
use disable_comment_index::rule_reason;
pub(crate) use disable_comment_index::project_directive;

#[path = "disable_comments/directives.rs"]
mod directives;
#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
use directives::{has_disable_line_comment_tracking, matching_disable_directive_tracking};

/// Index line suppressions in one lexical pass. Next-line directives deliberately
/// retain the leading-comment semantics of `has_disable_comment`.
pub(crate) fn disabled_statement_lines(source: &str, rule_id: &str) -> Vec<u32> {
    disabled_statement_lines_with_scan_observer(source, rule_id, || {})
}

// The no-op observer optimizes away in production; tests observe the actual
// scanner loop without conditional instrumentation in source code.
fn disabled_statement_lines_with_scan_observer(
    source: &str,
    rule_id: &str,
    mut scanned_line: impl FnMut(),
) -> Vec<u32> {
    if !source.contains(DISABLE_LINE) && !source.contains(DISABLE_NEXT_LINE) {
        return Vec::new();
    }
    let mut state = LineCommentScanState {
        track_quotes: true,
        ..LineCommentScanState::default()
    };
    let mut next_disabled = false;
    let mut line_count = 0;
    let mut disabled = Vec::new();
    for (index, line) in source.trim_start_matches('\u{FEFF}').lines().enumerate() {
        line_count = index + 1;
        scanned_line();
        let inline_disabled = directives::inline_rule_part(line, &mut state)
            .is_some_and(|part| rule_part_matches(part, rule_id));
        if next_disabled || inline_disabled {
            disabled.push((index + 1) as u32);
        }
        next_disabled =
            next_line_rule_part(line).is_some_and(|part| rule_part_matches(part, rule_id));
    }
    // Preserve next-line queries for an otherwise empty final line as well.
    if next_disabled {
        disabled.push((line_count + 1) as u32);
    }
    disabled
}

#[path = "disable_comments/inventory.rs"]
mod directive_inventory;
#[doc(hidden)]
pub use directive_inventory::{disable_directives, NamedDisableDirective};

use directive_inventory::text_directives;

#[path = "disable_comments/host/mod.rs"]
mod host;
pub(crate) use host::{
    comment_directives, host_directives, host_role, javascript_directives, matching as matching_host_directive,
    HostDirective, HostRole, Misplacement,
};

use no_mistakes_ts_analysis::comment_parser::line_comment_and_block_bodies;
#[path = "disable_comments/host_comments.rs"]
mod host_comments;
pub(crate) use host_comments::host_comments_for_path;
