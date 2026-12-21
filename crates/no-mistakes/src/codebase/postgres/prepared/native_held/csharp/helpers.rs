//! Helper utilities for C# AST unwrapping and call inspection.
use super::super::model::StmtIr;
use super::exprs::extract_expr;
use super::{find_child, CsCtx};
use tree_sitter::Node;

pub(super) fn extract_var_decl(
    decl: Node<'_>,
    scoped: bool,
    ctx: &mut CsCtx<'_>,
    out: &mut Vec<StmtIr>,
) {
    let ty = decl
        .child_by_field_name("type")
        .map(|t| ctx.text(t).to_owned());
    let mut cur = decl.walk();
    for child in decl.named_children(&mut cur) {
        if child.kind() != "variable_declarator" {
            continue;
        }
        let Some(name) = child
            .child_by_field_name("name")
            .map(|n| ctx.text(n).to_owned())
        else {
            continue;
        };
        if let Some(t) = ty.as_ref().filter(|t| t.as_str() != "var") {
            ctx.var_types.insert(name.clone(), t.clone());
        }
        let init = find_child(child, "equals_value_clause")
            .and_then(|e| e.named_child(0))
            .or_else(|| child.named_child(1));
        if let Some(init) = init {
            extract_expr(init, Some(name), scoped, ty.as_deref(), ctx, out);
        }
    }
}

pub(super) fn unwrap_await<'a>(mut node: Node<'a>, ctx: &CsCtx<'_>) -> Node<'a> {
    loop {
        if matches!(node.kind(), "await_expression" | "parenthesized_expression") {
            if let Some(inner) = node.named_child(0) {
                node = inner;
                continue;
            }
        }
        if node.kind() == "invocation_expression" {
            if let Some(func) = node.child_by_field_name("function") {
                if func.kind() == "member_access_expression" {
                    let is_cfg = func
                        .child_by_field_name("name")
                        .is_some_and(|n| ctx.text(n) == "ConfigureAwait");
                    if is_cfg {
                        if let Some(inner) = func.child_by_field_name("expression") {
                            node = inner;
                            continue;
                        }
                    }
                }
            }
        }
        break;
    }
    node
}

pub(super) fn member_call(call: Node<'_>, ctx: &CsCtx<'_>) -> Option<(String, String)> {
    let func = call.child_by_field_name("function")?;
    if func.kind() != "member_access_expression" {
        return None;
    }
    let expr = func.child_by_field_name("expression")?;
    let name = func.child_by_field_name("name")?;
    let recv = if expr.kind() == "identifier" {
        ctx.text(expr).to_owned()
    } else if expr.kind() == "object_creation_expression"
        && ctx.text(expr).contains("NpgsqlDataSourceBuilder")
    {
        "NpgsqlDataSourceBuilder".to_owned()
    } else {
        return None;
    };
    Some((recv, ctx.text(name).to_owned()))
}

pub(super) fn cs_args(call: Node<'_>, ctx: &CsCtx<'_>) -> Vec<Option<String>> {
    let Some(list) = call.child_by_field_name("arguments") else {
        return Vec::new();
    };
    let mut cur = list.walk();
    list.named_children(&mut cur)
        .map(|arg| {
            let inner = if arg.kind() == "argument" {
                arg.named_child(0)?
            } else {
                arg
            };
            (inner.kind() == "identifier").then(|| ctx.text(inner).to_owned())
        })
        .collect()
}
