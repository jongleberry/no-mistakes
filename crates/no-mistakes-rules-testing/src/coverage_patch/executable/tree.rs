use std::collections::BTreeSet;
use tree_sitter::{Language, Node, Parser, Tree};

pub(super) fn parse_tree(source: &str, language: Language) -> Option<Tree> {
    let mut parser = Parser::new();
    parser.set_language(&language).ok()?;
    let tree = parser.parse(source, None)?;
    (!no_mistakes_rule_kernel::syntax::has_syntax_error(tree.root_node())).then_some(tree)
}

pub(super) fn first_executable_line_from_spans(
    source: &str,
    root: Node<'_>,
    spans: &[(u32, u32)],
    added: &BTreeSet<u32>,
    is_non_code: fn(Node<'_>, &str) -> bool,
) -> Option<u32> {
    if !added.iter().any(|&line| super::overlaps(spans, line)) {
        return None;
    }
    let starts = super::line_starts(source);
    let mut ignored = Vec::new();
    let mut multiline_tokens = Vec::new();
    collect_lexical_spans(
        root,
        source,
        is_non_code,
        &mut ignored,
        &mut multiline_tokens,
    );
    ignored.sort_unstable_by_key(|&(start, _)| start);
    added.iter().copied().find(|&line| {
        super::overlaps(spans, line)
            && (super::overlaps(&multiline_tokens, line)
                || super::line_has_code(source, &starts, &ignored, line))
    })
}

fn collect_lexical_spans(
    node: Node<'_>,
    source: &str,
    is_non_code: fn(Node<'_>, &str) -> bool,
    ignored: &mut Vec<(usize, usize)>,
    multiline_tokens: &mut Vec<(u32, u32)>,
) {
    if is_non_code(node, source) {
        ignored.push((node.start_byte(), node.end_byte()));
        return;
    }
    if node.child_count() == 0 {
        let start_row = node.start_position().row as u32 + 1;
        let end_row = node.end_position().row as u32 + 1;
        if end_row > start_row {
            multiline_tokens.push((start_row, end_row));
        }
        return;
    }
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        collect_lexical_spans(child, source, is_non_code, ignored, multiline_tokens);
    }
}

pub(super) fn push_node_span_skipping(
    spans: &mut Vec<(u32, u32)>,
    node: Node<'_>,
    source: &str,
    is_non_code: fn(Node<'_>, &str) -> bool,
) {
    let start_row = first_non_skipped_row(node, source, is_non_code)
        .unwrap_or_else(|| node.start_position().row as u32 + 1);
    spans.push((start_row, node.end_position().row as u32 + 1));
}

fn first_non_skipped_row(
    node: Node<'_>,
    source: &str,
    is_non_code: fn(Node<'_>, &str) -> bool,
) -> Option<u32> {
    if is_non_code(node, source) {
        return None;
    }
    if node.child_count() == 0 {
        return Some(node.start_position().row as u32 + 1);
    }
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        if let Some(row) = first_non_skipped_row(child, source, is_non_code) {
            return Some(row);
        }
    }
    None
}

pub(super) fn named_children(node: Node<'_>) -> Vec<Node<'_>> {
    let mut cursor = node.walk();
    node.named_children(&mut cursor).collect()
}

pub(super) fn has_named_child_kind(node: Node<'_>, kind: &str) -> bool {
    let mut cursor = node.walk();
    let found = node
        .named_children(&mut cursor)
        .any(|child| child.kind() == kind);
    found
}
