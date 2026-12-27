use super::super::super::consumers::{self, Consumption};
use ruff_python_ast::visitor::{self, Visitor};
use ruff_python_ast::{Alias, CmpOp, Comprehension, Expr, ExprContext, Stmt, StmtFunctionDef};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Default)]
pub(super) struct Body<'a> {
    aliases: BTreeMap<String, Vec<&'a Expr>>,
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
        let mut processed = BTreeSet::new();
        while let Some(name) = self.mutated.pop_first() {
            if !processed.insert(name.clone()) {
                continue;
            }
            if let Some(values) = aliases.get(&name) {
                for value in values {
                    self.capture(value);
                }
            }
        }
        self.mutated = processed;
        let mut calls = self.calls.clone();
        while let Some(name) = calls.pop_first() {
            for value in aliases.get(&name).into_iter().flatten() {
                if let Expr::Name(n) = value {
                    if self.calls.insert(n.id.to_string()) {
                        calls.insert(n.id.to_string());
                    }
                }
            }
        }
    }

    fn call(&mut self, call: &'ast ruff_python_ast::ExprCall) {
        if let Expr::Name(n) = call.func.as_ref() {
            self.calls.insert(n.id.to_string());
        }
        if let Expr::Attribute(a) = call.func.as_ref() {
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
            ) {
                self.capture(&a.value);
            }
        }
        if matches!(
            consumers::consumption(call, &Default::default()),
            Some(Consumption::Full | Consumption::Partial)
        ) {
            if let Some(arg) = call.arguments.args.first() {
                self.capture(arg);
            }
        }
    }

    fn capture(&mut self, mut value: &'ast Expr) {
        loop {
            match value {
                Expr::Name(n) => {
                    self.mutated.insert(n.id.to_string());
                    return;
                }
                Expr::Attribute(a) => value = &a.value,
                Expr::Subscript(s) => value = &s.value,
                Expr::Call(c) => {
                    if let Expr::Name(n) = c.func.as_ref() {
                        self.consumed.insert(n.id.to_string());
                        if let Some(inputs) = consumers::adapter_inputs(&n.id, c) {
                            for input in inputs {
                                self.capture(input);
                            }
                        }
                    }
                    return;
                }
                Expr::Generator(_) => {
                    visitor::walk_expr(self, value);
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
        self.capture(&c.iter);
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
                self.capture(&n.iter);
                visitor::walk_stmt(self, stmt);
            }
            Stmt::Assign(n) => {
                for target in &n.targets {
                    if let Expr::Name(name) = target {
                        self.aliases
                            .entry(name.id.to_string())
                            .or_default()
                            .push(&n.value);
                    }
                }
                if n.targets
                    .iter()
                    .any(|t| matches!(t, Expr::Tuple(_) | Expr::List(_)))
                {
                    self.capture(&n.value);
                }
                visitor::walk_stmt(self, stmt);
            }
            _ => visitor::walk_stmt(self, stmt),
        }
    }

    fn visit_expr(&mut self, expr: &'ast Expr) {
        match expr {
            Expr::Lambda(_) => return,
            Expr::Generator(g) => {
                if let Some(first) = g.generators.first() {
                    self.visit_expr(&first.iter);
                }
                return;
            }
            Expr::Starred(s) if s.ctx == ExprContext::Load => self.capture(&s.value),
            Expr::YieldFrom(y) => self.capture(&y.value),
            Expr::Compare(c) => {
                for (op, rhs) in c.ops.iter().zip(c.comparators()) {
                    if matches!(op, CmpOp::In | CmpOp::NotIn) {
                        self.capture(rhs);
                    }
                }
            }
            Expr::Name(n) if n.ctx != ExprContext::Load => {
                self.assigned.insert(n.id.to_string());
            }
            Expr::Attribute(a) if a.ctx != ExprContext::Load => self.capture(&a.value),
            Expr::Subscript(s) if s.ctx != ExprContext::Load => self.capture(&s.value),
            Expr::Call(call) => self.call(call),
            _ => {}
        }
        visitor::walk_expr(self, expr);
    }
}
