//! Go `defer` and `go` statement lowering.
use super::super::model::{BindingKind, StmtIr};
use super::exprs::{extract_expr_effects, lower_call};
use super::paths::lower_arg_effects;
use super::GoCtx;
use tree_sitter::Node;

/// Lowers `defer call(args)`: the arguments are evaluated now, the call when the function returns.
/// In `defer start()()`, `start` runs now too.
pub(super) fn extract_defer_stmt(node: Node<'_>, ctx: &GoCtx<'_>, out: &mut Vec<StmtIr>) {
    let Some(call) = node.named_child(0) else {
        return;
    };
    lower_arg_effects(call, ctx, out);
    let function = call.child_by_field_name("function");
    if let Some(start) = function.filter(|function| function.kind() == "call_expression") {
        extract_expr_effects(start, ctx, out);
    }
    let mut body = Vec::new();
    lower_call(call, None, BindingKind::Unknown, ctx, &mut body);
    out.push(StmtIr::Defer { body: body.into() });
}

/// Lowers `go call(args)`: the arguments are evaluated before the goroutine starts.
pub(super) fn extract_go_stmt(node: Node<'_>, ctx: &GoCtx<'_>, out: &mut Vec<StmtIr>) {
    let Some(call) = node.named_child(0) else {
        return;
    };
    lower_arg_effects(call, ctx, out);
    let function = call.child_by_field_name("function");
    if let Some(start) = function.filter(|function| function.kind() == "call_expression") {
        extract_expr_effects(start, ctx, out);
    }
    let mut arm = vec![StmtIr::GoroutineStart];
    lower_call(call, None, BindingKind::Unknown, ctx, &mut arm);
    arm.push(StmtIr::GoroutineEnd);
    out.push(StmtIr::Branch {
        arms: vec![arm],
        exhaustive: false,
    });
}
