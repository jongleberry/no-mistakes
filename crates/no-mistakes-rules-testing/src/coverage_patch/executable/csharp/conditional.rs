use super::super::tree::named_children;
use super::push_csharp_span;
use tree_sitter::Node;

pub(super) fn collect_conditional_bodies(
    node: Node<'_>,
    source: &str,
    conditional: &no_mistakes_csharp::ConditionalSource<'_>,
    spans: &mut Vec<(u32, u32)>,
) {
    for child in named_children(node) {
        if child.kind() == "constructor_initializer" {
            push_csharp_span(spans, child);
        }
    }
    let regions = conditional.overlapping_conditional_groups(node.byte_range());
    push_region_spans(source, &regions, spans);
}

fn push_region_spans(
    source: &str,
    regions: &[std::ops::Range<usize>],
    spans: &mut Vec<(u32, u32)>,
) {
    let line_starts = super::super::line_starts(source);
    for region in regions {
        let mut start = region.start;
        let mut end = region.end;
        while start < end && source.as_bytes()[start].is_ascii_whitespace() {
            start += 1;
        }
        while end > start && source.as_bytes()[end - 1].is_ascii_whitespace() {
            end -= 1;
        }
        if start >= end {
            continue;
        }
        let first = line_starts.partition_point(|&offset| offset <= start) as u32;
        let last = line_starts.partition_point(|&offset| offset <= end - 1) as u32;
        if !spans.contains(&(first, last)) {
            spans.push((first, last));
        }
    }
}

pub(super) fn has_preproc(node: Node<'_>) -> bool {
    named_children(node)
        .into_iter()
        .any(|child| child.kind() == "preproc_if")
}

pub(super) fn body_inside_conditional(
    node: Node<'_>,
    conditional: &no_mistakes_csharp::ConditionalSource<'_>,
) -> bool {
    node.child_by_field_name("body").is_some_and(|body| {
        conditional
            .conditional_ranges()
            .iter()
            .any(|range| range.contains(&body.start_byte()))
    })
}
