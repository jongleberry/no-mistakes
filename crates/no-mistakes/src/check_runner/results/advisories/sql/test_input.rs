//! Show the execution site even when no SQL prefix survived. Use the
//! prepared byte span, including type arguments and multiline calls.
use super::{reread_source, Path, SourceStore, SqlObligationVerdict};

pub(super) fn describe(root: &Path, sources: &SourceStore, row: &SqlObligationVerdict) -> String {
    if row.rule != "postgres-no-test-state-mutation" || row.file.ends_with(".rs") {
        return String::new();
    }
    let path = no_mistakes::config::resolve(root, row.file.as_ref());
    let source = reread_source(sources, &path);
    let (start, end) = row.span;
    let Some(text) = source
        .as_deref()
        .and_then(|s| s.get(start as usize..end as usize))
    else {
        return String::new();
    };
    // Keep a large statement bounded, without losing its exact location.
    let limit = text.floor_char_boundary(200);
    let excerpt = text[..limit]
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    let suffix = if limit < text.len() { "…" } else { "" };
    format!("; unproven SQL at `{excerpt}{suffix}` (bytes {start}..{end})")
}
