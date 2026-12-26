use super::parse_helpers::{clean_ident, qualified_type_name};
use super::types::{CSharpFileInvocations, CSharpLocalBinding, CSharpLocalKind};
use crate::fx::{fx_map, FxHashMap};
use tree_sitter::Node;

pub(super) fn disambiguate_overloads(out: &mut CSharpFileInvocations) {
    let mut total: FxHashMap<String, usize> = fx_map();
    let mut by_arity: FxHashMap<(String, usize), usize> = fx_map();
    for decl in out.decls.iter().filter(|d| d.parent_decl_idx.is_none()) {
        *total.entry(decl.base_scope.clone()).or_insert(0) += 1;
        *by_arity
            .entry((decl.base_scope.clone(), decl.type_arity))
            .or_insert(0) += 1;
    }
    let mut seen: FxHashMap<String, usize> = fx_map();
    for idx in 0..out.decls.len() {
        if let Some(parent_idx) = out.decls[idx].parent_decl_idx {
            let parent_scope = out.decls[parent_idx].canonical_scope.clone();
            let base = format!("{parent_scope}.{}", out.decls[idx].name);
            let occ = seen.entry(base.clone()).or_insert(0);
            *occ += 1;
            let scope = if *occ == 1 {
                base.clone()
            } else {
                format!("{base}#{occ}")
            };
            out.decls[idx].base_scope = base;
            out.decls[idx].canonical_scope = scope;
            continue;
        }
        let decl = &mut out.decls[idx];
        if total.get(&decl.base_scope).copied().unwrap_or(0) <= 1 {
            continue;
        }
        let arity_count = by_arity
            .get(&(decl.base_scope.clone(), decl.type_arity))
            .copied()
            .unwrap_or(0);
        let type_suffix = if decl.type_arity > 0 {
            format!("<{}>", decl.type_arity)
        } else {
            String::new()
        };
        let candidate = if arity_count > 1 {
            let signature = decl
                .parameters
                .iter()
                .map(|param| param.ty.as_str())
                .collect::<Vec<_>>()
                .join(",");
            format!("{}{}({signature})", decl.base_scope, type_suffix)
        } else {
            format!("{}{}", decl.base_scope, type_suffix)
        };
        let occ = seen.entry(candidate.clone()).or_insert(0);
        *occ += 1;
        decl.canonical_scope = if *occ == 1 {
            candidate
        } else {
            format!("{candidate}#{occ}")
        };
    }
    for &(local_idx, decl_idx) in &out.local_fn_bindings {
        if let (Some(local), Some(decl)) = (out.locals.get_mut(local_idx), out.decls.get(decl_idx))
        {
            local.kind = CSharpLocalKind::LocalFn {
                canonical_scope: decl.canonical_scope.clone(),
            };
        }
    }
    for inv in &mut out.invocations {
        if let Some(idx) = inv.caller_decl_idx {
            if let Some(decl) = out.decls.get(idx) {
                inv.caller_scope = Some(decl.canonical_scope.clone());
            }
        }
    }
}

pub(super) fn record_pattern_or_decl(
    node: Node<'_>,
    source: &str,
    block_id: usize,
    locals: &mut Vec<CSharpLocalBinding>,
) {
    let ty = node
        .child_by_field_name("type")
        .and_then(|t| qualified_type_name(t, source));
    if let Some(n) = node.child_by_field_name("name") {
        record_designation(n, source, block_id, node.start_byte(), ty, locals);
    }
}

pub(super) fn record_linq_ident(
    node: Node<'_>,
    source: &str,
    block_id: usize,
    declared_at: usize,
    locals: &mut Vec<CSharpLocalBinding>,
) {
    if let Some(n) = node.child_by_field_name("name") {
        let ty = node
            .child_by_field_name("type")
            .and_then(|t| qualified_type_name(t, source));
        record_designation(n, source, block_id, declared_at, ty, locals);
        return;
    }
    let mut cursor = node.walk();
    if let Some(ident) = node
        .named_children(&mut cursor)
        .find(|c| c.kind() == "identifier")
    {
        record_designation(ident, source, block_id, declared_at, None, locals);
    };
}

pub(super) fn record_designation(
    node: Node<'_>,
    source: &str,
    block_id: usize,
    declared_at: usize,
    type_name: Option<String>,
    locals: &mut Vec<CSharpLocalBinding>,
) {
    let mut names = Vec::new();
    let mut stack = vec![node];
    while let Some(cur) = stack.pop() {
        match cur.kind() {
            "identifier" | "single_variable_designation" => {
                let name = clean_ident(&source[cur.byte_range()]);
                if !name.is_empty() && name != "_" {
                    names.push(name);
                }
            }
            "parenthesized_variable_designation"
            | "tuple_pattern"
            | "tuple_expression"
            | "argument"
            | "declaration_expression" => {
                let mut c = cur.walk();
                for ch in cur.named_children(&mut c) {
                    if ch.kind() != "type" {
                        stack.push(ch);
                    }
                }
            }
            _ => {}
        }
    }
    let single = names.len() == 1;
    for name in names {
        locals.push(CSharpLocalBinding {
            block_id,
            name,
            kind: CSharpLocalKind::Value {
                type_name: single.then(|| type_name.clone()).flatten(),
            },
            declared_at,
            is_member: false,
        });
    }
}
