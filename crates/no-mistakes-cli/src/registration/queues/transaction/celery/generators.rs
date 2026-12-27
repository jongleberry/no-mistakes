//! Separate generator construction from iteration. The leftmost iterable
//! runs on construction, but a stored generator reads free names on demand.
use super::bindings::{resolve_expr, Binding, Helper};
use super::calls::{CallFinder, FindingKind};
use super::consumers::Consumption;
use super::helpers::Action;
use super::scope::TxState;
use no_mistakes_dynamodb_engine::python::syntax::line_number;
use ruff_python_ast::visitor::{self, Visitor};
use ruff_python_ast::{Expr, Stmt};
use ruff_text_size::Ranged;
use std::rc::Rc;

#[derive(Clone, Debug)]
pub(super) struct Deferred(pub(super) Rc<Expr>, pub(super) Option<Helper>);

// Within a file the source range identifies this generator expression or
// helper call. Retain the original helper even if its name gets rebound.
impl PartialEq for Deferred {
    fn eq(&self, other: &Self) -> bool {
        self.0.range() == other.0.range() && self.1 == other.1
    }
}
impl Eq for Deferred {}

pub(super) fn yields(body: &[Stmt]) -> bool {
    let mut scan = Yield(false);
    for stmt in body {
        scan.visit_stmt(stmt);
    }
    scan.0
}

struct Yield(bool);
impl<'ast> Visitor<'ast> for Yield {
    fn visit_stmt(&mut self, stmt: &'ast Stmt) {
        if !matches!(stmt, Stmt::FunctionDef(_) | Stmt::ClassDef(_)) {
            visitor::walk_stmt(self, stmt);
        }
    }

    fn visit_expr(&mut self, expr: &'ast Expr) {
        match expr {
            Expr::Yield(_) | Expr::YieldFrom(_) => self.0 = true,
            Expr::Lambda(_) => {}
            _ => visitor::walk_expr(self, expr),
        }
    }
}

impl CallFinder<'_, '_, '_> {
    pub(super) fn consume(&mut self, expr: &Expr, mode: Consumption) {
        let deferred = match resolve_expr(expr, self.scope) {
            Some(Binding::Deferred(body)) => body,
            Some(Binding::Uncertain(u)) if !u.deferred.is_empty() => {
                for body in u.deferred.values() {
                    self.iterate(body, expr, false);
                }
                return;
            }
            _ => return,
        };
        let proven = self.in_tx == TxState::Definite
            && !matches!(mode, Consumption::Unknown)
            && !(matches!(mode, Consumption::Partial) && deferred.1.is_some())
            && !(matches!(expr, Expr::Name(_)) && deferred.0.start() > expr.start());
        self.iterate(&deferred, expr, proven);
    }

    fn iterate(&mut self, deferred: &Deferred, site: &Expr, proven: bool) {
        let line = line_number(self.source, site.start().to_u32());
        let id = deferred.0.start().to_u32();
        if self.out.iterating.len() >= 24
            || self.out.iterations >= 1024
            || !self.out.iterating.insert(id)
        {
            self.out
                .findings
                .push((line, "", FindingKind::UnanalyzableConsumption));
            return;
        }
        self.out.iterations += 1;
        let start = (
            self.out.findings.len(),
            self.out.helpers.len(),
            self.out.closures.len(),
        );
        match (deferred.0.as_ref(), deferred.1) {
            (Expr::Generator(g), _) => self.walk_comp(&g.generators, [g.elt.as_ref()], true),
            (Expr::Call(call), Some(helper)) => self.record_helper(call, line, helper, None),
            _ => {}
        }
        self.out.iterating.remove(&id);
        let stored = matches!(site, Expr::Name(_));
        for (location, _, kind) in &mut self.out.findings[start.0..] {
            if stored {
                *location = line;
            }
            if !proven {
                *kind = FindingKind::UnanalyzableConsumption;
            }
        }
        for (location, _, kind) in &mut self.out.helpers[start.1..] {
            if stored {
                *location = line;
            }
            if !proven {
                *kind = Some(FindingKind::UnanalyzableConsumption);
            }
        }
        for action in &mut self.out.closures[start.2..] {
            if let Action::Invoke {
                line: location,
                uncertain,
                ..
            } = &mut action.action
            {
                if stored {
                    *location = line;
                }
                if !proven {
                    *uncertain = Some(FindingKind::UnanalyzableConsumption);
                }
            }
        }
    }
}

pub(super) fn defer(expr: &Expr, helper: Option<Helper>) -> Option<Binding> {
    Some(Binding::Deferred(Deferred(Rc::new(expr.clone()), helper)))
}
