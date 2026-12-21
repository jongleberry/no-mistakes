//! Python statement lowering for held-client analysis.
use super::super::model::StmtIr;
use super::exprs::{attr_call, extract_expr, ident_name, unwrap_await};
use super::PyCtx;
use ruff_python_ast::{ExceptHandler, Expr, Stmt, WithItem};
use ruff_text_size::Ranged;

pub(super) fn extract_stmts(stmts: &[Stmt], ctx: &PyCtx, out: &mut Vec<StmtIr>) {
    for stmt in stmts {
        match stmt {
            Stmt::Assign(a) => {
                let target = a.targets.first().and_then(ident_name);
                extract_expr(&a.value, target, false, ctx, out);
            }
            Stmt::AnnAssign(a) => {
                let target = ident_name(&a.target);
                let is_pool = ctx.is_pool_annotation(&a.annotation);
                if let Some(val) = &a.value {
                    extract_expr(val, target, is_pool, ctx, out);
                }
            }
            Stmt::Expr(e) => extract_expr(&e.value, None, false, ctx, out),
            Stmt::With(w) => extract_with(&w.items, &w.body, ctx, out),
            Stmt::If(i) => {
                extract_expr(&i.test, None, false, ctx, out);
                let mut arms = Vec::new();
                let mut cons = Vec::new();
                extract_stmts(&i.body, ctx, &mut cons);
                arms.push(cons);
                let mut exhaustive = false;
                for clause in &i.elif_else_clauses {
                    let mut arm = Vec::new();
                    if let Some(test) = &clause.test {
                        extract_expr(test, None, false, ctx, &mut arm);
                    } else {
                        exhaustive = true;
                    }
                    extract_stmts(&clause.body, ctx, &mut arm);
                    arms.push(arm);
                }
                out.push(StmtIr::Branch { arms, exhaustive });
            }
            Stmt::For(f) => {
                extract_expr(&f.iter, None, false, ctx, out);
                let mut body = Vec::new();
                extract_stmts(&f.body, ctx, &mut body);
                out.push(StmtIr::Loop { body });
                extract_loop_else(&f.orelse, ctx, out);
            }
            Stmt::While(w) => {
                let mut cond_stmts = Vec::new();
                extract_expr(&w.test, None, false, ctx, &mut cond_stmts);
                out.extend(cond_stmts.clone());
                let mut body = cond_stmts;
                extract_stmts(&w.body, ctx, &mut body);
                out.push(StmtIr::Loop { body });
                extract_loop_else(&w.orelse, ctx, out);
            }
            Stmt::Try(t) => extract_try(t, ctx, out),
            Stmt::Return(r) => {
                if let Some(val) = &r.value {
                    extract_expr(val, None, false, ctx, out);
                }
                out.push(StmtIr::Return);
            }
            Stmt::Raise(r) => {
                if let Some(exc) = &r.exc {
                    extract_expr(exc, None, false, ctx, out);
                }
                out.push(StmtIr::Return);
            }
            _ => {}
        }
    }
}

fn extract_loop_else(orelse: &[Stmt], ctx: &PyCtx, out: &mut Vec<StmtIr>) {
    if orelse.is_empty() {
        return;
    }
    let mut arm = Vec::new();
    extract_stmts(orelse, ctx, &mut arm);
    out.push(StmtIr::Branch {
        arms: vec![arm],
        exhaustive: false,
    });
}

fn extract_try(t: &ruff_python_ast::StmtTry, ctx: &PyCtx, out: &mut Vec<StmtIr>) {
    let mut body = Vec::new();
    extract_stmts(&t.body, ctx, &mut body);
    let mut handlers = Vec::new();
    for handler in &t.handlers {
        let ExceptHandler::ExceptHandler(h) = handler;
        let mut hbody = Vec::new();
        extract_stmts(&h.body, ctx, &mut hbody);
        handlers.push(hbody);
    }
    let mut else_body = Vec::new();
    extract_stmts(&t.orelse, ctx, &mut else_body);
    let mut finally_body = Vec::new();
    extract_stmts(&t.finalbody, ctx, &mut finally_body);
    if handlers.is_empty() && else_body.is_empty() && finally_body.is_empty() {
        out.push(StmtIr::Block {
            body,
            runs_defers: false,
            propagates_return: true,
        });
    } else {
        out.push(StmtIr::Try {
            body,
            handlers,
            else_body,
            finally_body,
        });
    }
}

fn extract_with(items: &[WithItem], body_stmts: &[Stmt], ctx: &PyCtx, out: &mut Vec<StmtIr>) {
    let mut body = Vec::new();
    extract_stmts(body_stmts, ctx, &mut body);
    for item in items.iter().rev() {
        let binding = item.optional_vars.as_deref().and_then(ident_name);
        if let Expr::Call(call) = unwrap_await(&item.context_expr) {
            if let Some((recv, method)) = attr_call(call, ctx) {
                if matches!(method.as_str(), "connection" | "acquire") {
                    let line = ctx.line(call.range().start().to_usize());
                    body = vec![StmtIr::ScopedAcquire {
                        line,
                        callee: format!("{recv}.{method}"),
                        pool: recv,
                        binding,
                        body,
                        propagates_return: true,
                    }];
                    continue;
                }
            }
        }
        body = vec![StmtIr::Block {
            body,
            runs_defers: false,
            propagates_return: true,
        }];
    }
    out.extend(body);
}
