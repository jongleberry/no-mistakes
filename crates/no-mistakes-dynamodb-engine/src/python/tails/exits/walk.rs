use super::collect::{self, Store};
use super::helpers::{catches, empty, exception, is_sys_exit, Targets};
use super::slot::Probe;
use super::Scan;
use crate::native_retry::{after, branches, Exit, Path};
use crate::python::{
    response::nonempty,
    retry::{name, subset},
};
use ruff_python_ast::{
    helpers::{any_over_expr, any_over_stmt},
    CmpOp, ExceptHandler, Expr, Stmt, StmtIf,
};

pub(super) struct Uses<'s, 'a, 'p> {
    pub(super) scan: Scan<'s, 'a>,
    // The names that hold the leftovers here; empty never matches.
    pub(super) pending: &'a str,
    pub(super) out: &'a str,
    slot: Option<&'a str>,
    probe: Option<&'p Probe<'a>>,
    // Set once a probe is inside the loop that overwrites its slot.
    left: bool,
    pub(super) seen: Option<Path>,
    pub(super) handlers: Vec<(Option<&'a Expr>, Path)>,
    pub(super) outer: Option<(&'a [Stmt], &'s [&'a str])>,
}

impl<'s, 'a: 's, 'p> Uses<'s, 'a, 'p> {
    pub(super) fn new(scan: Scan<'s, 'a>, probe: Option<&'p Probe<'a>>) -> Self {
        let (pending, out) = match probe {
            Some(p) if !p.fed_after() => ("", ""),
            _ => (scan.pending, scan.out),
        };
        Self {
            scan,
            pending,
            out,
            slot: probe.and_then(|p| p.after.then_some(p.name)),
            probe,
            left: false,
            seen: None,
            handlers: Vec::new(),
            outer: None,
        }
    }

    pub(super) fn enter(&mut self, probe: &Probe<'a>) {
        (self.pending, self.out) = (self.scan.pending, self.scan.out);
        self.slot = Some(probe.name);
        self.left = true;
    }

    pub(super) fn holds(&self, e: &Expr) -> bool {
        name(e).is_some_and(|id| id == self.out || id == self.pending || Some(id) == self.slot)
    }

    pub(super) fn finally(&mut self, body: &'a [Stmt], t: Targets) -> Targets {
        let mut run = |next| self.block(body, Targets { next, ..t });
        Targets {
            next: run(t.next),
            broken: run(t.broken),
            continued: run(t.continued),
        }
    }

    pub(super) fn block(&mut self, body: &'a [Stmt], mut t: Targets) -> Path {
        for stmt in body.iter().rev() {
            t.next = self.step(stmt, t);
        }
        t.next
    }

    // A handler runs outside its own try. Evaluate it before installing it
    // so a re-raise can only reach an enclosing handler.
    pub(super) fn catch(&mut self, handlers: &'a [ExceptHandler], t: Targets) {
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

    fn store(&mut self, stmt: &'a Stmt, t: Targets) -> Option<Path> {
        if self.probe.is_some_and(|p| std::ptr::eq(p.at, stmt)) {
            self.seen = Some(self.seen.map_or(t.next, |seen| branches(seen, t.next)));
            return Some(t.next);
        }
        let (body, bindings) = self.outer?;
        let (pending, out, slot) = (self.pending, self.out, self.slot);
        let is_outer =
            |id: &str| id != pending && id != out && Some(id) != slot && bindings.contains(&id);
        match collect::collects(
            stmt,
            [pending, slot.unwrap_or("")],
            out,
            self.scan.key,
            &is_outer,
        ) {
            Store::No => None,
            Store::Adds => Some(Path::Checked),
            // Another slot is overwritten the same way, so it saves nothing here.
            Store::Over(..) if self.probe.is_some() => Some(t.next),
            Store::Over(target, value) => {
                Some(match self.scan.overwritten(body, stmt, target, value) {
                    Path::Discard => t.next,
                    path => path,
                })
            }
        }
    }

    // A parked slot is also tested against None.
    fn tests_slot(&self, test: &Expr, op: CmpOp) -> bool {
        let Some(slot) = self.slot else {
            return false;
        };
        let is = |e: &Expr| name(e) == Some(slot);
        match test {
            Expr::Compare(c) => {
                c.ops.first() == Some(&op)
                    && matches!(&*c.operands, [l, r] if is(l) && r.is_none_literal_expr())
            }
            _ => op == CmpOp::IsNot && is(test),
        }
    }

    pub(super) fn step(&mut self, stmt: &'a Stmt, t: Targets) -> Path {
        match stmt {
            Stmt::Break(_) => t.broken,
            Stmt::Continue(_) => t.continued,
            Stmt::Raise(r) => self.raised(r.exc.as_deref().and_then(exception)),
            Stmt::Expr(e) if is_sys_exit(&e.value) => self.raised(Some("SystemExit")),
            // Leaving the loop keeps the slot.
            Stmt::Return(_) if self.left => Path::Checked,
            Stmt::Return(r)
                if r.value
                    .as_deref()
                    .is_some_and(|v| self.holds(v) || subset(v, self.out, self.scan.key)) =>
            {
                Path::Return
            }
            Stmt::With(w) => self.block(&w.body, t),
            Stmt::Try(tr) => self.try_stmt(tr, t),
            Stmt::Match(m) => self.match_stmt(m, t),
            Stmt::If(i) => self.branch(stmt, i, t),
            _ => self.other(stmt, t),
        }
    }

    fn branch(&mut self, stmt: &'a Stmt, i: &'a StmtIf, t: Targets) -> Path {
        let (out, pending, key) = (self.out, self.pending, self.scan.key);
        if name(&i.test) == Some(pending)
            || nonempty(i, out, key)
            || self.tests_slot(&i.test, CmpOp::IsNot)
        {
            return self.block(&i.body, t);
        }
        if empty(i, pending, out, key) || self.tests_slot(&i.test, CmpOp::Is) {
            return self.elif_else(i, t);
        }
        if any_over_expr(&i.test, |e| self.holds(e)) {
            return self.other(stmt, t);
        }
        let other = self.elif_else(i, t);
        branches(self.block(&i.body, t), other)
    }

    pub(super) fn other(&mut self, stmt: &'a Stmt, t: Targets) -> Path {
        if let Some(path) = self.store(stmt, t) {
            return path;
        }
        after(
            any_over_stmt(stmt, |e| self.holds(e)),
            if matches!(stmt, Stmt::Return(_)) {
                Exit::Success
            } else {
                Exit::Next(t.next)
            },
        )
    }
}
