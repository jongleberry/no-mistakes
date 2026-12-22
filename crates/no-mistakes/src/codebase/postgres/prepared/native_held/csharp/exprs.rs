//! C# expression and invocation lowering for held-client analysis.
use super::super::model::{push_binding_fallback, BindingKind, CallIr, StmtIr};
use super::helpers::{
    binding_kind, cs_args, member_call, member_path, sync_this_field, unwrap_await,
    unwrap_await_status,
};
use super::{find_child, CsCtx};
use tree_sitter::Node;

pub(super) fn extract_acquire_decl<'a>(
    decl: Node<'a>,
    ctx: &CsCtx<'_>,
) -> Option<(String, String, usize, String, Node<'a>)> {
    let declarator = find_child(decl, "variable_declarator")?;
    let name = ctx.text(declarator.child_by_field_name("name")?).to_owned();
    let init = find_child(declarator, "equals_value_clause")
        .and_then(|e| e.named_child(0))
        .or_else(|| declarator.named_child(1))?;
    let call = unwrap_await(init, ctx);
    let (recv, method) = member_call(call, ctx)?;
    matches!(
        method.as_str(),
        "OpenConnectionAsync" | "OpenConnection" | "CreateConnection"
    )
    .then(|| {
        (
            name,
            recv.clone(),
            call.start_position().row + 1,
            format!("{recv}.{method}"),
            call,
        )
    })
}

pub(super) fn lower_arg_effects_pub(call: Node<'_>, ctx: &CsCtx<'_>, out: &mut Vec<StmtIr>) {
    lower_arg_effects(call, ctx, out);
}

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
    let mut cur = expr.walk();
    for child in expr.named_children(&mut cur) {
        extract_expr(child, None, false, None, ctx, out);
    }
    let mut kind = binding_kind(ty, ctx);
    if kind == BindingKind::Unknown
        && expr.kind() == "object_creation_expression"
        && !ctx.text(expr).contains("NpgsqlDataSourceBuilder")
    {
        kind = BindingKind::NonPool;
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
        if matches!(
            method.as_str(),
            "OpenConnectionAsync" | "OpenConnection" | "CreateConnection"
        ) {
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
            }
        }
    }
    push_binding_fallback(target, binding_kind(ty, ctx), out);
}

fn lower_arg_effects(call: Node<'_>, ctx: &CsCtx<'_>, out: &mut Vec<StmtIr>) {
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
