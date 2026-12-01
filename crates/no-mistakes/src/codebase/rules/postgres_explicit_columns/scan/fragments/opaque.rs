use crate::codebase::postgres::embedded::{CallSqlFragment, CallSqlFragmentAssembly};

/// Whether an unrecoverable `append` (an `Opaque` marker the extractor left in
/// the piece list) may change what the joined text means. A marker before the
/// last recovered piece may add columns, tables or aliases. A marker after it
/// only adds a trailing clause, unless the text is still inside parentheses or
/// ends at `ORDER BY`, `GROUP BY` or a comma. See the rule doc, "Split statements".
pub(super) fn blocks_narrowing(fragments: &[CallSqlFragment], text: &str) -> bool {
    let is_marker = |f: &CallSqlFragment| f.assembly == CallSqlFragmentAssembly::Opaque;
    let Some(first) = fragments.iter().position(is_marker) else {
        return false;
    };
    fragments[first..].iter().any(|f| !is_marker(f)) || open_tail(text)
}

fn open_tail(text: &str) -> bool {
    let depth = text.chars().fold(0i64, |depth, ch| match ch {
        '(' => depth + 1,
        ')' => depth - 1,
        _ => depth,
    });
    let tail = text.trim_end().to_ascii_lowercase();
    depth > 0 || tail.ends_with(" by") || tail.ends_with(',')
}
