use super::parse_use::{clean_ident, extract_path_segments};
use super::types::{RustLocalBinding, RustLocalKind, RustTypeRef};
use tree_sitter::Node;

pub(super) fn record_let_binding(
    node: Node<'_>,
    source: &str,
    block_id: usize,
    out: &mut Vec<RustLocalBinding>,
) {
    let explicit_ty = node
        .child_by_field_name("type")
        .and_then(|ty| extract_type_path(ty, source))
        .map(RustTypeRef::Path);
    let inferred_ty = explicit_ty.or_else(|| {
        node.child_by_field_name("value")
            .and_then(|val| infer_expr_type_ref(val, source))
    });
    if let Some(pattern) = node.child_by_field_name("pattern") {
        let names = collect_pattern_idents(pattern, source);
        let single = names.len() == 1;
        for name in names {
            out.push(RustLocalBinding {
                block_id,
                name,
                kind: RustLocalKind::Value {
                    type_ref: single.then(|| inferred_ty.clone()).flatten(),
                },
                declared_at: node.end_byte(),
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
                        type_ref: single.then(|| ty.clone()).flatten().map(RustTypeRef::Path),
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
                    type_ref: single.then(|| ty.clone()).flatten().map(RustTypeRef::Path),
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

pub(super) fn infer_expr_type_ref(node: Node<'_>, source: &str) -> Option<RustTypeRef> {
    match node.kind() {
        "struct_expression" => {
            let name = node.child_by_field_name("name")?;
            let (segs, _) = extract_path_segments(name, source);
            (!segs.is_empty()).then_some(RustTypeRef::Path(segs))
        }
        "call_expression" => {
            let func = node.child_by_field_name("function")?;
            if func.kind() == "field_expression" {
                return None;
            }
            let (segments, absolute) = extract_path_segments(func, source);
            (!segments.is_empty()).then_some(RustTypeRef::CallReturn { segments, absolute })
        }
        "parenthesized_expression" => node
            .named_child(0)
            .and_then(|child| infer_expr_type_ref(child, source)),
        _ => None,
    }
}

pub(super) fn record_pattern_bindings(
    pattern: Node<'_>,
    source: &str,
    block_id: usize,
    declared_at: usize,
    out: &mut Vec<RustLocalBinding>,
) {
    for name in collect_pattern_idents(pattern, source) {
        out.push(RustLocalBinding {
            block_id,
            name,
            kind: RustLocalKind::Value { type_ref: None },
            declared_at,
        });
    }
}

pub(super) fn collect_pattern_idents(node: Node<'_>, source: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut stack = vec![node];
    while let Some(cur) = stack.pop() {
        match cur.kind() {
            "identifier" | "shorthand_field_identifier" => {
                let name = clean_ident(&source[cur.byte_range()]);
                if !name.is_empty() && name != "_" {
                    out.push(name);
                }
            }
            "struct_pattern" => {
                let mut cursor = cur.walk();
                for child in cur.named_children(&mut cursor) {
                    if child.kind() == "field_pattern" {
                        stack.push(child);
                    }
                }
            }
            "field_pattern" => {
                if let Some(pat) = cur.child_by_field_name("pattern") {
                    stack.push(pat);
                } else if let Some(name) = cur.child_by_field_name("name") {
                    if name.kind() == "shorthand_field_identifier" || name.kind() == "identifier" {
                        stack.push(name);
                    }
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
