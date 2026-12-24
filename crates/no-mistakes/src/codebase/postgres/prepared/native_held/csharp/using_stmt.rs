//! C# `using` statement and fallback statement lowering.
use super::super::model::{BindingKind, StmtIr};
use super::exprs::{extract_expr, lower_arg_effects};
use super::helpers::{
    extract_acquire_decl, extract_var_decl, member_call, member_path, unwrap_await,
};
use super::stmts::{extract_block, extract_stmt, extract_stmt_or_block};
use super::{find_child, CsCtx};
use tree_sitter::Node;

pub(super) fn extract_lambda_expr(node: Node<'_>, ctx: &CsCtx<'_>, out: &mut Vec<StmtIr>) {
    let mut lam_ctx = CsCtx {
        src: ctx.src,
        usings: ctx.usings.clone(),
        var_types: ctx.var_types.clone(),
        field_names: ctx.field_names.clone(),
    };
    let mut body = Vec::new();
    if let Some(params) = node.child_by_field_name("parameters") {
        let mut cur = params.walk();
        for p in params
            .named_children(&mut cur)
            .filter(|n| n.kind() == "parameter")
        {
            if let (Some(n), Some(t)) = (
                p.child_by_field_name("name")
                    .map(|x| lam_ctx.text(x).to_owned()),
                p.child_by_field_name("type")
                    .map(|x| lam_ctx.text(x).to_owned()),
            ) {
                match lam_ctx.classify_type(&t) {
                    BindingKind::Pool => body.push(StmtIr::OpaquePool { binding: n.clone() }),
                    BindingKind::NonPool => body.push(StmtIr::NonPool { binding: n.clone() }),
                    BindingKind::Unknown => {}
                }
                lam_ctx.var_types.insert(n, t);
            }
        }
    }
    if let Some(b) = node.child_by_field_name("body") {
        if b.kind() == "block" {
            body.extend(extract_block(b, &mut lam_ctx));
        } else {
            extract_expr(b, None, false, None, &lam_ctx, &mut body);
        }
    }
    out.push(StmtIr::Branch {
        arms: vec![vec![StmtIr::Block {
            body,
            runs_defers: false,
            propagates_return: false,
        }]],
        exhaustive: false,
    });
}

pub(super) fn extract_fallback_stmt(node: Node<'_>, ctx: &mut CsCtx<'_>, out: &mut Vec<StmtIr>) {
    if matches!(
        node.kind(),
        "break_statement"
            | "continue_statement"
            | "goto_statement"
            | "empty_statement"
            | "local_function_statement"
    ) {
        return;
    }
    let mut cur = node.walk();
    for child in node.named_children(&mut cur) {
        if child.kind() == "block" || child.kind().ends_with("_statement") {
            extract_stmt(child, ctx, out);
        } else {
            extract_expr(child, None, false, None, ctx, out);
        }
    }
}

pub(super) fn extract_using(node: Node<'_>, ctx: &mut CsCtx<'_>, out: &mut Vec<StmtIr>) {
    let body_node = node.child_by_field_name("body").or_else(|| {
        u32::try_from(node.named_child_count().checked_sub(1)?)
            .ok()
            .and_then(|i| node.named_child(i))
    });
    let body_id = body_node.map(|b| b.id());
    let body_stmts = body_node
        .map(|b| extract_stmt_or_block(b, ctx))
        .unwrap_or_default();
    if let Some(decl) = find_child(node, "variable_declaration") {
        extract_using_decl(decl, body_stmts, ctx, out);
        return;
    }
    let mut cur = node.walk();
    let resource = node
        .named_children(&mut cur)
        .find(|c| Some(c.id()) != body_id);
    if let Some(expr) = resource {
        extract_using_expr(expr, body_stmts, ctx, out);
        return;
    }
    out.push(StmtIr::Block {
        body: body_stmts,
        runs_defers: false,
        propagates_return: true,
    });
}

fn extract_using_decl(
    decl: Node<'_>,
    body_stmts: Vec<StmtIr>,
    ctx: &mut CsCtx<'_>,
    out: &mut Vec<StmtIr>,
) {
    if let Some((binding, pool, line, callee, call)) = extract_acquire_decl(decl, ctx) {
        lower_arg_effects(call, ctx, out);
        out.push(StmtIr::ScopedAcquire {
            line,
            callee,
            pool,
            binding: Some(binding),
            body: body_stmts,
            propagates_return: true,
        });
        return;
    }
    let mut scoped_body = Vec::new();
    extract_var_decl(decl, true, ctx, &mut scoped_body);
    scoped_body.extend(body_stmts);
    out.push(StmtIr::Block {
        body: scoped_body,
        runs_defers: false,
        propagates_return: true,
    });
}

fn extract_using_expr(
    expr: Node<'_>,
    body_stmts: Vec<StmtIr>,
    ctx: &mut CsCtx<'_>,
    out: &mut Vec<StmtIr>,
) {
    let inner = unwrap_await(expr, ctx);
    if let Some(handle) = member_path(inner, ctx) {
        out.push(StmtIr::Try {
            body: body_stmts,
            handlers: Vec::new(),
            catches_all: false,
            cancel_handlers: Vec::new(),
            end_can_throw: true,
            else_body: Vec::new(),
            finally_body: vec![StmtIr::Release {
                handle,
                pool: None,
                awaited: true,
            }],
        });
        return;
    }
    if inner.kind() == "invocation_expression" {
        if let Some((recv, method)) = member_call(inner, ctx) {
            if matches!(method.as_str(), "OpenConnectionAsync" | "OpenConnection") {
                lower_arg_effects(inner, ctx, out);
                out.push(StmtIr::ScopedAcquire {
                    line: inner.start_position().row + 1,
                    callee: format!("{recv}.{method}"),
                    pool: recv,
                    binding: None,
                    body: body_stmts,
                    propagates_return: true,
                });
                return;
            }
        }
    }
    extract_expr(expr, None, false, None, ctx, out);
    out.push(StmtIr::Block {
        body: body_stmts,
        runs_defers: false,
        propagates_return: true,
    });
}
