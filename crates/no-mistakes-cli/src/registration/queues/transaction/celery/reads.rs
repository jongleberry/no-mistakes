//! Update iterator state after checking the expression that reads it.
//! Construction alone must not drain a lambda or generator body.
use super::bindings::{resolve_expr, Binding, Scope};
use super::consumers::{consumption, Consumption};
use no_mistakes_dynamodb_engine::python::scope_flow::{
    as_comprehension, collect_target_names, collect_walrus, visit_defaults, ScopeBinding,
};
use ruff_python_ast::visitor::{self, Visitor};
use ruff_python_ast::{CmpOp, Expr, ExprCall};
use std::collections::HashSet;
use std::rc::Rc;

pub(super) fn record(expr: &Expr, scope: &mut Scope, conditional: bool) {
    if scope.values().any(|value| {
        matches!(value, Binding::Deferred(_))
            || matches!(value, Binding::Uncertain(u) if !u.deferred.is_empty())
    }) {
        // A read before a walrus assignment may refer to an older iterator.
        let mut rebound = HashSet::new();
        collect_walrus(expr, &mut rebound);
        Reads {
            scope,
            rebound,
            conditional,
            hidden: HashSet::new(),
        }
        .visit_expr(expr);
    }
}

struct Reads<'a> {
    scope: &'a mut Scope,
    conditional: bool,
    hidden: HashSet<String>,
    rebound: HashSet<String>,
}

impl Reads<'_> {
    fn read(&mut self, expr: &Expr, full: bool) {
        if matches!(expr, Expr::Name(n) if self.hidden.contains(n.id.as_str())) {
            return;
        }
        let stable = match expr {
            Expr::Name(n) => !self.rebound.contains(n.id.as_str()),
            _ => self.rebound.is_empty(),
        };
        advance(expr, self.scope, full && stable && !self.conditional);
    }

    fn call(&mut self, call: &ExprCall) {
        if let Expr::Attribute(attr) = call.func.as_ref() {
            if attr.attr.as_str() == "__next__" {
                self.read(&attr.value, false);
                return;
            }
        }
        let Some(mode) = consumption(call, self.scope) else {
            return;
        };
        for (idx, arg) in call.arguments.args.iter().enumerate() {
            self.read(arg, idx == 0 && matches!(mode, Consumption::Full));
        }
        for kw in &call.arguments.keywords {
            self.read(&kw.value, false);
        }
    }
}

impl<'ast> Visitor<'ast> for Reads<'_> {
    fn visit_expr(&mut self, expr: &'ast Expr) {
        let conditional = self.conditional;
        match expr {
            Expr::Lambda(lam) => {
                visit_defaults(lam.parameters.as_deref(), |expr| self.visit_expr(expr));
            }
            Expr::Generator(g) => {
                if let Some(first) = g.generators.first() {
                    self.visit_expr(&first.iter);
                }
            }
            Expr::BoolOp(b) => {
                for value in &b.values {
                    self.visit_expr(value);
                    self.conditional = true;
                }
            }
            Expr::If(i) => {
                self.visit_expr(&i.test);
                self.conditional = true;
                self.visit_expr(&i.body);
                self.visit_expr(&i.orelse);
            }
            Expr::Compare(c) => {
                self.visit_expr(c.first_operand());
                for (op, rhs) in c.ops.iter().zip(c.comparators()) {
                    self.visit_expr(rhs);
                    if matches!(op, CmpOp::In | CmpOp::NotIn) {
                        self.read(rhs, false);
                    }
                    self.conditional = true;
                }
            }
            _ => {
                if let Some((gens, key, value)) = as_comprehension(expr) {
                    let hidden = self.hidden.clone();
                    for gen in gens {
                        self.visit_expr(&gen.iter);
                        self.read(&gen.iter, true);
                        collect_target_names(&gen.target, &mut self.hidden);
                        self.conditional = true;
                        for cond in &gen.ifs {
                            self.visit_expr(cond);
                        }
                    }
                    for elt in key.into_iter().chain([value]) {
                        self.visit_expr(elt);
                    }
                    self.hidden = hidden;
                } else {
                    visitor::walk_expr(self, expr);
                    match expr {
                        Expr::Call(call) => self.call(call),
                        Expr::Starred(s) => self.read(&s.value, true),
                        Expr::YieldFrom(y) => self.read(&y.value, false),
                        _ => {}
                    }
                }
            }
        }
        self.conditional = conditional;
    }
}

// Every alias shares the cursor. A wrapping generator also advances its
// captured first input, even when the input name has since been rebound.
pub(super) fn advance(expr: &Expr, scope: &mut Scope, exhausted: bool) {
    let Some(source) = resolve_expr(expr, scope) else {
        return;
    };
    let mut pending = vec![(&source, exhausted)];
    let mut seen = HashSet::new();
    while let Some((binding, full)) = pending.pop() {
        match binding {
            Binding::Deferred(body) => {
                advance_body(body, scope, full);
                if let Some(first) = body.first.as_deref() {
                    pending.push((first, full));
                }
            }
            Binding::Uncertain(origin) => {
                // Draining an adapter proves nothing about which input ran
                // out first. Only the adapter's own aliases are exhausted.
                if full && !origin.deferred.is_empty() {
                    for value in scope.values_mut() {
                        if let Binding::Uncertain(alias) = value {
                            if Rc::ptr_eq(&origin.deferred, &alias.deferred) {
                                alias.deferred = Default::default();
                            }
                        }
                    }
                }
                for body in origin.deferred.values() {
                    advance_body(body, scope, false);
                    if let Some(first) = &body.first {
                        // Branches may share a whole chain of captured inputs.
                        if seen.insert(Rc::as_ptr(first)) {
                            pending.push((first, false));
                        }
                    }
                }
            }
            _ => {}
        }
    }
}

fn advance_body(body: &super::generators::Deferred, scope: &mut Scope, exhausted: bool) {
    let updated = if exhausted {
        Binding::Local
    } else {
        Binding::Deferred(body.clone()).combine_uncertain(Binding::Local)
    };
    for value in scope.values_mut() {
        if matches!(value, Binding::Deferred(other) if other == body) {
            *value = updated.clone();
        }
    }
}
