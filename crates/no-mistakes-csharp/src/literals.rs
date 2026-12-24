use std::ops::Range;
use tree_sitter::Parser;

pub(super) fn literal_ranges(source: &str) -> Vec<Range<usize>> {
    let mut parser = Parser::new();
    parser
        .set_language(&tree_sitter_c_sharp::LANGUAGE.into())
        .expect("compatible C# grammar");
    let Some(tree) = parser.parse(source, None) else {
        return Vec::new();
    };
    let mut ranges = Vec::new();
    let mut stack = vec![tree.root_node()];
    while let Some(node) = stack.pop() {
        if is_literal_or_comment(node.kind()) {
            ranges.push(node.byte_range());
            continue;
        }
        let mut cursor = node.walk();
        stack.extend(node.named_children(&mut cursor));
    }
    merge_ranges(ranges)
}

fn is_literal_or_comment(kind: &str) -> bool {
    matches!(
        kind,
        "comment"
            | "documentation_comment"
            | "string_literal"
            | "verbatim_string_literal"
            | "raw_string_literal"
            | "interpolated_string_expression"
            | "character_literal"
    )
}

fn merge_ranges(mut ranges: Vec<Range<usize>>) -> Vec<Range<usize>> {
    ranges.sort_by_key(|range| (range.start, range.end));
    ranges
        .into_iter()
        .fold(Vec::new(), |mut merged: Vec<Range<usize>>, range| {
            if let Some(last) = merged.last_mut() {
                if range.start <= last.end {
                    last.end = last.end.max(range.end);
                    return merged;
                }
            }
            merged.push(range);
            merged
        })
}

pub(super) fn in_ranges(byte: usize, ranges: &[Range<usize>]) -> bool {
    ranges
        .binary_search_by(|range| {
            if byte < range.start {
                std::cmp::Ordering::Greater
            } else if byte >= range.end {
                std::cmp::Ordering::Less
            } else {
                std::cmp::Ordering::Equal
            }
        })
        .is_ok()
}

pub(super) fn blank(bytes: &mut [u8]) {
    for byte in bytes {
        if !matches!(*byte, b'\n' | b'\r') {
            *byte = b' ';
        }
    }
}
