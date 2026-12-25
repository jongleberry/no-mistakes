//! A plain `=` that leaves only the latest chunk's leftovers in a variable.
//! Anything that might keep or surface the earlier ones counts as saving them.
use super::helpers::is_sys_exit;
use super::Uses;
use crate::python::retry::{name, subset};
use ruff_python_ast::{
    helpers::{any_over_expr, any_over_stmt},
    statement_visitor::{walk_stmt, StatementVisitor},
    Expr, Stmt,
};
use ruff_text_size::{Ranged, TextSize};
use std::cell::Cell;

impl Uses<'_> {
    // The next failing chunk replaces what this one stored.
    pub(super) fn overwrites(&self, stmt: &Stmt) -> bool {
        let is_val = |e: &Expr| name(e) == Some(self.pending) || subset(e, self.out, self.key);
        let is_outer = |id: &str| self.is_outer(id);
        self.outermost
            .is_some_and(|outer| overwrites(self.scope, outer, stmt, &is_val, &is_outer))
    }
}

fn overwrites(
    scope: &[Stmt],
    outermost: &Stmt,
    stmt: &Stmt,
    is_val: &dyn Fn(&Expr) -> bool,
    is_outer: &dyn Fn(&str) -> bool,
) -> bool {
    let Stmt::Assign(a) = stmt else { return false };
    let [Expr::Name(target)] = a.targets.as_slice() else {
        return false;
    };
    let id = target.id.as_str();
    let once = is_outer(id) && mentioned(outermost, id) == 1;
    leftovers(&a.value, is_val) && once && !leaves(outermost, a.range.end()) && {
        let mut tested = Tested { id, found: false };
        scope.iter().for_each(|s| tested.visit_stmt(s));
        !tested.found
    }
}

// `pending`, a field of it, or a copy.
fn leftovers(value: &Expr, is_val: &dyn Fn(&Expr) -> bool) -> bool {
    if is_val(value) {
        return true;
    }
    match value {
        Expr::Subscript(s) => leftovers(&s.value, is_val),
        Expr::Call(c) => {
            let only = match c.arguments.args.as_ref() {
                [v] => Some(v),
                _ => None,
            };
            match c.func.as_ref() {
                Expr::Name(f) if matches!(f.id.as_str(), "dict" | "list" | "tuple") => {
                    c.arguments.keywords.is_empty() && only.is_some_and(|v| leftovers(v, is_val))
                }
                Expr::Attribute(f) if name(&f.value) == Some("copy") => {
                    only.is_some_and(|v| leftovers(v, is_val))
                }
                Expr::Attribute(f) if f.attr.as_str() == "copy" => leftovers(&f.value, is_val),
                // `.get(key, [])` adds nothing to the field.
                Expr::Attribute(f) if f.attr.as_str() == "get" => {
                    leftovers(&f.value, is_val) && c.arguments.args.iter().skip(1).all(is_empty)
                }
                _ => false,
            }
        }
        _ => false,
    }
}

fn is_empty(value: &Expr) -> bool {
    matches!(value, Expr::List(l) if l.elts.is_empty())
        || matches!(value, Expr::Dict(d) if d.items.is_empty())
}

fn mentioned(stmt: &Stmt, id: &str) -> usize {
    let count = Cell::new(0);
    any_over_stmt(stmt, |e| {
        count.set(count.get() + usize::from(name(e) == Some(id)));
        false
    });
    count.get()
}

// Whether a condition anywhere in the scope reads `id`.
struct Tested<'a> {
    id: &'a str,
    found: bool,
}

impl<'a> StatementVisitor<'a> for Tested<'_> {
    fn visit_stmt(&mut self, stmt: &'a Stmt) {
        let id = self.id;
        let reads = |e: &Expr| any_over_expr(e, |x| name(x) == Some(id));
        self.found |= match stmt {
            Stmt::If(i) => {
                reads(&i.test)
                    || i.elif_else_clauses
                        .iter()
                        .filter_map(|c| c.test.as_ref())
                        .any(reads)
            }
            Stmt::While(w) => reads(&w.test),
            Stmt::Assert(a) => reads(&a.test),
            Stmt::Match(m) => reads(&m.subject),
            _ => false,
        } || any_over_stmt(stmt, |e| match e {
            Expr::Compare(_) | Expr::BoolOp(_) => reads(e),
            Expr::If(i) => reads(&i.test),
            _ => false,
        });
        walk_stmt(self, stmt);
    }
}

// Whether the loop can end after `from`, so the next chunk never overwrites.
fn leaves(outermost: &Stmt, from: TextSize) -> bool {
    struct Leaves(TextSize, bool);
    impl<'a> StatementVisitor<'a> for Leaves {
        fn visit_stmt(&mut self, stmt: &'a Stmt) {
            self.1 |= stmt.start() >= self.0
                && match stmt {
                    Stmt::Break(_) | Stmt::Return(_) | Stmt::Raise(_) | Stmt::Assert(_) => true,
                    Stmt::Expr(e) => is_sys_exit(&e.value),
                    _ => false,
                };
            walk_stmt(self, stmt);
        }
    }
    let mut found = Leaves(from, false);
    found.visit_stmt(outermost);
    found.1
}
