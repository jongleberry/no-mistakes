//! A plain `=` to an outer variable inside the chunk loop. The next failing
//! chunk repeats it, so it saves the leftovers only when the path leaves the
//! loop, or the variable's earlier value is carried forward.
use super::flow::{flow, holds};
use super::Scan;
use crate::carriers::Carry;
use crate::native_retry::Path;
use crate::python::retry::{name, name as python_name};
use ruff_python_ast::{
    helpers::{any_over_expr, any_over_stmt},
    Expr, Stmt,
};
use ruff_text_size::Ranged;

pub(super) struct Probe<'a> {
    pub(super) at: &'a Stmt,
    pub(super) name: &'a str,
    pub(super) outer: &'a [Stmt],
    pub(super) fed: Carry,
    pub(super) read_before: bool,
    // Whether the slot still stands for the leftovers after the loop.
    pub(super) after: bool,
}

impl Probe<'_> {
    pub(super) fn fed_after(&self) -> bool {
        self.fed == Carry::Yes
    }
}

impl<'a> Scan<'_, 'a> {
    // `Discard` means some route reaches the next chunk without keeping them.
    pub(super) fn overwritten(
        &self,
        outer: &'a [Stmt],
        at: &'a Stmt,
        name: &'a str,
        value: &'a Expr,
    ) -> Path {
        if let Some(path) = only_when_empty(outer, at, name) {
            return path;
        }
        if holds(outer, self.start, at.start().to_u32(), name, value) {
            return Path::Checked;
        }
        let fed = flow(outer, self.start, name).of(self.pending);
        let read_before = outer
            .iter()
            .take_while(|s| s.start().to_u32() <= self.start)
            .any(|s| reads_before(s, self.start, name));
        let probe = Probe {
            at,
            name,
            outer,
            fed,
            read_before,
            after: fed == Carry::Yes || self.guarded(outer, at),
        };
        match self.walk(Some(&probe)).1 {
            Some(Path::Return) => Path::Checked,
            seen => seen.unwrap_or(Path::Preserve),
        }
    }

    // Written only while chunks have leftovers, so a later success keeps it.
    fn guarded(&self, outer: &[Stmt], at: &Stmt) -> bool {
        let tests = |e: &Expr| {
            any_over_expr(e, |x| {
                name(x).is_some_and(|id| id == self.pending || id == self.out)
            })
        };
        let mut body = outer;
        while let Some(stmt) = body.iter().find(|s| s.range().contains_range(at.range())) {
            let earlier = body
                .iter()
                .take_while(|s| s.end() <= stmt.start())
                .filter(|s| s.start().to_u32() > self.start);
            for s in earlier {
                if let Stmt::If(i) = s {
                    let leaves = matches!(
                        i.body.last(),
                        Some(Stmt::Break(_) | Stmt::Continue(_) | Stmt::Return(_) | Stmt::Raise(_))
                    );
                    if leaves && tests(&i.test) {
                        return true;
                    }
                }
            }
            let Stmt::If(i) = stmt else { break };
            if tests(&i.test) {
                return true;
            }
            body = arm(i, at);
        }
        false
    }
}

fn arm<'a>(i: &'a ruff_python_ast::StmtIf, at: &Stmt) -> &'a [Stmt] {
    std::iter::once(&i.body)
        .chain(i.elif_else_clauses.iter().map(|c| &c.body))
        .find(|b| b.iter().any(|s| s.range().contains_range(at.range())))
        .map_or(&[], |b| &b[..])
}

fn reads_before(stmt: &Stmt, start: u32, name: &str) -> bool {
    let found = std::cell::Cell::new(false);
    any_over_stmt(stmt, |e| {
        if e.start().to_u32() <= start
            && e.as_name_expr()
                .is_some_and(|n| n.ctx.is_load() && n.id.as_str() == name)
        {
            found.set(true);
        }
        false
    });
    found.get()
}

// `if last is None: last = pending` keeps the first chunk, not every one.
fn only_when_empty(body: &[Stmt], at: &Stmt, name: &str) -> Option<Path> {
    let stmt = body.iter().find(|s| s.range().contains_range(at.range()))?;
    let Stmt::If(i) = stmt else { return None };
    if any_over_expr(&i.test, |e| python_name(e) == Some(name)) {
        return Some(if i.elif_else_clauses.is_empty() {
            Path::Preserve
        } else {
            Path::Checked
        });
    }
    only_when_empty(arm(i, at), at, name)
}
