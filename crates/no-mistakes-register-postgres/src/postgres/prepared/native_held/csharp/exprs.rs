//! C# expression and invocation lowering for held-client analysis.
use super::super::effect::note_effect;
use super::super::model::{push_binding_fallback, BindingKind, StmtIr};
use super::effects::expr_effect;
use super::helpers::{binding_kind, member_path, sync_this_field, unwrap_await_status};
use super::invocations::extract_invocation;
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
    let start = out.len();
    lower_expr(expr, target, scoped, ty, ctx, out);
    note_effect(expr_effect(expr, ctx), start, out);
}

fn lower_expr(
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
            let reads = expr.child_by_field_name("operator");
            if lhs_name.is_none() && reads.is_some_and(|op| ctx.text(op) != "=") {
                extract_expr(lhs, None, false, None, ctx, out);
            }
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
