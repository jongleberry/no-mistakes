mod helpers;
use super::Tail;
use crate::native_retry::{after, branches, Exit, Path};
use crate::python::{
    response::nonempty,
    retry::{name, subset},
    scope_flow::is_irrefutable_pattern,
};
use helpers::{catches, empty, exception, replaces, Targets};
use ruff_python_ast::{
    helpers::{any_over_expr, any_over_stmt},
    ExceptHandler, Expr, Stmt, StmtIf,
};

struct Uses<'a> {
    pending: &'a str,
    out: &'a str,
    key: &'a str,
    handlers: Vec<(Option<&'a Expr>, Path)>,
    outer: Option<&'a [&'a str]>,
}

pub(super) fn finish(tails: &[Tail<'_>], start: u32, pending: &str, out: &str, key: &str) -> Path {
    let mut uses = Uses {
        pending,
        out,
        key,
        handlers: Vec::new(),
        outer: None,
    };
    let mut t = Targets {
        next: after(false, Exit::Success),
        broken: Path::Preserve,
        continued: Path::Preserve,
    };
    for tail in tails {
        match tail {
            Tail::Body(body) => t.next = uses.block(body, t),
            Tail::Finally(body) => t = uses.finally(body, t),
            Tail::Handlers(handlers) => uses.catch(handlers, t),
            Tail::Loop {
                target,
                body,
                outer_bindings,
            } => {
                let after_loop = t.next;
                t.broken = after_loop;
                t.continued = if replaces(*target, body, start, pending) {
                    after(false, Exit::Success)
                } else {
                    after_loop
                };
                t.next = t.continued;
                uses.outer = Some(outer_bindings);
            }
        }
    }
    t.next
}

impl<'a> Uses<'a> {
    fn finally(&mut self, body: &'a [Stmt], t: Targets) -> Targets {
        let mut run = |next| self.block(body, Targets { next, ..t });
        Targets {
            next: run(t.next),
            broken: run(t.broken),
            continued: run(t.continued),
        }
    }

    fn block(&mut self, body: &'a [Stmt], mut t: Targets) -> Path {
        for stmt in body.iter().rev() {
            t.next = self.step(stmt, t);
        }
        t.next
    }

    // A handler runs outside its own try. Evaluate it before installing it
    // so a re-raise can only reach an enclosing handler.
    fn catch(&mut self, handlers: &'a [ExceptHandler], t: Targets) {
        let mut arms = Vec::new();
        for ExceptHandler::ExceptHandler(h) in handlers.iter().rev() {
            arms.push((h.type_.as_deref(), self.block(&h.body, t)));
        }
        self.handlers.extend(arms);
    }

    fn raised(&self, kind: Option<&str>) -> Path {
        for (ty, path) in self.handlers.iter().rev() {
            if ty.is_none_or(|e| catches(e, kind)) {
                return *path;
            }
        }
        after(false, Exit::Failure)
    }

    fn collects(&self, stmt: &Stmt) -> bool {
        let mentions = |e: &Expr| name(e).is_some_and(|id| id == self.out || id == self.pending);
        let is_outer = |id: &str| {
            id != self.pending
                && id != self.out
                && self.outer.is_some_and(|bindings| bindings.contains(&id))
        };
        helpers::collects(stmt, &mentions, &is_outer)
    }

    fn step(&mut self, stmt: &'a Stmt, t: Targets) -> Path {
        let (out, pending) = (self.out, self.pending);
        let mentions = |e: &Expr| name(e).is_some_and(|id| id == out || id == pending);
        match stmt {
            Stmt::Break(_) => t.broken,
            Stmt::Continue(_) => t.continued,
            Stmt::Raise(r) => self.raised(r.exc.as_deref().and_then(exception)),
            Stmt::Expr(e) if helpers::is_sys_exit(&e.value) => self.raised(Some("SystemExit")),
            Stmt::Return(r)
                if r.value
                    .as_deref()
                    .is_some_and(|v| mentions(v) || subset(v, self.out, self.key)) =>
            {
                Path::Return
            }
            Stmt::With(w) => self.block(&w.body, t),
            Stmt::Try(tr) => self.try_stmt(tr, t),
            Stmt::Match(m) => self.match_stmt(m, t, mentions),
            Stmt::If(i)
                if name(&i.test) == Some(self.pending) || nonempty(i, self.out, self.key) =>
            {
                self.block(&i.body, t)
            }
            Stmt::If(i) if empty(i, pending, out, self.key) => self.elif_else(i, t, mentions),
            Stmt::If(i) if !any_over_expr(&i.test, mentions) => {
                let other = self.elif_else(i, t, mentions);
                branches(self.block(&i.body, t), other)
            }
            _ if self.collects(stmt) => Path::Checked,
            _ => after(
                any_over_stmt(stmt, mentions),
                if matches!(stmt, Stmt::Return(_)) {
                    Exit::Success
                } else {
                    Exit::Next(t.next)
                },
            ),
        }
    }

    fn try_stmt(&mut self, tr: &'a ruff_python_ast::StmtTry, t: Targets) -> Path {
        let end = if tr.finalbody.is_empty() {
            t
        } else {
            self.finally(&tr.finalbody, t)
        };
        let normal = Targets {
            next: self.block(&tr.orelse, end),
            ..end
        };
        let outer = self.handlers.len();
        self.catch(&tr.handlers, end);
        let result = self.block(&tr.body, normal);
        self.handlers.truncate(outer);
        result
    }

    fn match_stmt(
        &mut self,
        m: &'a ruff_python_ast::StmtMatch,
        t: Targets,
        mentions: impl Fn(&Expr) -> bool,
    ) -> Path {
        if any_over_expr(&m.subject, mentions) {
            return Path::Preserve;
        }
        let mut result = t.next;
        for case in m.cases.iter().rev() {
            let arm = self.block(&case.body, t);
            result = if case.guard.is_none() && is_irrefutable_pattern(&case.pattern) {
                arm
            } else {
                branches(arm, result)
            };
        }
        result
    }

    fn elif_else(&mut self, i: &'a StmtIf, t: Targets, mentions: impl Fn(&Expr) -> bool) -> Path {
        let mut other = t.next;
        for c in i.elif_else_clauses.iter().rev() {
            other = match c.test.as_ref() {
                None => self.block(&c.body, t),
                Some(test) if any_over_expr(test, &mentions) => Path::Preserve,
                Some(_) => branches(self.block(&c.body, t), other),
            };
        }
        other
    }
}
