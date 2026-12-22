use super::CommentIndex;
use no_mistakes_postgres_engine::{EmbeddedSqlCall, EmbeddedSqlFileFacts};

fn call_origin(call: &EmbeddedSqlCall, span: (u32, u32)) -> (u32, u32) {
    if call.origin_range != (0, 0) {
        call.origin_range
    } else {
        span
    }
}

fn is_inline(index: &CommentIndex, origin: (u32, u32), awaited: (u32, u32)) -> bool {
    awaited.0 <= origin.0
        && origin.1 <= awaited.1
        && index.statement_at(awaited.0) == index.statement_at(origin.0)
}

pub(super) fn site_offsets(file: &EmbeddedSqlFileFacts, is_rust: bool) -> Vec<u32> {
    if !is_rust {
        return file.call_spans.iter().map(|span| span.0).collect();
    }
    let mut offsets = Vec::with_capacity(file.calls.len());
    for (call, &span) in file.calls.iter().zip(&file.call_spans) {
        offsets.push(call_origin(call, span).0);
        offsets.extend(call.await_ranges.iter().map(|awaited| awaited.0));
    }
    offsets
}

pub(super) fn site_spans(
    index: &CommentIndex,
    file: &EmbeddedSqlFileFacts,
    is_rust: bool,
) -> Vec<(u32, u32)> {
    if !is_rust {
        return file.call_spans.clone();
    }
    let mut spans = Vec::with_capacity(file.calls.len());
    for (call, &span) in file.calls.iter().zip(&file.call_spans) {
        let origin = call_origin(call, span);
        if !call
            .await_ranges
            .iter()
            .any(|&awaited| is_inline(index, origin, awaited))
        {
            spans.push(origin);
        }
        spans.extend_from_slice(&call.await_ranges);
    }
    spans
}

pub(super) fn call_waived(
    index: &CommentIndex,
    source: &str,
    call: &EmbeddedSqlCall,
    span: (u32, u32),
    is_rust: bool,
    directive: &str,
    calls: &[(u32, u32)],
) -> bool {
    if !is_rust {
        return index.waived(source, span, directive, calls);
    }
    let origin = call_origin(call, span);
    let construction = call
        .await_ranges
        .iter()
        .copied()
        .find(|&awaited| is_inline(index, origin, awaited))
        .unwrap_or(origin);
    if index.waived(source, construction, directive, calls) {
        return true;
    }
    !call.execution_escaped
        && !call.await_ranges.is_empty()
        && call
            .await_ranges
            .iter()
            .all(|&awaited| index.waived(source, awaited, directive, calls))
}
