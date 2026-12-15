use std::collections::BTreeMap;

use oxc_ast::ast::Statement;
use oxc_span::Span;

use super::super::executable::span_lines;
use super::proof::{classify_proof_step, ProofStep};

pub(super) fn has_dominated_positive_hit(
    following: &[Statement<'_>],
    decl_end: u32,
    shards: &[&BTreeMap<u32, u64>],
    source: &str,
    line_starts: &[usize],
) -> bool {
    for stmt in following {
        match classify_proof_step(stmt) {
            ProofStep::Skip => {}
            ProofStep::Continue(span) => {
                if span_has_exclusive_hit(shards, source, line_starts, decl_end, span, span, false)
                {
                    return true;
                }
            }
            ProofStep::BranchHeader {
                stmt,
                header,
                allow_header_tail,
            } => {
                if header.is_some_and(|proof| {
                    span_has_exclusive_hit(
                        shards,
                        source,
                        line_starts,
                        decl_end,
                        stmt,
                        proof,
                        allow_header_tail,
                    )
                }) {
                    return true;
                }
                break;
            }
        }
    }
    false
}

fn span_has_exclusive_hit(
    shards: &[&BTreeMap<u32, u64>],
    source: &str,
    line_starts: &[usize],
    decl_end: u32,
    stmt_span: Span,
    proof_span: Span,
    allow_header_tail: bool,
) -> bool {
    let (start, end) = span_lines(line_starts, proof_span);
    let lo = start.max(decl_end + 1);
    (lo..=end).any(|line| {
        shards
            .iter()
            .any(|lines| lines.get(&line).is_some_and(|&hits| hits > 0))
            && line_is_exclusive(
                source,
                line_starts,
                stmt_span,
                proof_span.end,
                allow_header_tail,
                line,
            )
    })
}

fn line_is_exclusive(
    source: &str,
    line_starts: &[usize],
    stmt_span: Span,
    proof_end: u32,
    allow_header_tail: bool,
    line: u32,
) -> bool {
    let idx = (line - 1) as usize;
    let line_start = line_starts[idx];
    let line_end = line_starts.get(idx + 1).copied().unwrap_or(source.len());
    let before_end = (stmt_span.start as usize).clamp(line_start, line_end);
    if !source[line_start..before_end].trim().is_empty() {
        return false;
    }
    let after_start = (proof_end as usize).clamp(line_start, line_end);
    let raw_tail = source[after_start..line_end].trim();
    let tail = raw_tail
        .split_once("//")
        .map_or(raw_tail, |(code, _)| code)
        .trim();
    if allow_header_tail {
        tail.bytes()
            .all(|b| matches!(b, b')' | b'{' | b' ' | b'\t'))
    } else {
        tail.is_empty()
    }
}
