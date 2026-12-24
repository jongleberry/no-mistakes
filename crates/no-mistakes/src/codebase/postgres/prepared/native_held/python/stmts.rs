//! Python statement lowering for held-client analysis.
use super::super::model::{push_binding_fallback, BindingKind, StmtIr};
use super::super::null_check::push_branch;
use super::super::try_body::lower_try_body;
use super::conditional::{catches_everything, null_check, takes_cancellation};
use super::exprs::{extract_expr, recv_name};
use super::with_stmt::extract_with;
use super::PyCtx;
use ruff_python_ast::{ExceptHandler, Expr, Pattern, Stmt};

pub(super) fn extract_stmts(stmts: &[Stmt], ctx: &PyCtx, out: &mut Vec<StmtIr>) {
    for stmt in stmts {
        extract_stmt(stmt, ctx, out);
    }
}

fn extract_stmt(stmt: &Stmt, ctx: &PyCtx, out: &mut Vec<StmtIr>) {
    let u = BindingKind::Unknown;
    match stmt {
        Stmt::Assign(a) => {
            let mut targets = a.targets.iter().filter_map(|t| recv_name(t, ctx));
            let first = targets.next();
            extract_expr(&a.value, first.clone(), u, ctx, out);
            out.extend(
                targets
                    .zip(first.iter().cycle())
                    .map(|(binding, source)| StmtIr::Copy {
                        binding,
                        source: source.clone(),
                    }),
            );
        }
        Stmt::AnnAssign(a) => extract_ann_assign(a, ctx, out),
        Stmt::AugAssign(a) => {
            extract_expr(&a.target, None, u, ctx, out);
            extract_expr(&a.value, None, u, ctx, out);
        }
        Stmt::Assert(a) => extract_assert(a, ctx, out),
        Stmt::Delete(d) => d
            .targets
            .iter()
            .for_each(|t| extract_expr(t, None, u, ctx, out)),
        Stmt::Expr(e) => extract_expr(&e.value, None, u, ctx, out),
        Stmt::With(w) => extract_with(&w.items, &w.body, ctx, out),
        Stmt::If(i) => extract_if(i, ctx, out),
        Stmt::Match(m) => extract_match(m, ctx, out),
        Stmt::For(f) => extract_for(f, ctx, out),
        Stmt::While(w) => extract_while(w, ctx, out),
        Stmt::Try(t) => extract_try(t, ctx, out),
        Stmt::Return(r) => extract_exit(r.value.as_deref(), StmtIr::Return, ctx, out),
        Stmt::Raise(r) => extract_exit(r.exc.as_deref(), StmtIr::Throw, ctx, out),
        Stmt::Pass(_)
        | Stmt::Break(_)
        | Stmt::Continue(_)
        | Stmt::Global(_)
        | Stmt::Nonlocal(_)
        | Stmt::Import(_)
        | Stmt::ImportFrom(_)
        | Stmt::TypeAlias(_)
        | Stmt::FunctionDef(_)
        | Stmt::ClassDef(_)
        | Stmt::IpyEscapeCommand(_) => {}
    }
}

fn extract_ann_assign(a: &ruff_python_ast::StmtAnnAssign, ctx: &PyCtx, out: &mut Vec<StmtIr>) {
    let target = recv_name(&a.target, ctx);
    let kind = ctx.classify_annotation(&a.annotation);
    if let Some(val) = &a.value {
        extract_expr(val, target, kind, ctx, out);
    } else {
        push_binding_fallback(target, kind, out);
    }
}

fn extract_assert(a: &ruff_python_ast::StmtAssert, ctx: &PyCtx, out: &mut Vec<StmtIr>) {
    extract_expr(&a.test, None, BindingKind::Unknown, ctx, out);
    if let Some(msg) = &a.msg {
        let mut arm = Vec::new();
        extract_expr(msg, None, BindingKind::Unknown, ctx, &mut arm);
        out.push(StmtIr::Branch {
            arms: vec![arm],
            exhaustive: false,
        });
    }
}

