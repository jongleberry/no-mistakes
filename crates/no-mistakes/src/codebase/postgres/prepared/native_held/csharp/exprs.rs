//! C# expression and invocation lowering for held-client analysis.
use super::super::model::{push_binding_fallback, CallIr, StmtIr};
use super::{find_child, CsCtx};
use tree_sitter::Node;

pub(super) fn extract_acquire_decl(
    decl: Node<'_>,
    ctx: &CsCtx<'_>,
) -> Option<(String, String, usize, String)> {
    let declarator = find_child(decl, "variable_declarator")?;
    let name = ctx.text(declarator.child_by_field_name("name")?).to_owned();
    let init = find_child(declarator, "equals_value_clause")
        .and_then(|e| e.named_child(0))
        .or_else(|| declarator.named_child(1))?;
    let call = unwrap_await(init);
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
        )
    })
}

pub(super) fn extract_expr(
    expr: Node<'_>,
    target: Option<String>,
    scoped: bool,
    ty: Option<&str>,
    ctx: &CsCtx<'_>,
    out: &mut Vec<StmtIr>,
) {
    let expr = unwrap_await(expr);
    if expr.kind() == "assignment_expression" {
        if let (Some(lhs), Some(rhs)) = (
            expr.child_by_field_name("left"),
            expr.child_by_field_name("right"),
        ) {
            if lhs.kind() == "identifier" {
                extract_expr(rhs, Some(ctx.text(lhs).to_owned()), false, None, ctx, out);
            }
        }
        return;
    }
    if expr.kind() == "identifier" {
        if let Some(binding) = target {
            out.push(StmtIr::Copy {
                binding,
                source: ctx.text(expr).to_owned(),
            });
        }
        return;
    }
    if expr.kind() == "invocation_expression" {
        extract_invocation(expr, target, scoped, ty, ctx, out);
        return;
    }
    push_binding_fallback(target, ty.is_some_and(|t| ctx.is_pool_type(t)), out);
}

fn extract_invocation(
    expr: Node<'_>,
    target: Option<String>,
    scoped: bool,
    ty: Option<&str>,
    ctx: &CsCtx<'_>,
    out: &mut Vec<StmtIr>,
) {
    let line = expr.start_position().row + 1;
    let arg_names = cs_args(expr, ctx);
    if let Some((recv, method)) = member_call(expr, ctx) {
        if (recv == "NpgsqlDataSource" && method == "Create") || method == "Build" {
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
            });
            return;
        }
        if matches!(method.as_str(), "CreateCommand" | "CreateBatch") {
            out.push(StmtIr::PoolQuery {
                line,
                callee,
                pool: recv,
            });
            push_binding_fallback(target, ty.is_some_and(|t| ctx.is_pool_type(t)), out);
            return;
        }
        if matches!(
            method.as_str(),
            "DisposeAsync" | "Dispose" | "CloseAsync" | "Close"
        ) {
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
    } else if let Some(func) = expr.child_by_field_name("function") {
        if func.kind() == "identifier" {
            let name = ctx.text(func).to_owned();
            out.push(StmtIr::Call(CallIr {
                line,
                callee: name.clone(),
                local_name: Some(name),
                external_modules: Vec::new(),
                arg_names,
            }));
        }
    }
    push_binding_fallback(target, ty.is_some_and(|t| ctx.is_pool_type(t)), out);
}

fn unwrap_await(mut node: Node<'_>) -> Node<'_> {
    while node.kind() == "await_expression" {
        if let Some(inner) = node.named_child(0) {
            node = inner;
        } else {
            break;
        }
    }
    node
}

fn member_call(call: Node<'_>, ctx: &CsCtx<'_>) -> Option<(String, String)> {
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

fn cs_args(call: Node<'_>, ctx: &CsCtx<'_>) -> Vec<Option<String>> {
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
