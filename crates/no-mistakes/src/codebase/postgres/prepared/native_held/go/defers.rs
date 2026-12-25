//! Go `defer` and `go` statement lowering.
use super::super::model::{BindingKind, StmtIr};
use super::decls::{clear_fields, push_fields};
use super::exprs::{extract_expr_effects, lower_call};
use super::names::hide;
use super::paths::{call_arg_names, lower_arg_effects};
use super::GoCtx;
use tree_sitter::Node;

/// Lowers `defer call(args)`: the arguments are evaluated now, the call when the function returns.
/// In `defer start()()`, `start` runs now too.
pub(super) fn extract_defer_stmt(node: Node<'_>, ctx: &GoCtx<'_>, out: &mut Vec<StmtIr>) {
    let Some(call) = node.named_child(0) else {
        return;
    };
    lower_arg_effects(call, ctx, out);
    let mut body = Vec::new();
    if let Some(func) = call.child_by_field_name("function") {
        match func.kind() {
            "func_literal" => bind_literal_params(func, call, ctx, &mut body),
            "call_expression" => extract_expr_effects(func, ctx, out),
            _ => {}
        }
    }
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

/// Gives the parameters of a called function literal the values of its arguments.
fn bind_literal_params(literal: Node<'_>, call: Node<'_>, ctx: &GoCtx<'_>, out: &mut Vec<StmtIr>) {
    let Some(params) = literal.child_by_field_name("parameters") else {
        return;
    };
    let mut cursor = params.walk();
    let mut names = Vec::new();
    for param in params.named_children(&mut cursor) {
        let mut name_cursor = param.walk();
        let ty = param.child_by_field_name("type").map(|ty| ctx.text(ty));
        let declared = param.children_by_field_name("name", &mut name_cursor);
        names.extend(declared.map(|name| (name, ty.unwrap_or_default())));
    }
    for ((name, ty), arg) in names.into_iter().zip(call_arg_names(call, ctx)) {
        let binding = hide(ctx.text(name), literal, false, out);
        out.push(match arg.clone() {
            Some(source) => StmtIr::Copy {
                binding: binding.clone(),
                source,
            },
            None => StmtIr::Clobber {
                binding: binding.clone(),
            },
        });
        // The declared type shows the fields. Known fields of the argument then replace them.
        clear_fields(&binding, ty, ctx, out);
        push_fields(&binding, ty, ctx, out);
        out.push(StmtIr::Declare {
            binding,
            source: arg,
        });
    }
}
