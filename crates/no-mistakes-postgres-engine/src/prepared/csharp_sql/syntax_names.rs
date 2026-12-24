use super::types::{clean_ident, type_tail};
use crate::EmbeddedSqlSyntaxNames;
use tree_sitter::Node;

/// Collect call-target and type names from the whole syntax tree in one pass,
/// independent of receiver proof. A configured name is usage evidence whenever it
/// appears as an invocation callee, a constructor type, or a type reference.
pub(super) fn collect_syntax_names(root: Node<'_>, source: &str) -> EmbeddedSqlSyntaxNames {
    let mut names = EmbeddedSqlSyntaxNames::default();
    walk(root, source, &mut names);
    names
}

fn walk(node: Node<'_>, source: &str, names: &mut EmbeddedSqlSyntaxNames) {
    if node.kind() == "invocation_expression" {
        if let Some(function) = node.child_by_field_name("function") {
            if let Some(name) = callee_name(function, source) {
                names.call_targets.insert(name);
            }
        }
    }
    if let Some(ty) = node.child_by_field_name("type") {
        insert_type(ty, source, names);
        if node.kind() == "object_creation_expression" {
            if let Some(raw) = source.get(ty.byte_range()) {
                let tail = type_tail(raw);
                if !tail.is_empty() {
                    names.call_targets.insert(tail);
                }
            }
        }
    }
    if node.kind() == "type_argument_list" {
        let mut cursor = node.walk();
        for child in node.named_children(&mut cursor) {
            insert_type(child, source, names);
        }
    }
    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor) {
        walk(child, source, names);
    }
}

fn insert_type(node: Node<'_>, source: &str, names: &mut EmbeddedSqlSyntaxNames) {
    if matches!(node.kind(), "predefined_type" | "implicit_type") {
        return;
    }
    let Some(raw) = source.get(node.byte_range()) else {
        return;
    };
    let tail = type_tail(raw);
    if !tail.is_empty() {
        names.type_names.insert(tail);
    }
}

fn callee_name(function: Node<'_>, source: &str) -> Option<String> {
    match function.kind() {
        "identifier" => Some(
            clean_ident(source.get(function.byte_range())?)
                .trim()
                .to_owned(),
        ),
        "generic_name" => {
            let base = function.named_child(0)?;
            Some(
                clean_ident(source.get(base.byte_range())?)
                    .trim()
                    .to_owned(),
            )
        }
        "member_access_expression" | "member_binding_expression" => {
            let name_node = function.child_by_field_name("name")?;
            callee_name(name_node, source)
        }
        "conditional_access_expression" => {
            let member = function.named_children(&mut function.walk()).last()?;
            let name_node = member.child_by_field_name("name")?;
            callee_name(name_node, source)
        }
        _ => None,
    }
}
