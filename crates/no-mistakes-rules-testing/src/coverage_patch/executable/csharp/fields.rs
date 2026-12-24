use super::super::tree::named_children;
use tree_sitter::Node;

pub(super) fn is_const_field(node: Node<'_>, source: &str) -> bool {
    named_children(node).into_iter().any(|child| {
        child.kind() == "modifier" && &source[child.start_byte()..child.end_byte()] == "const"
    })
}

pub(super) fn has_initialized_declarator(node: Node<'_>) -> bool {
    named_children(node).into_iter().any(|child| {
        child.kind() == "variable_declaration"
            && named_children(child)
                .into_iter()
                .filter(|decl| decl.kind() == "variable_declarator")
                .any(|decl| {
                    let mut cursor = decl.walk();
                    let has_assign = decl.children(&mut cursor).any(|tok| tok.kind() == "=");
                    has_assign
                })
    })
}
