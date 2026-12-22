use super::Tail;
use crate::native_retry::{after, branches, Exit, Path};
use crate::python::{
    response::nonempty,
    retry::{name, subset},
    scope_flow::is_irrefutable_pattern,
};
use ruff_python_ast::{
    helpers::{any_over_expr, any_over_stmt},
    ExceptHandler, Expr, Stmt,
};

struct Uses<'a> {
    pending: &'a str,
    out: &'a str,
    key: &'a str,
    handlers: Vec<(Option<&'a Expr>, Path)>,
}

pub(super) fn finish(tails: &[Tail<'_>], pending: &str, out: &str, key: &str) -> Path {
    let mut uses = Uses {
        pending,
        out,
        key,
        handlers: Vec::new(),
    };
    let mut next = after(false, Exit::Success);
    for tail in tails {
        match tail {
            Tail::Body(body) => next = uses.block(body, next),
            Tail::Handlers(handlers) => uses.catch(handlers, next),
        }
    }
    next
}

impl<'a> Uses<'a> {
    fn block(&mut self, body: &'a [Stmt], mut next: Path) -> Path {
        for stmt in body.iter().rev() {
            next = self.step(stmt, next);
        }
        next
    }

    // A handler runs outside its own try. Evaluate it before installing it
    // so a re-raise can only reach an enclosing handler.
    fn catch(&mut self, handlers: &'a [ExceptHandler], next: Path) {
        let mut arms = Vec::new();
        for ExceptHandler::ExceptHandler(h) in handlers.iter().rev() {
            arms.push((h.type_.as_deref(), self.block(&h.body, next)));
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

    fn step(&mut self, stmt: &'a Stmt, next: Path) -> Path {
        let (out, pending) = (self.out, self.pending);
        let mentions = |e: &Expr| name(e).is_some_and(|id| id == out || id == pending);
        match stmt {
            Stmt::Raise(r) => self.raised(r.exc.as_deref().and_then(exception)),
            Stmt::Expr(e)
                if e.value
                    .as_call_expr()
                    .and_then(|c| c.func.as_attribute_expr())
                    .is_some_and(|a| {
                        a.attr.as_str() == "exit" && name(&a.value) == Some("sys")
                    }) =>
            {
                self.raised(Some("SystemExit"))
            }
            Stmt::Return(r)
                if r.value
                    .as_deref()
                    .is_some_and(|v| mentions(v) || subset(v, self.out, self.key)) =>
            {
                Path::Return
            }
            Stmt::With(w) => self.block(&w.body, next),
            Stmt::Try(t) => {
                let end = self.block(&t.finalbody, next);
                let normal = self.block(&t.orelse, end);
                let outer = self.handlers.len();
                self.catch(&t.handlers, end);
                let result = self.block(&t.body, normal);
                self.handlers.truncate(outer);
                result
            }
            Stmt::Match(m) => {
                if any_over_expr(&m.subject, mentions) {
                    return Path::Preserve;
                }
                let mut result = next;
                for case in m.cases.iter().rev() {
                    let arm = self.block(&case.body, next);
                    result = if case.guard.is_none() && is_irrefutable_pattern(&case.pattern) {
                        arm
                    } else {
                        branches(arm, result)
                    };
                }
                result
            }
            Stmt::If(i)
                if name(&i.test) == Some(self.pending) || nonempty(i, self.out, self.key) =>
            {
                self.block(&i.body, next)
            }
            Stmt::If(i) if !any_over_expr(&i.test, mentions) => {
                let mut other = next;
                for c in i.elif_else_clauses.iter().rev() {
                    other = match c.test.as_ref() {
                        None => self.block(&c.body, next),
                        Some(t) if any_over_expr(t, mentions) => Path::Preserve,
                        Some(_) => branches(self.block(&c.body, next), other),
                    };
                }
                branches(self.block(&i.body, next), other)
            }
            _ => after(
                any_over_stmt(stmt, mentions),
                if matches!(stmt, Stmt::Return(_)) {
                    Exit::Success
                } else {
                    Exit::Next(next)
                },
            ),
        }
    }
}

fn exception(expr: &Expr) -> Option<&str> {
    match expr {
        Expr::Call(c) => exception(&c.func),
        Expr::Attribute(a) => Some(a.attr.as_str()),
        _ => name(expr),
    }
}

fn catches(ty: &Expr, kind: Option<&str>) -> bool {
    if let Expr::Tuple(t) = ty {
        return t.elts.iter().any(|v| catches(v, kind));
    }
    match exception(ty) {
        Some("BaseException") => true,
        Some("Exception") => !matches!(
            kind,
            Some("SystemExit" | "KeyboardInterrupt" | "GeneratorExit")
        ),
        Some(id) => Some(id) == kind,
        None => false,
    }
}
