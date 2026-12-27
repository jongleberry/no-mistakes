//! Separate generator construction from iteration. The leftmost iterable
//! runs on construction, but a stored generator reads free names on demand.
use super::bindings::{resolve_expr, Binding, Helper};
use super::calls::{CallFinder, FindingKind};
use super::helpers::Action;
use super::scope::TxState;
use no_mistakes_dynamodb_engine::python::syntax::line_number;
use ruff_python_ast::visitor::{self, Visitor};
use ruff_python_ast::{Expr, ExprCall, Stmt};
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
    pub(super) fn consumers(&mut self, call: &ExprCall) {
        let eager = match call.func.as_ref() {
            Expr::Name(name) if !self.scope.contains_key(name.id.as_str()) => {
                match name.id.as_str() {
                    "iter" | "enumerate" | "map" | "filter" | "repr" | "print" => return,
                    "list" | "tuple" | "dict" | "set" | "frozenset" | "any" | "all" | "sum"
                    | "sorted" | "min" | "max" | "next" | "bytes" | "bytearray" => true,
                    _ => false,
                }
            }
            Expr::Attribute(attr) if attr.attr.as_str() == "join" => matches!(
                attr.value.as_ref(),
                Expr::StringLiteral(_) | Expr::BytesLiteral(_)
            ),
            _ => false,
        };
        for (idx, arg) in call.arguments.args.iter().enumerate() {
            self.consume(arg, eager && idx == 0);
        }
        for kw in &call.arguments.keywords {
            self.consume(&kw.value, false);
        }
    }

    pub(super) fn consume(&mut self, expr: &Expr, eager: bool) {
        let mut proven = eager && self.in_tx == TxState::Definite;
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
        if matches!(expr, Expr::Name(_)) && deferred.0.start() > expr.start() {
            proven = false;
        }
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

// These adapters defer iteration until the result is itself consumed.
pub(super) fn wrapped(
    name: &str,
    call: &ExprCall,
    scope: &super::bindings::Scope,
) -> Option<Binding> {
    let args = &call.arguments.args;
    let input = match name {
        "iter" | "enumerate" => args.first()?,
        "filter" | "map" => args.get(1)?,
        _ => return None,
    };
    match resolve_expr(input, scope)? {
        value @ Binding::Deferred(_) => Some(value),
        Binding::Uncertain(u) if !u.deferred.is_empty() => Some(Binding::Uncertain(u)),
        _ => None,
    }
}

pub(super) fn defer(expr: &Expr, helper: Option<Helper>) -> Option<Binding> {
    Some(Binding::Deferred(Deferred(Rc::new(expr.clone()), helper)))
}
