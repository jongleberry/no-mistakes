use super::Span;
use tree_sitter::{Language, Node, Parser};

pub(super) fn fingerprint_call(source: &str, language: Language) -> String {
    let mut parser = Parser::new();
    if parser.set_language(&language).is_err() {
        return crate::check_ratchet::fingerprint([source]);
    }
    let Some(tree) = parser.parse(source, None) else {
        return crate::check_ratchet::fingerprint([source]);
    };
    let mut tokens = Vec::new();
    collect_leaf_tokens(tree.root_node(), source, &mut tokens);
    crate::check_ratchet::fingerprint(tokens)
}

pub(super) fn line_comments(source: &str, language: Language) -> Vec<(Span, usize)> {
    let mut parser = Parser::new();
    if parser.set_language(&language).is_err() {
        return Vec::new();
    }
    let Some(tree) = parser.parse(source, None) else {
        return Vec::new();
    };
    let mut comments = Vec::new();
    collect_line_comments(tree.root_node(), source, &mut comments);
    comments
}

fn collect_leaf_tokens<'a>(node: Node<'_>, source: &'a str, out: &mut Vec<&'a str>) {
    if matches!(node.kind(), "comment" | "multiline_comment") {
        return;
    }
    if node.child_count() == 0 {
        if let Some(text) = source.get(node.byte_range()) {
            let trimmed = text.trim();
            if !trimmed.is_empty() {
                out.push(trimmed);
            }
        }
        return;
    }
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        collect_leaf_tokens(child, source, out);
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
