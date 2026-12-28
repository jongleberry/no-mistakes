mod assignment;
mod calls;

use ruff_python_ast::visitor::{self, Visitor};
use ruff_python_ast::{Alias, CmpOp, Comprehension, Expr, ExprContext, Stmt, StmtFunctionDef};
use ruff_text_size::{Ranged, TextSize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Default)]
pub(super) struct Body<'a> {
    lazy: BTreeSet<TextSize>,
    walked: BTreeSet<TextSize>,
    aliases: BTreeMap<String, Vec<&'a Expr>>,
    pub(super) reads: BTreeSet<String>,
    pub(super) defs: BTreeMap<String, &'a StmtFunctionDef>,
    pub(super) calls: BTreeSet<String>,
    pub(super) consumed: BTreeSet<String>,
    pub(super) shared: BTreeSet<String>,
    pub(super) assigned: BTreeSet<String>,
    pub(super) mutated: BTreeSet<String>,
}

impl<'ast> Body<'ast> {
    // Resolve stored adapters only when read. Removing each alias from the
    // work list bounds cycles and repeated references to the same input.
    pub(super) fn follow_aliases(&mut self) {
        let aliases = std::mem::take(&mut self.aliases);
        // Preserve the kind of access across aliases. A read can advance a
        // deferred cursor, but only a store or mutator changes other roots.
        let mut mutations = BTreeSet::new();
        let mut reads = BTreeSet::new();
        loop {
            let (name, write) = if let Some(name) = self.mutated.pop_first() {
                (name, true)
            } else if let Some(name) = self.reads.pop_first() {
                (name, false)
            } else {
                break;
            };
            let seen = if write { &mut mutations } else { &mut reads };
            if seen.insert(name.clone()) {
                for value in aliases.get(&name).into_iter().flatten() {
                    self.process(value, write);
                }
            }
        }
        self.mutated = mutations;
        self.reads = reads;
        let mut calls = self.calls.clone();
        while let Some(name) = calls.pop_first() {
            for value in aliases.get(&name).into_iter().flatten() {
                if let Expr::Name(n) = value {
                    // A later use can consume an already visited alias.
                    let consumed =
                        self.consumed.contains(&name) && self.consumed.insert(n.id.to_string());
                    if self.calls.insert(n.id.to_string()) || consumed {
                        calls.insert(n.id.to_string());
                    }
                }
            }
        }
    }

    fn read(&mut self, value: &'ast Expr) {
        self.process(value, false);
    }

    fn process(&mut self, mut value: &'ast Expr, write: bool) {
        loop {
            match value {
                Expr::Name(n) => {
                    let roots = if write {
                        &mut self.mutated
                    } else {
                        &mut self.reads
                    };
                    roots.insert(n.id.to_string());
                    return;
                }
                Expr::Attribute(a) => value = &a.value,
                Expr::Subscript(s) => value = &s.value,
                Expr::Call(c) => {
                    if let Expr::Name(n) = c.func.as_ref() {
                        self.consumed.insert(n.id.to_string());
                        if let Some(inputs) = self.adapter_inputs(c, &n.id) {
                            for input in inputs {
                                self.read(input);
                            }
                        }
                    }
                    return;
                }
                Expr::Generator(_) => {
                    if self.walked.insert(value.start()) {
                        visitor::walk_expr(self, value);
                    }
                    return;
                }
                _ => return,
            }
        }
    }
}

impl<'ast> Visitor<'ast> for Body<'ast> {
    fn visit_alias(&mut self, alias: &'ast Alias) {
        let name = alias
            .asname
            .as_deref()
            .unwrap_or_else(|| alias.name.split('.').next().unwrap_or_default());
        self.assigned.insert(name.to_owned());
    }

    fn visit_comprehension(&mut self, c: &'ast Comprehension) {
        self.read(&c.iter);
        self.visit_expr(&c.iter);
        for condition in &c.ifs {
            self.visit_expr(condition);
        }
    }

    fn visit_stmt(&mut self, stmt: &'ast Stmt) {
        match stmt {
            Stmt::Nonlocal(n) => self.shared.extend(n.names.iter().map(ToString::to_string)),
            Stmt::Global(n) => self.shared.extend(n.names.iter().map(ToString::to_string)),
            Stmt::FunctionDef(n) => {
                self.defs.insert(n.name.to_string(), n);
                self.assigned.insert(n.name.to_string());
            }
            Stmt::ClassDef(n) => {
                self.assigned.insert(n.name.to_string());
            }
            Stmt::For(n) => {
                self.read(&n.iter);
                visitor::walk_stmt(self, stmt);
            }
            Stmt::Assign(n) => {
                self.assignment(&n.targets, &n.value);
                visitor::walk_stmt(self, stmt);
            }
            Stmt::AnnAssign(n) => {
                if let Some(value) = &n.value {
                    self.assignment(std::slice::from_ref(&*n.target), value);
                }
                visitor::walk_stmt(self, stmt);
            }
            _ => visitor::walk_stmt(self, stmt),
        }
    }

    fn visit_expr(&mut self, expr: &'ast Expr) {
        match expr {
            Expr::Lambda(_) => return,
            Expr::Generator(g) if self.lazy.contains(&expr.start()) => {
                if let Some(first) = g.generators.first() {
                    self.visit_expr(&first.iter);
                }
                return;
            }
            Expr::Generator(_) => return self.read(expr),
            Expr::Name(n)
                if n.ctx == ExprContext::Load
                    && self.aliases.contains_key(n.id.as_str())
                    && !self.lazy.contains(&expr.start()) =>
            {
                self.read(expr);
            }
            Expr::Starred(s) if s.ctx == ExprContext::Load => self.read(&s.value),
            Expr::YieldFrom(y) => self.read(&y.value),
            Expr::Compare(c) => {
                for (op, rhs) in c.ops.iter().zip(c.comparators()) {
                    if matches!(op, CmpOp::In | CmpOp::NotIn) {
                        self.read(rhs);
                    }
                }
            }
            Expr::Name(n) if n.ctx != ExprContext::Load => {
                self.assigned.insert(n.id.to_string());
            }
            Expr::Attribute(a) if a.ctx != ExprContext::Load => self.process(&a.value, true),
            Expr::Subscript(s) if s.ctx != ExprContext::Load => self.process(&s.value, true),
            Expr::Call(call) => self.call(call),
            _ => {}
        }
        visitor::walk_expr(self, expr);
    }
}
