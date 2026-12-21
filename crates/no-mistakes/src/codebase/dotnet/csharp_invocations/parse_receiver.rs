use super::parse_helpers::{clean_ident, qualified_type_name};
use tree_sitter::Node;

pub(super) fn extract_receiver(
    expr: Node<'_>,
    source: &str,
) -> (Vec<String>, Option<String>, bool) {
    match expr.kind() {
        "this" | "this_expression" => (Vec::new(), None, true),
        "identifier" => (vec![clean_ident(&source[expr.byte_range()])], None, false),
        "object_creation_expression" => {
            let ty = expr
                .child_by_field_name("type")
                .and_then(|n| qualified_type_name(n, source));
            (Vec::new(), ty, false)
        }
        "member_access_expression" => {
            let mut chain = Vec::new();
            let mut cur = expr;
            while cur.kind() == "member_access_expression" {
                if let Some(n) = cur.child_by_field_name("name") {
                    chain.push(clean_ident(&source[n.byte_range()]));
                }
                let Some(next) = cur.child_by_field_name("expression") else {
                    break;
                };
                cur = next;
            }
            if cur.kind() == "identifier" {
                chain.push(clean_ident(&source[cur.byte_range()]));
            } else if matches!(cur.kind(), "this" | "this_expression") {
                chain.reverse();
                return (chain, None, true);
            } else {
                return (Vec::new(), None, false);
            }
            chain.reverse();
            (chain, None, false)
        }
        _ => (Vec::new(), None, false),
    }
}

pub(super) fn csharp_node_scope(node: Node<'_>, source: &str) -> (Option<String>, bool) {
    let mut parts: Vec<String> = Vec::new();
    let mut inside_body = false;
    let mut saw_namespace = false;
    let mut current = node.parent();
    while let Some(parent) = current {
        match parent.kind() {
            "block" | "declaration_list" | "arrow_expression_clause" => inside_body = true,
            "method_declaration" | "local_function_statement" | "constructor_declaration" => {
                if let Some(n) = parent.child_by_field_name("name") {
                    parts.push(clean_ident(&source[n.byte_range()]));
                }
            }
            "class_declaration"
            | "struct_declaration"
            | "record_declaration"
            | "interface_declaration" => {
                if let Some(n) = parent.child_by_field_name("name") {
                    parts.push(clean_ident(&source[n.byte_range()]));
                }
            }
            "namespace_declaration" | "file_scoped_namespace_declaration" => {
                if let Some(n) = parent
                    .child_by_field_name("name")
                    .and_then(|n| qualified_type_name(n, source))
                {
                    parts.push(n);
                    saw_namespace = true;
                }
            }
            "compilation_unit" if !saw_namespace => {
                let mut cursor = parent.walk();
                for child in parent.named_children(&mut cursor) {
                    if child.kind() == "file_scoped_namespace_declaration" {
                        if let Some(n) = child
                            .child_by_field_name("name")
                            .and_then(|n| qualified_type_name(n, source))
                        {
                            parts.push(n);
                        }
                        break;
                    }
                }
            }
            "using_directive" => return (None, true),
            _ => {}
        }
        current = parent.parent();
    }
    if parts.is_empty() {
        return (None, true);
    }
    parts.reverse();
    (Some(parts.join(".")), !inside_body)
}
