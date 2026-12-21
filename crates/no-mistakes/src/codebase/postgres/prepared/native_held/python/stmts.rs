//! Python statement lowering for held-client analysis.
use super::super::model::StmtIr;
use super::exprs::{attr_call, extract_expr, ident_name, unwrap_await};
use super::PyCtx;
use ruff_python_ast::{Expr, Stmt, WithItem};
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
                let mut arms = Vec::new();
                let mut cons = Vec::new();
                extract_stmts(&i.body, ctx, &mut cons);
                arms.push(cons);
                let mut exhaustive = false;
                for clause in &i.elif_else_clauses {
                    let mut arm = Vec::new();
                    extract_stmts(&clause.body, ctx, &mut arm);
                    arms.push(arm);
                    if clause.test.is_none() {
                        exhaustive = true;
                    }
                }
                out.push(StmtIr::Branch { arms, exhaustive });
            }
            Stmt::For(f) => {
                let mut body = Vec::new();
                extract_stmts(&f.body, ctx, &mut body);
                out.push(StmtIr::Loop { body });
            }
            Stmt::While(w) => {
                let mut body = Vec::new();
                extract_stmts(&w.body, ctx, &mut body);
                out.push(StmtIr::Loop { body });
            }
            Stmt::Try(t) => {
                let mut body = Vec::new();
                extract_stmts(&t.body, ctx, &mut body);
                if t.finalbody.is_empty() {
                    out.push(StmtIr::Block {
                        body,
                        runs_defers: false,
                    });
                } else {
                    let mut finally_body = Vec::new();
                    extract_stmts(&t.finalbody, ctx, &mut finally_body);
                    out.push(StmtIr::TryFinally { body, finally_body });
                }
            }
            Stmt::Return(_) | Stmt::Raise(_) => out.push(StmtIr::Return),
            _ => {}
        }
    }
}

fn extract_with(items: &[WithItem], body_stmts: &[Stmt], ctx: &PyCtx, out: &mut Vec<StmtIr>) {
    let mut body = Vec::new();
    extract_stmts(body_stmts, ctx, &mut body);
    for item in items.iter().rev() {
        let binding = item.optional_vars.as_deref().and_then(ident_name);
        if let Expr::Call(call) = unwrap_await(&item.context_expr) {
            if let Some((recv, method)) = attr_call(call) {
                if matches!(method.as_str(), "connection" | "acquire") {
                    let line = ctx.line(call.range().start().to_usize());
                    body = vec![StmtIr::ScopedAcquire {
                        line,
                        callee: format!("{recv}.{method}"),
                        pool: recv,
                        binding,
                        body,
                    }];
                    continue;
                }
            }
        }
        body = vec![StmtIr::Block {
            body,
            runs_defers: false,
        }];
    }
    out.extend(body);
}
