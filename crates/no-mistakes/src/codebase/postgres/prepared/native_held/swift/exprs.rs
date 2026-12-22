//! Swift expression and call lowering for held-client analysis.
use super::super::model::{push_binding_fallback, CallIr, StmtIr};
use super::control::binding_kind;
use super::stmts::extract_stmts;
use super::types::{call_arg_nodes, is_pool_ctor_callee, lower_dynamic_nav};
use super::{find_child, find_descendant, SwiftCtx};
use tree_sitter::Node;

pub(super) fn extract_expr(
    expr: Node<'_>,
    target: Option<String>,
    ty: Option<&str>,
    ctx: &mut SwiftCtx<'_>,
    out: &mut Vec<StmtIr>,
) {
    let expr = unwrap_swift(expr);
    if let Some(source) = nav_path(expr, ctx) {
        if let Some(binding) = target {
            out.push(StmtIr::Copy { binding, source });
        }
        return;
    }
    if expr.kind() != "call_expression" {
        if expr.kind() != "lambda_literal" {
            let mut cur = expr.walk();
            for child in expr.named_children(&mut cur) {
                extract_expr(child, None, None, ctx, out);
            }
        }
        push_binding_fallback(target, binding_kind(ty, ctx), out);
        return;
    }
    let line = expr.start_position().row + 1;
    let Some(callee_node) = expr.named_child(0) else {
        return;
    };
    let closure = find_child(expr, "call_suffix").and_then(|s| {
        find_child(s, "lambda_literal").or_else(|| {
            find_child(s, "annotated_lambda").and_then(|a| find_child(a, "lambda_literal"))
        })
    });
    if callee_node.kind() == "simple_identifier" && ctx.text(callee_node) == "defer" {
        if let Some(lam) = closure {
            let (_, body) = extract_lambda(lam, ctx);
            for s in body {
                if let StmtIr::Release { handle, pool, .. } = s {
                    out.push(StmtIr::DeferRelease { handle, pool });
                }
            }
            return;
        }
    }
    lower_arg_effects(expr, ctx, out);
    let arg_names = swift_args(expr, ctx);
    if callee_node.kind() == "navigation_expression" {
        if let Some((recv, method)) = nav_parts(callee_node, ctx) {
            let callee = format!("{recv}.{method}");
            if is_pool_ctor_callee(&callee, ctx) {
                if let Some(binding) = target {
                    out.push(StmtIr::NewPool { binding });
                }
                return;
            }
            if matches!(method.as_str(), "withConnection" | "withTransaction") {
                let (binding, body) = closure
                    .map(|lam| extract_lambda(lam, ctx))
                    .unwrap_or_default();
                out.push(StmtIr::ScopedAcquire {
                    line,
                    callee,
                    pool: recv,
                    binding,
                    body,
                    propagates_return: false,
                });
                return;
            }
            if matches!(method.as_str(), "leaseConnection" | "requestConnection") {
                out.push(StmtIr::Acquire {
                    line,
                    callee,
                    pool: recv,
                    binding: target,
                    scoped_to_block: false,
                    requires_pool_release: false,
                    requires_await_release: false,
                });
                return;
            }
            if matches!(method.as_str(), "query" | "execute") {
                out.push(StmtIr::PoolQuery {
                    line,
                    callee,
                    pool: recv,
                });
                push_binding_fallback(target, binding_kind(ty, ctx), out);
                return;
            }
            if matches!(method.as_str(), "close" | "release") {
                out.push(StmtIr::Release {
                    handle: recv,
                    pool: None,
                    awaited: true,
                });
                return;
            }
            let ext = ctx.external_modules(&recv);
            out.push(StmtIr::Call(CallIr {
                line,
                callee,
                local_name: None,
                external_modules: ext,
                arg_names,
                kw_args: Vec::new(),
            }));
        } else {
            lower_dynamic_nav(callee_node, line, closure, ctx, out);
        }
    } else if callee_node.kind() == "simple_identifier" {
        let name = ctx.text(callee_node).to_owned();
        if is_pool_ctor_callee(&name, ctx) {
            if let Some(binding) = target {
                out.push(StmtIr::NewPool { binding });
            }
            return;
        }
        out.push(StmtIr::Call(CallIr {
            line,
            callee: name.clone(),
            local_name: Some(name),
            external_modules: Vec::new(),
            arg_names,
            kw_args: Vec::new(),
        }));
    }
    push_binding_fallback(target, binding_kind(ty, ctx), out);
}

fn lower_arg_effects(call: Node<'_>, ctx: &mut SwiftCtx<'_>, out: &mut Vec<StmtIr>) {
    for val in call_arg_nodes(call) {
        if val.kind() != "simple_identifier" {
            extract_expr(val, None, None, ctx, out);
        }
    }
}

fn unwrap_swift(mut node: Node<'_>) -> Node<'_> {
    while matches!(node.kind(), "try_expression" | "await_expression") {
        let mut cur = node.walk();
        let Some(inner) = node.named_children(&mut cur).last() else {
            break;
        };
        node = inner;
    }
    node
}

pub(super) fn extract_lambda(
    lam: Node<'_>,
    ctx: &mut SwiftCtx<'_>,
) -> (Option<String>, Vec<StmtIr>) {
    let binding = find_child(lam, "lambda_function_type")
        .or_else(|| find_child(lam, "lambda_function_type_parameters"))
        .or_else(|| find_child(lam, "lambda_parameter"))
        .and_then(|p| find_descendant(p, "simple_identifier"))
        .map(|n| ctx.text(n).to_owned());
    let body = extract_stmts(find_child(lam, "statements").unwrap_or(lam), ctx);
    (binding, body)
}

pub(super) fn nav_path(node: Node<'_>, ctx: &SwiftCtx<'_>) -> Option<String> {
    match node.kind() {
        "simple_identifier" => Some(ctx.text(node).to_owned()),
        "self_expression" => Some("self".to_owned()),
        "navigation_expression" => {
            let (recv, field) = nav_parts(node, ctx)?;
            Some(format!("{recv}.{field}"))
        }
        _ => None,
    }
}

fn nav_parts(node: Node<'_>, ctx: &SwiftCtx<'_>) -> Option<(String, String)> {
    let target = node
        .child_by_field_name("target")
        .or_else(|| node.named_child(0))?;
    let suffix = node
        .child_by_field_name("suffix")
        .or_else(|| node.named_child(1))?;
    let recv = nav_path(target, ctx)?;
    let method = find_descendant(suffix, "simple_identifier").map(|n| ctx.text(n).to_owned())?;
    Some((recv, method))
}

fn swift_args(call: Node<'_>, ctx: &SwiftCtx<'_>) -> Vec<Option<String>> {
    call_arg_nodes(call)
        .into_iter()
        .map(|val| nav_path(val, ctx))
        .collect()
}
