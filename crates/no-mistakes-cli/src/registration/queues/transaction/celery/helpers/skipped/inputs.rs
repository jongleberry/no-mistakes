//! A generator holds its first iterator already. Rebinding the source name
//! cannot replace it, but mutating the source can change what it yields.
use super::{BTreeSet, Binding, Scope};
use no_mistakes_dynamodb_engine::python::scope_flow::collect_target_names;
use ruff_python_ast::visitor::{self, Visitor};
use ruff_python_ast::{Expr, ExprContext};
use std::collections::HashSet;

#[derive(Default)]
pub(super) struct Changes {
    pub(super) names: BTreeSet<String>,
    pub(super) mutated: BTreeSet<String>,
}

impl Changes {
    pub(super) fn affects_generator(&self, binding: &Binding, scope: &Scope) -> bool {
        let Binding::Deferred(body) = binding else {
            return false;
        };
        // Reading a stored generator advances every alias of the same cursor.
        if self
            .mutated
            .iter()
            .any(|name| scope.get(name) == Some(binding))
        {
            return true;
        }
        let Expr::Generator(generator) = body.expr.as_ref() else {
            return false;
        };
        let mut inputs = Inputs {
            changed: &self.mutated,
            hidden: HashSet::new(),
            affected: false,
        };
        for clause in &generator.generators {
            inputs.visit_expr(&clause.iter);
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
    hidden: HashSet<String>,
    affected: bool,
}

impl<'ast> Visitor<'ast> for Inputs<'_> {
    fn visit_expr(&mut self, expr: &'ast Expr) {
        if let Expr::Name(n) = expr {
            self.affected |= n.ctx == ExprContext::Load
                && !self.hidden.contains(n.id.as_str())
                && self.changed.contains(n.id.as_str());
        } else {
            visitor::walk_expr(self, expr);
        }
    }
}
