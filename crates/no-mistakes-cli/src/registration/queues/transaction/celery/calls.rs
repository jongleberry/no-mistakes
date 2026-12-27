use super::bindings::{resolve_expr, Scope};
use super::consumers::Consumption;
use super::helpers::Calls;
use super::scope::TxState;
use no_mistakes_dynamodb_engine::python::scope_flow::{
    as_comprehension, classify_expr, hide_target, visit_defaults, ExprKind,
};
use no_mistakes_rules_queues::queue_no_enqueue_in_transaction::options::Targets;

use ruff_python_ast::{Comprehension, Expr};
use ruff_text_size::Ranged;

pub(super) fn find_calls(
    source: &str,
    targets: &Targets<'_>,
    expr: &Expr,
    scope: &Scope,
    in_tx: TxState,
    out: &mut Calls,
) {
    inspect_calls(source, targets, expr, &mut scope.clone(), in_tx, out, false);
}

pub(super) fn inspect_calls(
    source: &str,
    targets: &Targets<'_>,
    expr: &Expr,
    scope: &mut Scope,
    in_tx: TxState,
    out: &mut Calls,
    conditional: bool,
) {
    no_mistakes_dynamodb_engine::python::scope_flow::evaluate(
        expr,
        scope,
        conditional,
        resolve_expr,
        |e, current| {
            CallFinder {
                source,
                targets,
                scope: current,
                in_tx,
                out,
            }
            .inspect(e);
        },
    );
}

pub(super) struct CallFinder<'a, 'b, 'c> {
    pub(super) source: &'a str,
    pub(super) targets: &'a Targets<'b>,
    pub(super) scope: &'a Scope,
    pub(super) in_tx: TxState,
    pub(super) out: &'c mut Calls,
}

impl CallFinder<'_, '_, '_> {
    fn inspect(&mut self, expr: &Expr) {
        match classify_expr(expr) {
            ExprKind::Lambda => {
                // Parameter defaults evaluate immediately inside the transaction;
                // deliberately skip `lam.body` because it runs only when called.
                if let Expr::Lambda(lam) = expr {
                    visit_defaults(lam.parameters.as_deref(), |d| {
                        find_calls(
                            self.source,
                            self.targets,
                            d,
                            self.scope,
                            self.in_tx,
                            self.out,
                        );
                    });
                }
            }
            ExprKind::Comprehension => {
                if let Expr::Generator(generator) = expr {
                    // Only the leftmost iterable runs when the generator is created.
                    if let Some(first) = generator.generators.first() {
                        find_calls(
                            self.source,
                            self.targets,
                            &first.iter,
                            self.scope,
                            self.in_tx,
                            self.out,
                        );
                    }
                } else if let Some((gens, key, value)) = as_comprehension(expr) {
                    self.walk_comp(gens, key.into_iter().chain([value]), None);
                }
            }
            ExprKind::Call => {
                if let Expr::Call(call) = expr {
                    self.consumers(call);
                    self.check_call(call);
                }
            }
            ExprKind::Named => {
                // The expression walker has already saved scopes after this
                // assignment. Earlier side effects must stop at this point.
                if let Expr::Named(named) = expr {
                    if let Expr::Name(target) = named.target.as_ref() {
                        self.out.closures.push(super::helpers::ClosureCall {
                            start: named.start().to_u32(),
                            offset: named.end().to_u32(),
                            scope: self.scope.clone(),
                            action: super::helpers::Action::Rebind {
                                target: target.id.to_string(),
                                original: resolve_expr(&named.value, self.scope),
                                rhs: named.value.clone(),
                            },
                        });
                    }
                }
            }
            ExprKind::Container => match expr {
                Expr::Compare(c) => self.compare(c),
                Expr::Starred(s) => self.consume(&s.value, Consumption::Full),
                Expr::YieldFrom(y) => self.consume(&y.value, Consumption::Full),
                _ => {}
            },
            ExprKind::Name | ExprKind::BoolOp | ExprKind::If => {}
            ExprKind::Leaf => {}
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum FindingKind {
    Definite(Option<String>),
    UnanalyzableExternal,
    UnanalyzableRebound,
    UnanalyzableReboundTx,
    UnanalyzableHelper,
    UnanalyzableArgument,
    UnanalyzableInitialization,
    UnanalyzableGlobal,
    UnanalyzableConsumption,
    UnanalyzableBind,
    UnanalyzableRecursive,
    UnanalyzableCallable,
    UnanalyzableLimit,
}

impl CallFinder<'_, '_, '_> {
    pub(super) fn walk_comp<'a>(
        &mut self,
        generators: &'a [Comprehension],
        elts: impl IntoIterator<Item = &'a Expr>,
        deferred: Option<Consumption>,
    ) {
        let mut inner = self.scope.clone();
        for (index, gen) in generators.iter().enumerate() {
            if deferred.is_none() || index != 0 {
                CallFinder {
                    scope: &inner,
                    out: self.out,
                    ..*self
                }
                .consume(&gen.iter, deferred.unwrap_or(Consumption::Full));
                find_calls(
                    self.source,
                    self.targets,
                    &gen.iter,
                    &inner,
                    self.in_tx,
                    self.out,
                );
            }
            hide_target(&gen.target, &mut inner);
            for cond in &gen.ifs {
                find_calls(
                    self.source,
                    self.targets,
                    cond,
                    &inner,
                    self.in_tx,
                    self.out,
                );
            }
        }
        for elt in elts {
            find_calls(self.source, self.targets, elt, &inner, self.in_tx, self.out);
        }
    }
}