fn extract_exit(expr: Option<&Expr>, exit: StmtIr, ctx: &PyCtx, out: &mut Vec<StmtIr>) {
    if let Some(e) = expr {
        extract_expr(e, None, BindingKind::Unknown, ctx, out);
    }
    out.push(exit);
}

fn extract_if(i: &ruff_python_ast::StmtIf, ctx: &PyCtx, out: &mut Vec<StmtIr>) {
    let u = BindingKind::Unknown;
    extract_expr(&i.test, None, u, ctx, out);
    let mut arms = Vec::new();
    let mut cons = Vec::new();
    extract_stmts(&i.body, ctx, &mut cons);
    arms.push(cons);
    let mut exhaustive = false;
    for clause in &i.elif_else_clauses {
        let mut arm = Vec::new();
        if let Some(test) = &clause.test {
            extract_expr(test, None, u, ctx, &mut arm);
        } else {
            exhaustive = true;
        }
        extract_stmts(&clause.body, ctx, &mut arm);
        arms.push(arm);
    }
    push_branch(null_check(&i.test, ctx), arms, exhaustive, out);
}

fn extract_match(m: &ruff_python_ast::StmtMatch, ctx: &PyCtx, out: &mut Vec<StmtIr>) {
    let u = BindingKind::Unknown;
    extract_expr(&m.subject, None, u, ctx, out);
    let mut arms = Vec::new();
    let mut exhaustive = false;
    for case in &m.cases {
        let mut arm = Vec::new();
        if let Some(guard) = &case.guard {
            extract_expr(guard, None, u, ctx, &mut arm);
        } else if matches!(&case.pattern, Pattern::MatchAs(p) if p.pattern.is_none()) {
            exhaustive = true;
        }
        extract_stmts(&case.body, ctx, &mut arm);
        arms.push(arm);
    }
    out.push(StmtIr::Branch { arms, exhaustive });
}

fn extract_for(f: &ruff_python_ast::StmtFor, ctx: &PyCtx, out: &mut Vec<StmtIr>) {
    extract_expr(&f.iter, None, BindingKind::Unknown, ctx, out);
    let mut body = Vec::new();
    extract_stmts(&f.body, ctx, &mut body);
    out.push(StmtIr::Loop { body });
    extract_loop_else(&f.orelse, ctx, out);
}

fn extract_while(w: &ruff_python_ast::StmtWhile, ctx: &PyCtx, out: &mut Vec<StmtIr>) {
    let mut cond_stmts = Vec::new();
    extract_expr(&w.test, None, BindingKind::Unknown, ctx, &mut cond_stmts);
    out.extend(cond_stmts.clone());
    let mut body = cond_stmts;
    extract_stmts(&w.body, ctx, &mut body);
    out.push(StmtIr::Loop { body });
    extract_loop_else(&w.orelse, ctx, out);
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

fn cannot_throw(stmt: &&Stmt) -> bool {
    matches!(stmt, Stmt::Return(r) if r.value.as_deref().is_none_or(Expr::is_name_expr))
}

fn extract_try(t: &ruff_python_ast::StmtTry, ctx: &PyCtx, out: &mut Vec<StmtIr>) {
    let (body, end_can_throw) = lower_try_body(&t.body, cannot_throw, |stmt, body| {
        extract_stmt(stmt, ctx, body);
    });
    let mut handlers = Vec::new();
    let mut catches_all = false;
    let mut cancel_handlers = Vec::new();
    for handler in &t.handlers {
        let ExceptHandler::ExceptHandler(h) = handler;
        let mut hbody = Vec::new();
        extract_stmts(&h.body, ctx, &mut hbody);
        if takes_cancellation(h.type_.as_deref()) {
            cancel_handlers.push(handlers.len());
        }
        handlers.push(hbody);
        catches_all |= catches_everything(h.type_.as_deref());
    }
    let mut else_body = Vec::new();
    extract_stmts(&t.orelse, ctx, &mut else_body);
    let mut finally_body = Vec::new();
    extract_stmts(&t.finalbody, ctx, &mut finally_body);
    out.push(StmtIr::Try {
        body,
        handlers,
        catches_all,
        cancel_handlers,
        end_can_throw,
        else_body,
        finally_body,
    });
}
