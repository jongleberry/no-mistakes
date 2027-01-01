//! Swift expression and call lowering for held-client analysis.
use super::super::model::{push_binding_fallback, CallIr, StmtIr};
use super::control::binding_kind;
use super::helpers::{extract_lambda, find_call_closure, unwrap_swift};
use super::types::{call_arg_nodes, is_pool_ctor_callee, is_release_method, lower_dynamic_nav};
use super::{find_descendant, SwiftCtx};
use tree_sitter::Node;

pub(super) fn extract_expr(
    expr: Node<'_>,
    target: Option<String>,
    ty: Option<&str>,
    ctx: &mut SwiftCtx<'_>,
    out: &mut Vec<StmtIr>,
) {
    let outer_try = ctx.in_try;
    let expr = unwrap_swift(expr, ctx);
    // `try await task.value` can throw without a call.
    if ctx.in_try && !outer_try && expr.kind() != "call_expression" {
        out.push(StmtIr::MayThrow);
    }
    extract_unwrapped(expr, target, ty, ctx, out);
    ctx.in_try = outer_try;
}

fn extract_unwrapped(
    expr: Node<'_>,
    target: Option<String>,
    ty: Option<&str>,
    ctx: &mut SwiftCtx<'_>,
    out: &mut Vec<StmtIr>,
) {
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
    let closure = find_call_closure(expr);
    if callee_node.kind() == "simple_identifier" && ctx.text(callee_node) == "defer" {
        if let Some(lam) = closure {
            let body = extract_lambda(lam, ctx).1.into();
            out.push(StmtIr::Defer { body });
            return;
        }
    }
    lower_arg_effects(expr, ctx, out);
    let arg_names = swift_args(expr, ctx);
    let member = nav_parts(callee_node, ctx);
    let releases = member.as_ref().is_some_and(|(_, m)| is_release_method(m));
    // A call on another call's result throws after that call, which may be a release.
    let on_result = member.is_none() && callee_node.kind() == "navigation_expression";
    if ctx.in_try && !releases && !on_result {
        out.push(StmtIr::MayThrow);
    }
    if callee_node.kind() == "navigation_expression" {
        if let Some((recv, method)) = member {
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
            if releases {
                // `cleaner.release(conn)` may release its argument.
                let args = arg_names.into_iter().flatten();
                out.extend(args.map(|handle| StmtIr::MaybeAbsent { handle }));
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
            if ctx.in_try {
                out.push(StmtIr::MayThrow);
            }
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
