use super::parse_scopes::{push_param, record_lambda_params};
use super::types::{SwiftLocalBinding, SwiftLocalKind, SwiftScopedImport, SwiftTypeAlias};
use tree_sitter::Node;

pub(super) fn clean_ident(raw: &str) -> String {
    raw.trim().trim_matches('`').to_string()
}

pub(super) fn extract_type_name(node: Node<'_>, source: &str) -> Option<String> {
    match node.kind() {
        "user_type" => {
            let mut parts = Vec::new();
            let mut cursor = node.walk();
            for child in node.named_children(&mut cursor) {
                if child.kind() == "type_identifier" {
                    let t = clean_ident(&source[child.byte_range()]);
                    if !t.is_empty() {
                        parts.push(t);
                    }
                }
            }
            (!parts.is_empty()).then(|| parts.join("."))
        }
        "type_identifier" | "simple_identifier" => {
            let t = clean_ident(&source[node.byte_range()]);
            (!t.is_empty()).then_some(t)
        }
        "optional_type" | "implicitly_unwrapped_optional_type" => node
            .named_child(0)
            .and_then(|c| extract_type_name(c, source)),
        _ => {
            let mut cursor = node.walk();
            for child in node.named_children(&mut cursor) {
                if let Some(found) = extract_type_name(child, source) {
                    return Some(found);
                }
            }
            None
        }
    }
}

pub(super) fn record_import(node: Node<'_>, source: &str, out: &mut Vec<SwiftScopedImport>) {
    let mut parts = Vec::new();
    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor) {
        if child.kind() == "identifier" {
            let mut inner = child.walk();
            for seg in child.named_children(&mut inner) {
                let s = clean_ident(&source[seg.byte_range()]);
                if !s.is_empty() {
                    parts.push(s);
                }
            }
        }
    }
    if parts.len() >= 2 {
        out.push(SwiftScopedImport {
            module: parts[0].clone(),
            symbol: parts[1..].join("."),
        });
    }
}

pub(super) fn record_typealias(
    node: Node<'_>,
    source: &str,
    block_id: usize,
    out: &mut Vec<SwiftTypeAlias>,
) {
    let (Some(name_node), Some(value_node)) = (
        node.child_by_field_name("name"),
        node.child_by_field_name("value"),
    ) else {
        return;
    };
    let alias = clean_ident(&source[name_node.byte_range()]);
    if let Some(target) = extract_type_name(value_node, source) {
        if !alias.is_empty() {
            out.push(SwiftTypeAlias {
                block_id,
                alias,
                target,
            });
        }
    }
}

pub(super) fn record_property(
    node: Node<'_>,
    source: &str,
    block_id: usize,
    is_member: bool,
    locals: &mut Vec<SwiftLocalBinding>,
) {
    let mut name: Option<String> = None;
    let mut explicit_ty: Option<String> = None;
    let mut init_ty: Option<String> = None;
    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor) {
        match child.kind() {
            "pattern" => {
                if let Some(bound) = child.child_by_field_name("bound_identifier") {
                    name = Some(clean_ident(&source[bound.byte_range()]));
                } else {
                    let raw = clean_ident(&source[child.byte_range()]);
                    if !raw.is_empty() && raw != "_" {
                        name = Some(raw);
                    }
                }
            }
            "type_annotation" => {
                explicit_ty = extract_type_name(child, source);
            }
            "call_expression" => {
                init_ty = infer_call_constructed_type(child, source);
            }
            _ => {}
        }
    }
    if let Some(name) = name.filter(|n| !n.is_empty() && n != "_") {
        locals.push(SwiftLocalBinding {
            block_id,
            name,
            kind: SwiftLocalKind::Value {
                type_name: explicit_ty.or(init_ty),
            },
            declared_at: if is_member { 0 } else { node.start_byte() },
            is_member,
        });
    }
}

pub(super) fn infer_call_constructed_type(node: Node<'_>, source: &str) -> Option<String> {
    let callee = node.named_child(0)?;
    let raw = source[callee.byte_range()].trim();
    let trimmed = raw.strip_suffix(".init").unwrap_or(raw);
    let last = trimmed.rsplit('.').next()?;
    last.starts_with(|c: char| c.is_ascii_uppercase())
        .then(|| trimmed.to_string())
}

pub(super) fn record_parameters(
    node: Node<'_>,
    source: &str,
    block_id: usize,
    locals: &mut Vec<SwiftLocalBinding>,
) {
    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor) {
        if child.kind() == "parameter" {
            let ty = child
                .child_by_field_name("type")
                .and_then(|t| extract_type_name(t, source));
            let name_node = child
                .child_by_field_name("name")
                .or_else(|| child.child_by_field_name("external_name"));
            if let Some(n) = name_node {
                let name = clean_ident(&source[n.byte_range()]);
                if !name.is_empty() && name != "_" {
                    locals.push(SwiftLocalBinding {
                        block_id,
                        name,
                        kind: SwiftLocalKind::Value { type_name: ty },
                        declared_at: child.start_byte(),
                        is_member: false,
                    });
                }
            }
        } else if matches!(
            child.kind(),
            "lambda_function_type" | "lambda_function_type_parameters" | "lambda_parameter"
        ) {
            record_lambda_params(child, source, block_id, locals);
        } else if child.kind() == "capture_list" {
            let mut inner = child.walk();
            for item in child.named_children(&mut inner) {
                if item.kind() == "capture_list_item" {
                    if let Some(n) = item.child_by_field_name("name") {
                        push_param(
                            clean_ident(&source[n.byte_range()]),
                            None,
                            item.start_byte(),
                            block_id,
                            locals,
                        );
                    }
                }
            }
        }
    }
}
