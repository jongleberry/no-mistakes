//! Go expression and call lowering for held-client analysis.
use super::super::model::{CallIr, StmtIr};
use super::stmts::extract_block;
use super::GoCtx;
use tree_sitter::Node;

pub(super) fn extract_assign(
    target: Option<String>,
    expr: Node<'_>,
    ty: Option<&str>,
    ctx: &GoCtx<'_>,
    out: &mut Vec<StmtIr>,
) {
    if expr.kind() == "identifier" {
        if let Some(binding) = target {
            out.push(StmtIr::Copy {
                binding,
                source: ctx.text(expr).to_owned(),
            });
        }
        return;
    }
    if expr.kind() == "call_expression" {
        if let Some((recv, method)) = selector_call(expr, ctx) {
            if ctx.is_pool_ctor(&recv, &method) {
                if let Some(binding) = target {
                    out.push(StmtIr::NewPool { binding });
                }
                return;
            }
        }
        if ty.is_some_and(|t| ctx.is_pool_type(t)) {
            if let Some(binding) = target {
                out.push(StmtIr::OpaquePool { binding });
            }
            return;
        }
        extract_call_expr(expr, target, ctx, out);
        return;
    }
    extract_expr_effects(expr, ctx, out);
    if let Some(binding) = target {
        out.push(if ty.is_some_and(|t| ctx.is_pool_type(t)) {
            StmtIr::OpaquePool { binding }
        } else {
            StmtIr::Clobber { binding }
        });
    }
}

pub(super) fn extract_expr_effects(expr: Node<'_>, ctx: &GoCtx<'_>, out: &mut Vec<StmtIr>) {
    if expr.kind() == "call_expression" {
        return extract_call_expr(expr, None, ctx, out);
    }
    if expr.kind() == "func_literal" {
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
    ctx: &GoCtx<'_>,
    out: &mut Vec<StmtIr>,
) {
    let Some(func) = (expr.kind() == "call_expression")
        .then(|| expr.child_by_field_name("function"))
        .flatten()
    else {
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
    lower_arg_effects(expr, ctx, out);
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
            if let Some(binding) = target {
                out.push(StmtIr::Clobber { binding });
            }
            return;
        }
        if matches!(method.as_str(), "Acquire" | "Conn" | "Begin" | "BeginTx") {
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
        if matches!(
            method.as_str(),
            "Query"
                | "QueryRow"
                | "Exec"
                | "SendBatch"
                | "ExecContext"
                | "QueryContext"
                | "QueryRowContext"
        ) {
            out.push(StmtIr::PoolQuery {
                line,
                callee,
                pool: recv,
            });
            if let Some(binding) = target {
                out.push(StmtIr::Clobber { binding });
            }
            return;
        }
        if matches!(method.as_str(), "Release" | "Close" | "Commit" | "Rollback") {
            out.push(StmtIr::Release {
                handle: recv,
                pool: None,
                awaited: true,
            });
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
    }
    if let Some(binding) = target {
        out.push(StmtIr::Clobber { binding });
    }
}

fn lower_arg_effects(call: Node<'_>, ctx: &GoCtx<'_>, out: &mut Vec<StmtIr>) {
    let Some(args) = call.child_by_field_name("arguments") else {
        return;
    };
    let mut cur = args.walk();
    args.named_children(&mut cur)
        .filter(|arg| arg.kind() != "identifier")
        .for_each(|arg| extract_expr_effects(arg, ctx, out));
}

pub(super) fn selector_call(call: Node<'_>, ctx: &GoCtx<'_>) -> Option<(String, String)> {
    let func = call.child_by_field_name("function")?;
    if func.kind() != "selector_expression" {
        return None;
    }
    let operand = func.child_by_field_name("operand")?;
    let field = func.child_by_field_name("field")?;
    (operand.kind() == "identifier")
        .then(|| (ctx.text(operand).to_owned(), ctx.text(field).to_owned()))
}

fn call_arg_names(call: Node<'_>, ctx: &GoCtx<'_>) -> Vec<Option<String>> {
    let Some(args) = call.child_by_field_name("arguments") else {
        return Vec::new();
    };
    let mut cur = args.walk();
    args.named_children(&mut cur)
        .map(|arg| (arg.kind() == "identifier").then(|| ctx.text(arg).to_owned()))
        .collect()
}
