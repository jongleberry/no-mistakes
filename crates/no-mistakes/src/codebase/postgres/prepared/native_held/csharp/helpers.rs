//! Helper utilities for C# AST unwrapping and call inspection.
use super::CsCtx;
use tree_sitter::Node;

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
