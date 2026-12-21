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
    if let Some(binding) = target {
        let stmt = if ty.is_some_and(|t| ctx.is_pool_type(t)) {
            StmtIr::OpaquePool { binding }
        } else {
            StmtIr::Clobber { binding }
        };
        out.push(stmt);
    }
}

pub(super) fn extract_call_expr(
    expr: Node<'_>,
    target: Option<String>,
    ctx: &GoCtx<'_>,
    out: &mut Vec<StmtIr>,
) {
    if expr.kind() != "call_expression" {
        return;
    }
    let Some(func) = expr.child_by_field_name("function") else {
        return;
    };
    if func.kind() == "func_literal" {
        if let Some(body) = func.child_by_field_name("body") {
            out.push(StmtIr::Block {
                body: extract_block(body, ctx),
                runs_defers: true,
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
            });
            return;
        }
        if matches!(method.as_str(), "Query" | "QueryRow" | "Exec" | "SendBatch") {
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
        if matches!(method.as_str(), "Release" | "Close") {
            out.push(StmtIr::Release {
                handle: recv,
                pool: None,
            });
            return;
        }
        out.push(StmtIr::Call(CallIr {
            line,
            callee,
            local_name: None,
            external_modules: Vec::new(),
            arg_names,
        }));
    } else if func.kind() == "identifier" {
        let name = ctx.text(func).to_owned();
        out.push(StmtIr::Call(CallIr {
            line,
            callee: name.clone(),
            local_name: Some(name),
            external_modules: Vec::new(),
            arg_names,
        }));
    }
    if let Some(binding) = target {
        out.push(StmtIr::Clobber { binding });
    }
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
