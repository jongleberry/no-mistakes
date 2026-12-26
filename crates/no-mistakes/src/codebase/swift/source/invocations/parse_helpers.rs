use super::parse_scopes::{push_param, record_lambda_params};
use super::types::{
    SwiftFileInvocations, SwiftLocalBinding, SwiftLocalKind, SwiftScopedImport, SwiftTypeAlias,
};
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

pub(super) fn record_import(node: Node<'_>, source: &str, out: &mut SwiftFileInvocations) {
    let mut parts = Vec::new();
    let mut is_exported = false;
    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor) {
        if child.kind() == "modifiers" {
            if source[child.byte_range()].contains("@_exported") {
                is_exported = true;
            }
        } else if child.kind() == "identifier" {
            let mut inner = child.walk();
            for seg in child.named_children(&mut inner) {
                let s = clean_ident(&source[seg.byte_range()]);
                if !s.is_empty() {
                    parts.push(s);
                }
            }
        }
    }
    if parts.len() == 1 {
        let module = parts.remove(0);
        if is_exported && !out.exported_imports.contains(&module) {
            out.exported_imports.push(module.clone());
        }
        if !out.whole_module_imports.contains(&module) {
            out.whole_module_imports.push(module);
        }
    } else if parts.len() >= 2 {
        out.scoped_imports.push(SwiftScopedImport {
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
            let modifiers = node
                .named_child(0)
                .filter(|n| n.kind() == "modifiers")
                .map_or("", |n| &source[n.byte_range()]);
            out.push(SwiftTypeAlias {
                file_only: file_only(node, source),
                exported: modifiers.split_whitespace().any(|m| m == "public"),
                block_id,
                closure: super::signature::accepts_closure(value_node),
                alias,
                target,
            });
        }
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
                .filter(|n| matches!(n.kind(), "user_type" | "optional_type"))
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

pub(super) fn unique_scope(
    base: String,
    counts: &mut crate::fx::FxHashMap<String, usize>,
) -> String {
    let count = counts.entry(base.clone()).or_insert(0);
    *count += 1;
    if *count == 1 {
        base
    } else {
        format!("{base}#{}", *count)
    }
}

pub(super) fn file_only(node: Node<'_>, source: &str) -> bool {
    let restricted = |n: Node<'_>| {
        n.named_child(0).is_some_and(|m| {
            m.kind() == "modifiers"
                && source[m.byte_range()]
                    .split_whitespace()
                    .any(|s| matches!(s, "private" | "fileprivate"))
        })
    };
    restricted(node)
        || node
            .parent()
            .and_then(|n| n.parent())
            .is_some_and(|n| n.kind() == "class_declaration" && restricted(n))
}
