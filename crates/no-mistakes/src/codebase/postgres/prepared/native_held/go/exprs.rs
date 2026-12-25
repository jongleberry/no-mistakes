//! Go expression and call lowering for held-client analysis.
use super::super::model::{push_binding_fallback, BindingKind, CallIr, StmtIr};
use super::captures::{extract_literal_value, mark_captured_releases};
use super::package_io::record_assigned;
use super::paths::{call_arg_names, lower_arg_effects, push_handoff, selector_call, selector_path};
use super::receivers::lower_computed_call;
use super::stmts::extract_block;
use super::types::{is_acquire_method, is_query_method, is_release_method};
use super::GoCtx;
use tree_sitter::Node;

pub(super) fn extract_assign(
    target: Option<String>,
    expr: Node<'_>,
    ty: Option<&str>,
    ctx: &GoCtx<'_>,
    out: &mut Vec<StmtIr>,
) {
    if let Some(source) = selector_path(expr, ctx) {
        if let Some(binding) = target {
            out.push(StmtIr::Copy { binding, source });
        }
        return;
    }
    let kind = ty.map_or(BindingKind::Unknown, |t| ctx.classify_type(t));
    if expr.kind() == "call_expression" {
        if let Some((recv, method)) = selector_call(expr, ctx) {
            if ctx.is_pool_ctor(&recv, &method) {
                lower_arg_effects(expr, ctx, out);
                if let Some(binding) = target {
                    out.push(StmtIr::NewPool { binding });
                }
                return;
            }
            if ctx.is_sync_ctor(&recv) {
                lower_arg_effects(expr, ctx, out);
                record_assigned(expr, (&recv, &method), ctx, out);
                if let Some(binding) = target {
                    out.push(StmtIr::NonPool { binding });
                }
                return;
            }
        }
        if kind == BindingKind::Pool {
            lower_arg_effects(expr, ctx, out);
            if let Some(binding) = target {
                out.push(StmtIr::OpaquePool { binding });
            }
            return;
        }
        extract_call_expr(expr, target, kind, ctx, out);
        return;
    }
    extract_expr_effects(expr, ctx, out);
    let final_kind = if kind == BindingKind::Unknown {
        literal_type(expr, ctx).map_or(BindingKind::Unknown, |ty| ctx.classify_type(ty))
    } else {
        kind
    };
    push_binding_fallback(target, final_kind, out);
}

/// The type of `Store{...}` and `&Store{...}`.
pub(super) fn literal_type<'a>(expr: Node<'a>, ctx: &GoCtx<'a>) -> Option<&'a str> {
    let literal = if expr.kind() == "unary_expression" {
        expr.child_by_field_name("operand")?
    } else {
        expr
    };
    let ty = (literal.kind() == "composite_literal").then(|| literal.child_by_field_name("type"));
    ty?.map(|ty| ctx.text(ty))
}

pub(super) fn extract_expr_effects(expr: Node<'_>, ctx: &GoCtx<'_>, out: &mut Vec<StmtIr>) {
    if expr.kind() == "call_expression" {
        return extract_call_expr(expr, None, BindingKind::Unknown, ctx, out);
    }
    if expr.kind() == "func_literal" {
        mark_captured_releases(expr, ctx, out);
        return;
    }
    if expr.kind() == "literal_value" {
        extract_literal_value(expr, ctx, out);
        return;
    }
    let mut cur = expr.walk();
    for child in expr.named_children(&mut cur) {
        extract_expr_effects(child, ctx, out);
    }
}

pub(super) fn extract_call_expr(
    expr: Node<'_>,
    target: Option<String>,
    kind: BindingKind,
    ctx: &GoCtx<'_>,
    out: &mut Vec<StmtIr>,
) {
    lower_arg_effects(expr, ctx, out);
    lower_call(expr, target, kind, ctx, out);
}

/// Lowers a call whose arguments are already lowered.
pub(super) fn lower_call(
    expr: Node<'_>,
    target: Option<String>,
    kind: BindingKind,
    ctx: &GoCtx<'_>,
    out: &mut Vec<StmtIr>,
) {
    let Some(func) = expr.child_by_field_name("function") else {
        return;
    };
    if func.kind() == "func_literal" {
        if let Some(body) = func.child_by_field_name("body") {
            out.push(StmtIr::Block {
                body: extract_block(body, ctx),
                runs_defers: true,
                propagates_return: false,
            });
        }
        return;
    }
    let line = expr.start_position().row + 1;
    let arg_names = call_arg_names(expr, ctx);
    if let Some((recv, method)) = selector_call(expr, ctx) {
        let callee = format!("{recv}.{method}");
        let ext = ctx.external_modules(&recv);
        if !ext.is_empty() {
            out.push(StmtIr::Call(CallIr {
                line,
                callee,
                local_name: None,
                external_modules: ext,
                arg_names,
                kw_args: Vec::new(),
            }));
            push_binding_fallback(target, kind, out);
            return;
        }
        if is_acquire_method(&method) {
            out.push(StmtIr::Acquire {
                line,
                callee,
                pool: recv,
                binding: target,
                scoped_to_block: false,
                requires_pool_release: false,
                requires_await_release: false,
            });
            push_handoff(arg_names, out);
            return;
        }
        if is_query_method(&method) {
            out.push(StmtIr::PoolQuery {
                line,
                callee,
                pool: recv,
            });
            push_handoff(arg_names, out);
            push_binding_fallback(target, kind, out);
            return;
        }
        if is_release_method(&method) {
            out.push(StmtIr::Release {
                handle: recv,
                pool: None,
                awaited: true,
            });
            push_handoff(arg_names, out);
            return;
        }
        out.push(StmtIr::Call(CallIr {
            line,
            callee,
            local_name: None,
            external_modules: Vec::new(),
            arg_names,
            kw_args: Vec::new(),
        }));
    } else if func.kind() == "identifier" {
        let name = ctx.text(func).to_owned();
        out.push(StmtIr::Call(CallIr {
            line,
            callee: name.clone(),
            local_name: Some(name),
            external_modules: Vec::new(),
            arg_names,
            kw_args: Vec::new(),
        }));
    } else if func.kind() == "selector_expression" {
        lower_computed_call(expr, func, ctx, out);
        push_handoff(arg_names, out);
    } else {
        push_handoff(arg_names, out);
    }
    push_binding_fallback(target, kind, out);
}
