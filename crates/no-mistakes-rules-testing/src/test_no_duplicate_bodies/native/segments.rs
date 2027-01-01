use super::super::extract::{Segment, TestSpan};
use rustc_hash::FxHasher;
use std::hash::{Hash, Hasher};
use tree_sitter::Node;

pub(super) fn hash_tag(tag: impl Hash) -> u64 {
    let mut hasher = FxHasher::default();
    tag.hash(&mut hasher);
    hasher.finish()
}

pub(super) fn extend_bounds(bounds: &mut Option<(u32, u32)>, next: Option<(u32, u32)>) {
    if let Some((start, end)) = next {
        *bounds = Some(bounds.map_or((start, end), |(s, e)| (s.min(start), e.max(end))));
    }
}

pub(super) fn ts_statement_segment(node: Node<'_>, source: &str) -> (Segment, Option<(u32, u32)>) {
    let (mut tokens, mut syntax, mut bounds, mut stack) =
        (Vec::new(), Vec::new(), None, vec![node]);
    while let Some(cur) = stack.pop() {
        if cur.is_extra()
            || matches!(
                cur.kind(),
                "comment" | "line_comment" | "block_comment" | "multiline_comment"
            )
        {
            continue;
        }
        syntax.push(hash_tag((cur.kind(), cur.child_count())));
        if cur.child_count() == 0 {
            if cur.kind() == ";" {
                continue;
            }
            let range = cur.byte_range();
            if let Some(bytes) = source.as_bytes().get(range.clone()) {
                extend_bounds(&mut bounds, Some((range.start as u32, range.end as u32)));
                tokens.extend_from_slice(&(bytes.len() as u32).to_le_bytes());
                tokens.extend_from_slice(bytes);
            }
        } else {
            let start = stack.len();
            let mut cursor = cur.walk();
            stack.extend(cur.children(&mut cursor));
            stack[start..].reverse();
        }
    }
    (Segment { tokens, syntax }, bounds)
}

pub(super) fn collect_block_segments(
    body: Node<'_>,
    source: &str,
    skip_kind: impl Fn(&str) -> bool,
) -> (Vec<Segment>, Option<(u32, u32)>) {
    let (mut segments, mut bounds, mut cursor) = (Vec::new(), None, body.walk());
    for child in body.named_children(&mut cursor) {
        let kind = child.kind();
        if skip_kind(kind)
            || child.is_extra()
            || matches!(
                kind,
                "comment"
                    | "line_comment"
                    | "block_comment"
                    | "multiline_comment"
                    | "empty_statement"
            )
        {
            continue;
        }
        let (segment, seg_bounds) = ts_statement_segment(child, source);
        extend_bounds(&mut bounds, seg_bounds);
        segments.push(segment);
    }
    (segments, bounds)
}

pub(super) fn test_span(outer: Node<'_>, body: Node<'_>, bounds: Option<(u32, u32)>) -> TestSpan {
    let (body_start, body_end) =
        bounds.unwrap_or((body.start_byte() as u32, body.end_byte() as u32));
    TestSpan {
        outer_start: outer.start_byte() as u32,
        outer_end: outer.end_byte() as u32,
        body_start,
        body_end,
    }
}
