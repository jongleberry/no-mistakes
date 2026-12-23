//! C# expression and invocation lowering for held-client analysis.
use super::super::model::{push_binding_fallback, BindingKind, CallIr, StmtIr};
use super::helpers::{
    binding_kind, cs_args, member_call, member_path, sync_this_field, unwrap_await_status,
};
use super::types::object_creation_kind;
use super::using_stmt::extract_lambda_expr;
use super::CsCtx;
use tree_sitter::Node;

pub(super) fn extract_expr(
    expr: Node<'_>,
    target: Option<String>,
    scoped: bool,
    ty: Option<&str>,
    ctx: &CsCtx<'_>,
    out: &mut Vec<StmtIr>,
) {
    let (expr, awaited) = unwrap_await_status(expr, ctx);
    if expr.kind() == "assignment_expression" {
        if let (Some(lhs), Some(rhs)) = (
            expr.child_by_field_name("left"),
            expr.child_by_field_name("right"),
        ) {
            let lhs_name = member_path(lhs, ctx);
            extract_expr(rhs, lhs_name.clone(), false, None, ctx, out);
            if let Some(name) = lhs_name {
                sync_this_field(name, ctx, out);
            }
        }
        return;
    }
    if let Some(source) = member_path(expr, ctx) {
        if let Some(binding) = target {
            out.push(StmtIr::Copy { binding, source });
        }
        return;
    }
    if expr.kind() == "invocation_expression" {
        extract_invocation(expr, target, scoped, ty, awaited, ctx, out);
        return;
    }
    if matches!(
        expr.kind(),
        "lambda_expression" | "anonymous_method_expression"
    ) {
        extract_lambda_expr(expr, ctx, out);
        push_binding_fallback(target, binding_kind(ty, ctx), out);
        return;
    }
    let mut cur = expr.walk();
    for child in expr.named_children(&mut cur) {
        extract_expr(child, None, false, None, ctx, out);
    }
    if expr.kind().ends_with("object_creation_expression") {
        out.push(StmtIr::MayThrow);
    }
    let mut kind = binding_kind(ty, ctx);
    if kind == BindingKind::Unknown {
        kind = object_creation_kind(expr, ctx);
    }
    push_binding_fallback(target, kind, out);
}

fn extract_invocation(
    expr: Node<'_>,
    target: Option<String>,
    scoped: bool,
    ty: Option<&str>,
    awaited: bool,
    ctx: &CsCtx<'_>,
    out: &mut Vec<StmtIr>,
) {
    lower_arg_effects(expr, ctx, out);
    let line = expr.start_position().row + 1;
    let arg_names = cs_args(expr, ctx);
    if let Some((recv, method)) = member_call(expr, ctx) {
        let is_create = method == "Create"
            && (recv == "Npgsql.NpgsqlDataSource"
                || (recv == "NpgsqlDataSource" && ctx.usings.contains("Npgsql")));
        let is_build = method == "Build" && ctx.is_pool_builder(&recv);
        if is_create || is_build {
            if let Some(binding) = target {
                out.push(StmtIr::NewPool { binding });
            }
            return;
        }
        let callee = format!("{recv}.{method}");
        if matches!(method.as_str(), "OpenConnectionAsync" | "OpenConnection") {
            out.push(StmtIr::Acquire {
                line,
                callee,
                pool: recv,
                binding: target,
                scoped_to_block: scoped,
                requires_pool_release: false,
                requires_await_release: false,
            });
            return;
        }
        if method == "CreateConnection" {
            if let Some(binding) = target {
                out.push(StmtIr::CreateClosed {
                    binding,
                    pool: recv,
                    scoped_to_block: scoped,
                });
            }
            return;
        }
        if matches!(method.as_str(), "OpenAsync" | "Open") {
            out.push(StmtIr::OpenClosed {
                line,
                callee,
                handle: recv,
            });
            return;
        }
        if matches!(method.as_str(), "CreateCommand" | "CreateBatch") {
            out.push(StmtIr::PoolQuery {
                line,
                callee,
                pool: recv,
            });
            push_binding_fallback(target, binding_kind(ty, ctx), out);
            return;
        }
        if matches!(
            method.as_str(),
            "DisposeAsync" | "Dispose" | "CloseAsync" | "Close"
        ) {
            let is_async = matches!(method.as_str(), "DisposeAsync" | "CloseAsync");
            if !is_async || awaited {
                out.push(StmtIr::Release {
                    handle: recv,
                    pool: None,
                    awaited: true,
                });
            }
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
    } else if let Some(func) = expr.child_by_field_name("function") {
        if func.kind() == "identifier" {
            let name = ctx.text(func).to_owned();
            out.push(StmtIr::Call(CallIr {
                line,
                callee: name.clone(),
                local_name: Some(name),
                external_modules: Vec::new(),
                arg_names,
                kw_args: Vec::new(),
            }));
        } else if func.kind() == "member_access_expression" {
            if let Some(inner) = func.child_by_field_name("expression") {
                extract_expr(inner, None, false, None, ctx, out);
                out.push(StmtIr::MayThrow);
            }
            if ctx.has_driver_import() {
                if let Some(m) = func.child_by_field_name("name").map(|n| ctx.text(n)) {
                    if matches!(m, "OpenConnectionAsync" | "OpenConnection") {
                        out.push(StmtIr::Unanalyzable {
                            line,
                            callee: format!("<dynamic>.{m}"),
                        });
                    }
                }
            }
        }
    }
    push_binding_fallback(target, binding_kind(ty, ctx), out);
}

pub(super) fn lower_arg_effects(call: Node<'_>, ctx: &CsCtx<'_>, out: &mut Vec<StmtIr>) {
    let Some(list) = call.child_by_field_name("arguments") else {
        return;
    };
    let mut cur = list.walk();
    for arg in list.named_children(&mut cur) {
        let inner = if arg.kind() == "argument" {
            let Some(child) = arg.named_child(0) else {
                continue;
            };
            child
        } else {
            arg
        };
        if inner.kind() != "identifier" {
            extract_expr(inner, None, false, None, ctx, out);
        }
    }
}
