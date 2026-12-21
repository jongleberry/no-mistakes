//! Swift expression and call lowering for held-client analysis.
use super::super::model::{push_binding_fallback, CallIr, StmtIr};
use super::stmts::extract_stmts;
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
    if expr.kind() == "simple_identifier" {
        if let Some(binding) = target {
            out.push(StmtIr::Copy {
                binding,
                source: ctx.text(expr).to_owned(),
            });
        }
        return;
    }
    if expr.kind() != "call_expression" {
        push_binding_fallback(target, ty.is_some_and(|t| ctx.is_pool_type(t)), out);
        return;
    }
    let line = expr.start_position().row + 1;
    let Some(callee_node) = expr.named_child(0) else {
        return;
    };
    let arg_names = swift_args(expr, ctx);
    let closure = find_child(expr, "call_suffix").and_then(|s| {
        find_child(s, "lambda_literal").or_else(|| {
            find_child(s, "annotated_lambda").and_then(|a| find_child(a, "lambda_literal"))
        })
    });
    if callee_node.kind() == "navigation_expression" {
        if let Some((recv, method)) = nav_parts(callee_node, ctx) {
            let callee = format!("{recv}.{method}");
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
                });
                return;
            }
            if matches!(method.as_str(), "query" | "execute") {
                out.push(StmtIr::PoolQuery {
                    line,
                    callee,
                    pool: recv,
                });
                push_binding_fallback(target, ty.is_some_and(|t| ctx.is_pool_type(t)), out);
                return;
            }
            if matches!(method.as_str(), "close" | "release") {
                out.push(StmtIr::Release {
                    handle: recv,
                    pool: None,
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
            }));
        }
    } else if callee_node.kind() == "simple_identifier" {
        let name = ctx.text(callee_node).to_owned();
        if matches!(
            name.as_str(),
            "PostgresClient" | "EventLoopGroupConnectionPool"
        ) {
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
        }));
    }
    push_binding_fallback(target, ty.is_some_and(|t| ctx.is_pool_type(t)), out);
}

fn unwrap_swift(mut node: Node<'_>) -> Node<'_> {
    while matches!(node.kind(), "try_expression" | "await_expression") {
        let mut cur = node.walk();
        let inner = node.named_children(&mut cur).last();
        if let Some(inner) = inner {
            node = inner;
        } else {
            break;
        }
    }
    node
}

fn extract_lambda(lam: Node<'_>, ctx: &mut SwiftCtx<'_>) -> (Option<String>, Vec<StmtIr>) {
    let binding = find_child(lam, "lambda_function_type_parameters")
        .or_else(|| find_child(lam, "lambda_parameter"))
        .and_then(|p| find_descendant(p, "simple_identifier"))
        .map(|n| ctx.text(n).to_owned());
    let body = if let Some(s) = find_child(lam, "statements") {
        extract_stmts(s, ctx)
    } else {
        extract_stmts(lam, ctx)
    };
    (binding, body)
}

fn nav_parts(node: Node<'_>, ctx: &SwiftCtx<'_>) -> Option<(String, String)> {
    let target = node
        .child_by_field_name("target")
        .or_else(|| node.named_child(0))?;
    let suffix = node
        .child_by_field_name("suffix")
        .or_else(|| node.named_child(1))?;
    let recv = (target.kind() == "simple_identifier").then(|| ctx.text(target).to_owned())?;
    let method = find_descendant(suffix, "simple_identifier").map(|n| ctx.text(n).to_owned())?;
    Some((recv, method))
}

fn swift_args(call: Node<'_>, ctx: &SwiftCtx<'_>) -> Vec<Option<String>> {
    let Some(suffix) =
        find_child(call, "call_suffix").or_else(|| find_child(call, "constructor_suffix"))
    else {
        return Vec::new();
    };
    let Some(args) = find_child(suffix, "value_arguments") else {
        return Vec::new();
    };
    let mut cur = args.walk();
    args.named_children(&mut cur)
        .filter(|c| c.kind() == "value_argument")
        .map(|arg| {
            let mut acur = arg.walk();
            let val = arg
                .child_by_field_name("value")
                .or_else(|| arg.named_children(&mut acur).last())?;
            (val.kind() == "simple_identifier").then(|| ctx.text(val).to_owned())
        })
        .collect()
}
