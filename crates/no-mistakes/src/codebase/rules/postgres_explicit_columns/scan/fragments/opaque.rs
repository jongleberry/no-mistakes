use crate::codebase::postgres::embedded::CallSqlFragment;

const APPEND: &str = ".append(";

/// Whether an `append` whose argument cannot be recovered may change what the
/// joined text means. The extractor leaves no trace of such an append, so it
/// is found by counting `.append(` calls in the source between the pieces. A
/// hole before the last recovered piece may add columns, tables or aliases. A
/// hole after it only adds a trailing clause, unless the text is still inside
/// parentheses or ends at `ORDER BY`/`GROUP BY`.
pub(super) fn blocks_narrowing(
    fragments: &[CallSqlFragment],
    source: Option<&str>,
    text: &str,
) -> bool {
    let (Some(source), Some(first)) = (source, fragments.first()) else {
        return false;
    };
    let sites: Vec<usize> = fragments
        .iter()
        .filter_map(|fragment| fragment.append_site)
        .map(|site| site as usize)
        .collect();
    let Some(&last) = sites.iter().max() else {
        return false;
    };
    let from = first.span.0 as usize;
    let recovered_before = sites.iter().filter(|site| **site < last).count();
    if appends(source, from, last) > recovered_before {
        return true;
    }
    let end = scope_end(source, last);
    appends(source, last, end) > 1 && open_tail(text)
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

fn appends(source: &str, from: usize, to: usize) -> usize {
    source
        .get(from..to)
        .map_or(0, |text| text.matches(APPEND).count())
}

fn scope_end(source: &str, from: usize) -> usize {
    let mut depth = 0i64;
    for (at, ch) in source.get(from..).unwrap_or_default().char_indices() {
        match ch {
            '{' => depth += 1,
            '}' if depth == 0 => return from + at,
            '}' => depth -= 1,
            _ => {}
        }
    }
    source.len()
}
