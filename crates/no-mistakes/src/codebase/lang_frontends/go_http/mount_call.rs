use super::constructors::is_router;
use super::env::{eval_receiver, first_expression, RouterCallRef, RouterState};
use super::fields::infer_expr_type;
use std::collections::{HashMap, HashSet};
use tree_sitter::Node;

pub(super) fn extract_router_call_ref(
    expr: Node<'_>,
    source: &str,
    env: &HashMap<String, RouterState>,
    var_types: &HashMap<String, (Option<String>, String)>,
) -> Option<RouterCallRef> {
    let expr = unwrap_parens(expr)?;
    if expr.kind() != "call_expression" {
        return None;
    }
    let func = expr.child_by_field_name("function")?;
    if is_router(func, source) {
        return None;
    }
    let line = expr.start_position().row + 1;
    match func.kind() {
        "identifier" => {
            let name = source.get(func.byte_range())?.trim();
            (!name.is_empty()).then(|| RouterCallRef {
                pkg: None,
                receiver_type: None,
                name: name.to_owned(),
                line,
            })
        }
        "selector_expression" => {
            let op = func.child_by_field_name("operand")?;
            let field = func.child_by_field_name("field")?;
            let name = source.get(field.byte_range())?.trim();
            if name.is_empty() || matches!(name, "Group" | "PathPrefix" | "Subrouter" | "With") {
                return None;
            }
            if let Some((pkg, ty)) = infer_expr_type(op, source) {
                return Some(RouterCallRef {
                    pkg,
                    receiver_type: Some(ty),
                    name: name.to_owned(),
                    line,
                });
            }
            if op.kind() != "identifier" {
                return None;
            }
            let recv_name = source.get(op.byte_range())?.trim();
            if let Some((pkg, ty)) = var_types.get(recv_name) {
                return Some(RouterCallRef {
                    pkg: pkg.clone(),
                    receiver_type: Some(ty.clone()),
                    name: name.to_owned(),
                    line,
                });
            }
            if !matches!(eval_receiver(op, source, env), RouterState::NotRouter)
                && env.contains_key(recv_name)
            {
                return None;
            }
            Some(RouterCallRef {
                pkg: Some(recv_name.to_owned()),
                receiver_type: None,
                name: name.to_owned(),
                line,
            })
        }
        _ => None,
    }
}

pub(super) fn unwrap_parens(mut node: Node<'_>) -> Option<Node<'_>> {
    while node.kind() == "parenthesized_expression" {
        node = first_expression(node)?;
    }
    Some(node)
}

pub(super) fn returned_identifiers(
    body: Node<'_>,
    source: &str,
    named_result: Option<&str>,
) -> HashSet<String> {
    let mut names = HashSet::new();
    collect_returns(body, &mut |expr| match expr {
        Some(expr) => {
            if let Some(inner) = unwrap_parens(expr).filter(|n| n.kind() == "identifier") {
                if let Some(name) = source.get(inner.byte_range()) {
                    names.insert(name.to_owned());
                }
            }
        }
        None => {
            if let Some(name) = named_result {
                names.insert(name.to_owned());
            }
        }
    });
    names
}

pub(super) fn has_unknown_return(
    body: Node<'_>,
    source: &str,
    tracked_vars: &HashSet<String>,
    named_result: Option<&str>,
) -> bool {
    let mut unknown = false;
    collect_returns(body, &mut |expr| {
        let is_tracked = match expr {
            Some(expr) => unwrap_parens(expr)
                .filter(|n| n.kind() == "identifier")
                .and_then(|n| source.get(n.byte_range()))
                .is_some_and(|name| tracked_vars.contains(name)),
            None => named_result.is_some_and(|name| tracked_vars.contains(name)),
        };
        if !is_tracked {
            unknown = true;
        }
    });
    unknown
}

fn collect_returns(node: Node<'_>, visit: &mut impl FnMut(Option<Node<'_>>)) {
    if matches!(
        node.kind(),
        "func_literal" | "function_declaration" | "method_declaration"
    ) {
        return;
    }
    if node.kind() == "return_statement" {
        let mut cursor = node.walk();
        let list = node
            .named_children(&mut cursor)
            .find(|n| n.kind() == "expression_list");
        visit(list.and_then(first_expression));
        return;
    }
    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor) {
        collect_returns(child, visit);
    }
}

pub(super) fn resolve_owner(
    owner: Option<String>,
    aliases: &[(String, Option<String>)],
) -> Option<String> {
    let mut current = owner?;
    for (alias, target) in aliases.iter().rev() {
        if *alias == current {
            current = target.clone()?;
        }
    }
    Some(current)
}

pub(super) fn handler_name(node: Node<'_>, source: &str) -> Option<String> {
    if node.kind() == "func_literal" {
        return Some(String::new());
    }
    matches!(
        node.kind(),
        "identifier" | "selector_expression" | "call_expression"
    )
    .then(|| source.get(node.byte_range()).map(str::trim))
    .flatten()
    .filter(|text| !text.is_empty())
    .map(str::to_string)
}

pub(super) fn join_if(base: &str, path: &str) -> String {
    if base.is_empty() {
        crate::codebase::lang_frontends::http_evidence::normalize_route_path(path)
    } else {
        crate::codebase::lang_frontends::http_evidence::join_route_prefix(base, path)
    }
}
