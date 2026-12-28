//! A generator holds its first iterator already. Rebinding the source name
//! cannot replace it, but mutating the source can change what it yields.
use super::super::super::generators::Deferred;
use super::{BTreeSet, Binding, Scope};
use no_mistakes_dynamodb_engine::python::scope_flow::collect_target_names;
use ruff_python_ast::visitor::{self, Visitor};
use ruff_python_ast::{Expr, ExprContext};
use std::collections::HashSet;

#[derive(Default)]
pub(super) struct Changes {
    cursors: Vec<Deferred>,
    pub(super) reads: BTreeSet<String>,
    pub(super) rebound: BTreeSet<String>,
    pub(super) names: BTreeSet<String>,
    pub(super) mutated: BTreeSet<String>,
}

impl Changes {
    // A stored zip may hold several inputs. A generator captures its first
    // input at construction, even if that name has since been rebound.
    pub(super) fn capture_inputs(&mut self, scope: &Scope) {
        let mut pending: Vec<_> = self
            .mutated
            .iter()
            .filter_map(|name| scope.get(name))
            .collect();
        let mut seen = HashSet::new();
        while let Some(binding) = pending.pop() {
            if !seen.insert(std::ptr::from_ref(binding)) {
                continue;
            }
            match binding {
                Binding::Deferred(body) => {
                    self.cursors.push(body.clone());
                    pending.extend(body.first.as_deref());
                }
                Binding::Uncertain(u) => {
                    for body in u.deferred.values() {
                        self.cursors.push(body.clone());
                        pending.extend(body.first.as_deref());
                    }
                }
                _ => {}
            }
        }
    }

    pub(super) fn affects_generator(&self, binding: &Binding) -> bool {
        let Binding::Deferred(body) = binding else {
            return false;
        };
        // Reading a stored generator advances every alias of the same cursor.
        if self.cursors.contains(body) {
            return true;
        }
        let Expr::Generator(generator) = body.expr.as_ref() else {
            return false;
        };
        let mut inputs = Inputs {
            changed: &self.mutated,
            reads: None,
            hidden: HashSet::new(),
            affected: false,
        };
        for clause in &generator.generators {
            // Only iterable operands can share a cursor. Reading an
            // unrelated task used in the element cannot change its binding.
            inputs.reads = Some(&self.reads);
            inputs.visit_expr(&clause.iter);
            inputs.reads = None;
            inputs.changed = &self.names;
            collect_target_names(&clause.target, &mut inputs.hidden);
            for condition in &clause.ifs {
                inputs.visit_expr(condition);
            }
        }
        inputs.visit_expr(&generator.elt);
        inputs.affected
    }
}

struct Inputs<'a> {
    changed: &'a BTreeSet<String>,
    reads: Option<&'a BTreeSet<String>>,
    hidden: HashSet<String>,
    affected: bool,
}

impl<'ast> Visitor<'ast> for Inputs<'_> {
    fn visit_expr(&mut self, expr: &'ast Expr) {
        if let Expr::Name(n) = expr {
            self.affected |= n.ctx == ExprContext::Load
                && !self.hidden.contains(n.id.as_str())
                && (self.changed.contains(n.id.as_str())
                    || self
                        .reads
                        .is_some_and(|reads| reads.contains(n.id.as_str())));
        } else {
            visitor::walk_expr(self, expr);
        }
    }
}
