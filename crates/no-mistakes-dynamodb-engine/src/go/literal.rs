use super::syntax::text;
use tree_sitter::Node;

pub fn literal<'s>(node: Node<'_>, source: &'s str) -> Option<&'s str> {
    if node.kind() == "raw_string_literal" {
        return text(node, source).strip_prefix('`')?.strip_suffix('`');
    }
    if node.kind() != "interpreted_string_literal" {
        return None;
    }
    let value = text(node, source).strip_prefix('"')?.strip_suffix('"')?;
    (!value.contains('\\')).then_some(value)
}
