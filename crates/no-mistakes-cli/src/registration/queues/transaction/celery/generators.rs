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

// Uncertain calls can select different generators at one source location.
// A cloned binding shares its set with aliases until a branch changes it.
pub(super) type Origins = Rc<std::collections::BTreeMap<(u32, Option<u32>), Deferred>>;

#[derive(Clone, Debug)]
pub(super) struct Deferred {
    pub(super) expr: Rc<Expr>,
    helper: Option<Helper>,
    pub(super) first: Option<Rc<Binding>>,
}

impl Deferred {
    pub(super) fn insert(self, origins: &mut Origins) {
        let key = (self.expr.start().to_u32(), self.helper.map(|h| h.id));
        Rc::make_mut(origins).insert(key, self);
    }

    pub(super) fn call(expr: Rc<Expr>, helper: Helper) -> Self {
        Self {
            expr,
            helper: Some(helper),
            first: None,
        }
    }
}

// Within a file the source range identifies this generator expression or
// helper call. Retain the original helper even if its name gets rebound.
impl PartialEq for Deferred {
    fn eq(&self, other: &Self) -> bool {
        self.expr.range() == other.expr.range() && self.helper == other.helper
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
        self.consume_binding(expr, mode, resolve_expr(expr, self.scope));
    }

    fn consume_binding(&mut self, expr: &Expr, mode: Consumption, binding: Option<Binding>) {
        let deferred = match binding {
            Some(Binding::Deferred(body)) => body,
            Some(Binding::Uncertain(u)) if !u.deferred.is_empty() => {
                for body in u.deferred.values() {
                    self.iterate(body, expr, Consumption::Unknown);
                }
                return;
            }
            _ => return,
        };
        self.iterate(&deferred, expr, mode);
    }

    fn iterate(&mut self, deferred: &Deferred, site: &Expr, mode: Consumption) {
        let proven = self.in_tx == TxState::Definite
            && !matches!(mode, Consumption::Unknown)
            && !(matches!(mode, Consumption::Partial) && deferred.helper.is_some())
            && !(matches!(site, Expr::Name(_)) && deferred.expr.start() > site.start());

        let line = line_number(self.source, site.start().to_u32());
        let id = deferred.expr.start().to_u32();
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
        match (deferred.expr.as_ref(), deferred.helper) {
            (Expr::Generator(g), _) => {
                // Only the first iterable is captured at creation. All other
                // clauses and the element expression read their current scope.
                if let (Some(first), Some(origin)) = (g.generators.first(), &deferred.first) {
                    let mode = if resolve_expr(&first.iter, self.scope).as_ref()
                        == Some(origin.as_ref())
                    {
                        mode
                    } else {
                        // Without a live reference we cannot prove that the
                        // original iterator has not already been drained.
                        Consumption::Unknown
                    };
                    self.consume_binding(&first.iter, mode, Some(origin.as_ref().clone()));
                }
                self.walk_comp(&g.generators, [g.elt.as_ref()], Some(mode));
            }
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
            if let (Action::Publish(_, origin), Expr::Name(n)) = (&mut action.action, site) {
                *origin = Some((n.id.to_string(), line));
            }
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

pub(super) fn defer(
    expr: &Expr,
    helper: Option<Helper>,
    scope: &super::bindings::Scope,
) -> Option<Binding> {
    let first = match expr {
        Expr::Generator(g) => g
            .generators
            .first()
            .and_then(|gen| resolve_expr(&gen.iter, scope))
            .filter(|value| {
                matches!(value, Binding::Deferred(_))
                    || matches!(value, Binding::Uncertain(u) if !u.deferred.is_empty())
            })
            .map(Rc::new),
        _ => None,
    };
    Some(Binding::Deferred(Deferred {
        expr: Rc::new(expr.clone()),
        helper,
        first,
    }))
}
