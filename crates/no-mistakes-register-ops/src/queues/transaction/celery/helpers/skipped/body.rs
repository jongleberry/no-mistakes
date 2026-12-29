//! Count loads even in nested scopes as possible cursor reads. For an unread
//! local generator, scan only the initial iterable if it is more than a name.
//! Track standalone `list(name)` separately as a copy unless `list` is bound locally.
use super::Writes;
use ruff_python_ast::visitor::{self, Visitor};
use ruff_python_ast::{Expr, ExprContext, Stmt, StmtFunctionDef};
use std::collections::BTreeSet;

#[derive(Default)]
struct Uses {
    exposed: BTreeSet<String>,
    shared: BTreeSet<String>,
    globals: BTreeSet<String>,
    dynamic: bool,
}

impl<'ast> Visitor<'ast> for Uses {
    fn visit_stmt(&mut self, stmt: &'ast Stmt) {
        match stmt {
            Stmt::Nonlocal(n) => self.shared.extend(n.names.iter().map(ToString::to_string)),
            Stmt::Global(n) => self.globals.extend(n.names.iter().map(ToString::to_string)),
            Stmt::AugAssign(n) => {
                // Ruff marks the target Store even though the operation reads it.
                if let Expr::Name(name) = n.target.as_ref() {
                    self.exposed.insert(name.id.to_string());
                }
            }
            _ => {}
        }
        visitor::walk_stmt(self, stmt);
    }

    fn visit_expr(&mut self, expr: &'ast Expr) {
        if let Expr::Name(n) = expr {
            if n.ctx == ExprContext::Load {
                self.exposed.insert(n.id.to_string());
                self.dynamic |= matches!(n.id.as_str(), "locals" | "vars" | "exec" | "eval");
            }
        }
        visitor::walk_expr(self, expr);
    }
}

impl Uses {
    // Only a direct assignment in the skipped function itself can prove
    // privacy. Never transfer that proof to a child of the assigned value.
    fn construction<'a>(&self, stmt: &'a Stmt) -> Option<&'a Expr> {
        let Stmt::Assign(a) = stmt else { return None };
        let [Expr::Name(n)] = a.targets.as_slice() else {
            return None;
        };
        let Expr::Generator(g) = a.value.as_ref() else {
            return None;
        };
        if self.dynamic
            || self.exposed.contains(n.id.as_str())
            || self.shared.contains(n.id.as_str())
            || self.globals.contains(n.id.as_str())
        {
            return None;
        }
        Some(&g.generators.first()?.iter)
    }
}

fn copied_name(stmt: &Stmt) -> Option<&str> {
    let Stmt::Expr(e) = stmt else { return None };
    let Expr::Call(c) = e.value.as_ref() else {
        return None;
    };
    let Expr::Name(func) = c.func.as_ref() else {
        return None;
    };
    let [Expr::Name(arg)] = c.arguments.args.as_ref() else {
        return None;
    };
    (func.id.as_str() == "list" && c.arguments.keywords.is_empty()).then_some(arg.id.as_str())
}

impl Writes {
    pub(super) fn scan(node: &StmtFunctionDef) -> Self {
        let mut uses = Uses::default();
        uses.visit_body(&node.body);
        let mut writes = Self::default();
        let local_list = super::super::lexical::declares(node, "list");
        for stmt in &node.body {
            if let Some(first) = uses.construction(stmt) {
                // Construction evaluates the leftmost iterable immediately.
                if !matches!(first, Expr::Name(_)) {
                    writes.visit_expr(first);
                }
                continue;
            }
            if let Some(name) = copied_name(stmt).filter(|_| !local_list) {
                writes.copies.insert(name.to_owned());
                writes.reads.insert("list".to_owned());
                continue;
            }
            writes.visit_stmt(stmt);
        }
        // A child nonlocal can refer to a local of the skipped helper.
        // Global declarations always cross that boundary.
        writes.assigned = uses.globals;
        writes.assigned.extend(
            uses.shared
                .into_iter()
                .filter(|name| !super::super::lexical::declares(node, name)),
        );
        writes
    }

    fn mutate(&mut self, mut expr: &Expr) {
        loop {
            match expr {
                Expr::Name(n) => {
                    self.mutated.insert(n.id.to_string());
                    return;
                }
                Expr::Attribute(a) => expr = &a.value,
                Expr::Subscript(s) => expr = &s.value,
                _ => return,
            }
        }
    }
}

impl<'ast> Visitor<'ast> for Writes {
    fn visit_stmt(&mut self, stmt: &'ast Stmt) {
        if let Stmt::AugAssign(a) = stmt {
            self.mutate(&a.target);
        }
        visitor::walk_stmt(self, stmt);
    }

    fn visit_expr(&mut self, expr: &'ast Expr) {
        match expr {
            Expr::Name(n) if n.ctx == ExprContext::Load => {
                self.reads.insert(n.id.to_string());
            }
            Expr::Attribute(a) if a.ctx != ExprContext::Load => self.mutate(&a.value),
            Expr::Subscript(s) if s.ctx != ExprContext::Load => self.mutate(&s.value),
            Expr::Call(call) => match call.func.as_ref() {
                Expr::Attribute(a)
                    if matches!(
                        a.attr.as_str(),
                        "append"
                            | "extend"
                            | "insert"
                            | "remove"
                            | "clear"
                            | "pop"
                            | "reverse"
                            | "sort"
                            | "update"
                            | "__setitem__"
                            | "__delitem__"
                            | "__next__"
                    ) =>
                {
                    self.mutate(&a.value);
                }
                Expr::Name(n)
                    if matches!(n.id.as_str(), "list" | "tuple" | "next" | "set" | "sum") =>
                {
                    if let Some(arg) = call.arguments.args.first() {
                        self.mutate(arg);
                    }
                }
                _ => {}
            },
            _ => {}
        }
        visitor::walk_expr(self, expr);
    }
}
