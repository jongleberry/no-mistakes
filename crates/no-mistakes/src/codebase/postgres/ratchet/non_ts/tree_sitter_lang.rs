use super::Span;
use tree_sitter::{Node, Tree};

pub(super) fn fingerprint_call(source: &str, start: u32, tree: &Tree) -> String {
    let start = start as usize;
    let mut tokens = Vec::new();
    if let Some(node) = tree
        .root_node()
        .descendant_for_byte_range(start, start + source.len())
    {
        collect_leaf_tokens(node, source, start, &mut tokens);
    }
    crate::check_ratchet::fingerprint(tokens)
}

pub(super) fn line_comments(source: &str, tree: &Tree) -> Vec<(Span, usize)> {
    let mut comments = Vec::new();
    collect_line_comments(tree.root_node(), source, &mut comments);
    comments
}

fn collect_leaf_tokens<'a>(node: Node<'_>, source: &'a str, start: usize, out: &mut Vec<&'a str>) {
    if node.end_byte() <= start || node.start_byte() >= start + source.len() {
        return;
    }
    if matches!(node.kind(), "comment" | "multiline_comment") {
        return;
    }
    if node.child_count() == 0 {
        if let Some(text) = source.get(
            node.start_byte().saturating_sub(start)..(node.end_byte() - start).min(source.len()),
        ) {
            let trimmed = text.trim();
            if !trimmed.is_empty() {
                out.push(trimmed);
            }
        }
        return;
    }
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        collect_leaf_tokens(child, source, start, out);
    }
}

fn collect_line_comments(node: Node<'_>, source: &str, out: &mut Vec<(Span, usize)>) {
    if node.kind() == "comment" {
        if let Some(raw) = source.get(node.byte_range()) {
            if raw.starts_with("//") {
                out.push(((node.start_byte() as u32, node.end_byte() as u32), 2));
            }
        }
        return;
    }
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        collect_line_comments(child, source, out);
    }
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
#[path = "tree_sitter_lang_tests.rs"]
mod tests;
