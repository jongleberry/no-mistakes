use super::Span;
use oxc_ast::ast::Program;
use std::collections::{BTreeMap, BTreeSet};

/// The call that each `no-mistakes-unanalyzable` comment explains.
pub(super) fn collect(
    program: &Program<'_>,
    source: &str,
    spans: &BTreeSet<Span>,
) -> BTreeMap<Span, String> {
    let lines = source_line_starts(source);
    program
        .comments
        .iter()
        .filter(|comment| comment.is_line())
        .filter_map(|comment| {
            let content = comment.content_span();
            let reason = reason(source.get(content.start as usize..content.end as usize)?)?;
            let line = lines.partition_point(|offset| *offset <= comment.span.end as usize);
            let start = lines[line - 1];
            let leading = source[start..comment.span.start as usize].trim().is_empty();
            let call = if leading {
                let target_start = *lines.get(line)?;
                let target_end = lines.get(line + 1).copied().unwrap_or(source.len());
                spans
                    .range((target_start as u32, 0)..)
                    .next()
                    .copied()
                    .filter(|span| (span.0 as usize) < target_end)?
            } else {
                spans
                    .range((start as u32, 0)..(comment.span.start, 0))
                    .copied()
                    .max_by_key(|s| {
                        let at = if s.1 <= comment.span.start { s.1 } else { s.0 };
                        (at, std::cmp::Reverse(s.0))
                    })?
            };
            Some((call, reason.to_owned()))
        })
        .collect()
}

pub(in super::super) fn reason(comment: &str) -> Option<&str> {
    let reason = comment
        .trim()
        .strip_prefix("no-mistakes-unanalyzable:")?
        .trim();
    (!reason.is_empty()).then_some(reason)
}

fn source_line_starts(source: &str) -> Vec<usize> {
    std::iter::once(0)
        .chain(memchr::memchr_iter(b'\n', source.as_bytes()).map(|offset| offset + 1))
        .collect()
}
