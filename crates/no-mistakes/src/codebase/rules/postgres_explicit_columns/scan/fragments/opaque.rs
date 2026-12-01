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
    let code = without_comments(text);
    let tail = code.trim_end();
    let last_word = tail.split_whitespace().last().unwrap_or_default();
    depth > 0 || last_word.eq_ignore_ascii_case("by") || tail.ends_with(',')
}

/// Drops `--` and `/* */` comments so the last significant token is what
/// decides whether a clause is still open (`ORDER\nBY -- note`).
fn without_comments(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while !rest.is_empty() {
        if let Some(after) = rest.strip_prefix("--") {
            rest = after.find('\n').map_or("", |at| &after[at..]);
        } else if let Some(after) = rest.strip_prefix("/*") {
            rest = after.find("*/").map_or("", |at| &after[at + 2..]);
            out.push(' ');
        } else {
            let ch = rest.chars().next().unwrap_or_default();
            out.push(ch);
            rest = &rest[ch.len_utf8()..];
        }
    }
    out
}
