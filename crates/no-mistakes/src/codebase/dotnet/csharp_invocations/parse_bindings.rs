use super::parse_helpers::{clean_ident, qualified_type_name};
use super::parse_patterns::record_designation;
use super::types::{CSharpLocalBinding, CSharpLocalKind};
use tree_sitter::Node;

pub(super) fn record_variable_declaration(
    node: Node<'_>,
    source: &str,
    block_id: usize,
    locals: &mut Vec<CSharpLocalBinding>,
) {
    let explicit_ty = node
        .child_by_field_name("type")
        .and_then(|n| qualified_type_name(n, source));
    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor) {
        if child.kind() != "variable_declarator" {
            continue;
        }
        let inferred = explicit_ty
            .clone()
            .or_else(|| initializer_created_type(child, source));
        if let Some(name_node) = child.child_by_field_name("name") {
            record_designation(
                name_node,
                source,
                block_id,
                child.start_byte(),
                inferred,
                locals,
            );
        } else {
            let mut inner = child.walk();
            for sub in child.named_children(&mut inner) {
                if matches!(
                    sub.kind(),
                    "tuple_pattern" | "parenthesized_variable_designation"
                ) {
                    record_designation(sub, source, block_id, child.start_byte(), None, locals);
                }
            }
        }
    }
}

pub(super) fn initializer_created_type(node: Node<'_>, source: &str) -> Option<String> {
    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor) {
        if child.kind() == "object_creation_expression" {
            return child
                .child_by_field_name("type")
                .and_then(|n| qualified_type_name(n, source));
        }
        if matches!(
            child.kind(),
            "equals_value_clause" | "parenthesized_expression" | "await_expression"
        ) {
            if let Some(found) = initializer_created_type(child, source) {
                return Some(found);
            }
        }
    }
    None
}

pub(super) fn record_parameters(
    node: Node<'_>,
    source: &str,
    block_id: usize,
    locals: &mut Vec<CSharpLocalBinding>,
) {
    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor) {
        if child.kind() == "parameter_list" {
            let mut p_cursor = child.walk();
            for param in child
                .named_children(&mut p_cursor)
                .filter(|p| p.kind() == "parameter")
            {
                let ty = param
                    .child_by_field_name("type")
                    .and_then(|t| qualified_type_name(t, source));
                if let Some(name) = param
                    .child_by_field_name("name")
                    .map(|n| clean_ident(&source[n.byte_range()]))
                    .filter(|s| !s.is_empty())
                {
                    locals.push(CSharpLocalBinding {
                        block_id,
                        name,
                        kind: CSharpLocalKind::Value { type_name: ty },
                        declared_at: param.start_byte(),
                        is_member: false,
                    });
                }
            }
        } else if matches!(child.kind(), "identifier" | "implicit_parameter")
            && node.kind() == "lambda_expression"
        {
            let name = clean_ident(&source[child.byte_range()]);
            if !name.is_empty() && name != "_" {
                locals.push(CSharpLocalBinding {
                    block_id,
                    name,
                    kind: CSharpLocalKind::Value { type_name: None },
                    declared_at: child.start_byte(),
                    is_member: false,
                });
            }
        }
    }
}

pub(super) fn record_foreach(
    node: Node<'_>,
    source: &str,
    block_id: usize,
    locals: &mut Vec<CSharpLocalBinding>,
) {
    if let Some(n) = node.child_by_field_name("left") {
        let ty = node
            .child_by_field_name("type")
            .and_then(|t| qualified_type_name(t, source));
        record_designation(n, source, block_id, node.start_byte(), ty, locals);
    }
}
