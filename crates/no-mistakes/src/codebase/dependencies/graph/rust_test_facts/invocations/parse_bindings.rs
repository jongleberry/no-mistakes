use super::parse_use::{clean_ident, extract_path_segments};
use super::types::{RustLocalBinding, RustLocalKind};
use tree_sitter::Node;

pub(super) fn record_let_binding(
    node: Node<'_>,
    source: &str,
    block_id: usize,
    out: &mut Vec<RustLocalBinding>,
) {
    let explicit_ty = node
        .child_by_field_name("type")
        .and_then(|ty| extract_type_path(ty, source));
    let inferred_ty = explicit_ty.or_else(|| {
        node.child_by_field_name("value")
            .and_then(|val| infer_expr_type_path(val, source))
    });
    if let Some(pattern) = node.child_by_field_name("pattern") {
        let names = collect_pattern_idents(pattern, source);
        let single = names.len() == 1;
        for name in names {
            out.push(RustLocalBinding {
                block_id,
                name,
                kind: RustLocalKind::Value {
                    type_path: single.then(|| inferred_ty.clone()).flatten(),
                },
                declared_at: node.start_byte(),
            });
        }
    }
}

pub(super) fn record_fn_parameters(
    node: Node<'_>,
    source: &str,
    block_id: usize,
    out: &mut Vec<RustLocalBinding>,
) {
    let Some(params) = node.child_by_field_name("parameters") else {
        return;
    };
    let mut cursor = params.walk();
    for child in params.named_children(&mut cursor) {
        if child.kind() != "parameter" {
            continue;
        }
        let ty = child
            .child_by_field_name("type")
            .and_then(|t| extract_type_path(t, source));
        if let Some(pat) = child.child_by_field_name("pattern") {
            let names = collect_pattern_idents(pat, source);
            let single = names.len() == 1;
            for name in names {
                out.push(RustLocalBinding {
                    block_id,
                    name,
                    kind: RustLocalKind::Value {
                        type_path: single.then(|| ty.clone()).flatten(),
                    },
                    declared_at: child.start_byte(),
                });
            }
        }
    }
}

pub(super) fn record_closure_parameters(
    node: Node<'_>,
    source: &str,
    block_id: usize,
    out: &mut Vec<RustLocalBinding>,
) {
    let Some(params) = node.child_by_field_name("parameters") else {
        return;
    };
    let mut cursor = params.walk();
    for child in params.named_children(&mut cursor) {
        let ty = child
            .child_by_field_name("type")
            .and_then(|t| extract_type_path(t, source));
        let pat = child.child_by_field_name("pattern").unwrap_or(child);
        let names = collect_pattern_idents(pat, source);
        let single = names.len() == 1;
        for name in names {
            out.push(RustLocalBinding {
                block_id,
                name,
                kind: RustLocalKind::Value {
                    type_path: single.then(|| ty.clone()).flatten(),
                },
                declared_at: child.start_byte(),
            });
        }
    }
}

pub(super) fn extract_type_path(node: Node<'_>, source: &str) -> Option<Vec<String>> {
    match node.kind() {
        "reference_type" => node
            .child_by_field_name("type")
            .and_then(|t| extract_type_path(t, source)),
        "type_identifier" | "scoped_type_identifier" | "generic_type" => {
            let (segs, _) = extract_path_segments(node, source);
            (!segs.is_empty()).then_some(segs)
        }
        _ => None,
    }
}

pub(super) fn infer_expr_type_path(node: Node<'_>, source: &str) -> Option<Vec<String>> {
    match node.kind() {
        "struct_expression" => {
            let name = node.child_by_field_name("name")?;
            let (segs, _) = extract_path_segments(name, source);
            (!segs.is_empty()).then_some(segs)
        }
        "call_expression" => {
            let func = node.child_by_field_name("function")?;
            let (segs, _) = extract_path_segments(func, source);
            // `Type::new(...)` or `mod::Type::default()` -> receiver type is prefix before assoc fn
            if segs.len() >= 2 {
                let last = segs.last()?.as_str();
                let prev = segs[segs.len() - 2].as_str();
                if matches!(
                    last,
                    "new" | "default" | "builder" | "with_config" | "connect"
                ) && prev.starts_with(|c: char| c.is_ascii_uppercase())
                {
                    return Some(segs[..segs.len() - 1].to_vec());
                }
            }
            None
        }
        "parenthesized_expression" | "try_expression" | "await_expression" => node
            .named_child(0)
            .and_then(|child| infer_expr_type_path(child, source)),
        _ => None,
    }
}

pub(super) fn collect_pattern_idents(node: Node<'_>, source: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut stack = vec![node];
    while let Some(cur) = stack.pop() {
        match cur.kind() {
            "identifier" => {
                let name = clean_ident(&source[cur.byte_range()]);
                if !name.is_empty() && name != "_" {
                    out.push(name);
                }
            }
            "mut_pattern"
            | "ref_pattern"
            | "reference_pattern"
            | "tuple_pattern"
            | "tuple_struct_pattern"
            | "slice_pattern"
            | "or_pattern"
            | "captured_pattern" => {
                let mut cursor = cur.walk();
                for child in cur.named_children(&mut cursor) {
                    if child.kind() != "type_identifier" && child.kind() != "scoped_type_identifier"
                    {
                        stack.push(child);
                    }
                }
            }
            _ => {}
        }
    }
    out
}
