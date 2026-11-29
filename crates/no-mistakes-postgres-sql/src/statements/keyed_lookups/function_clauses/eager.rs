use super::super::conditions::collect_pruned_children;
use super::{is_eager, known_aggregate_name};
use crate::fx::FxHashSet;
use sqlparser::ast::{Expr, Function, FunctionArg, FunctionArgExpr, FunctionArguments, Query};

pub(in crate::statements::keyed_lookups) fn visit_eager_functions(
    expr: &Expr,
    visit: &mut impl FnMut(&Expr),
) {
    visit_early_functions(expr, Phase::Eager, visit);
}

pub(in crate::statements::keyed_lookups) fn visit_ordinary_aggregates(
    expr: &Expr,
    visit: &mut impl FnMut(&Expr),
) {
    visit_early_functions(expr, Phase::Ordinary, visit);
}

pub(in crate::statements::keyed_lookups) fn has_possible_ordinary_aggregate(expr: &Expr) -> bool {
    let mut has_aggregate = false;
    visit_early_functions(expr, Phase::GuardSelection, &mut |_| has_aggregate = true);
    has_aggregate
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Phase {
    Eager,
    Ordinary,
    GuardSelection,
}

fn qualified_outer_argument(function: &Function) -> bool {
    if !function.within_group.is_empty() {
        return function
            .within_group
            .iter()
            .any(|item| qualified_reference(&item.expr))
            || function.filter.as_deref().is_some_and(qualified_reference);
    }
    let FunctionArguments::List(list) = &function.args else {
        return false;
    };
    list.args.iter().any(|arg| {
        let arg = match arg {
            FunctionArg::Unnamed(arg)
            | FunctionArg::Named { arg, .. }
            | FunctionArg::ExprNamed { arg, .. } => arg,
        };
        matches!(arg, FunctionArgExpr::QualifiedWildcard(_))
            || matches!(arg, FunctionArgExpr::Expr(expr) if qualified_reference(expr))
    })
}

fn qualified_reference(expr: &Expr) -> bool {
    matches!(
        crate::idents::unwrap_expr(expr),
        Expr::CompoundIdentifier(_) | Expr::QualifiedWildcard(..)
    )
}

fn visit_early_functions(expr: &Expr, phase: Phase, visit: &mut impl FnMut(&Expr)) {
    use sqlparser::ast::{Visit, Visitor};
    use std::ops::ControlFlow;

    struct EagerFunctions<'a, F> {
        visit: &'a mut F,
        phase: Phase,
        depth: usize,
        from_free_subquery: bool,
        blocked_depth: usize,
        blocked_roots: FxHashSet<*const Expr>,
    }

    impl<F> EagerFunctions<'_, F> {
        fn runs_early(&self, expr: &Expr) -> bool {
            let Expr::Function(function) = expr else {
                return false;
            };
            if self.phase != Phase::Eager && function.over.is_some() {
                return false;
            }
            is_eager(function)
                || self.phase == Phase::GuardSelection
                    && matches!(function.name.0.as_slice(), [name]
                    if name.as_ident().is_some_and(known_aggregate_name))
        }
    }

    impl<F: FnMut(&Expr)> Visitor for EagerFunctions<'_, F> {
        type Break = ();

        fn pre_visit_query(&mut self, query: &Query) -> ControlFlow<()> {
            if self.depth == 0 {
                self.from_free_subquery = query
                    .body
                    .as_select()
                    .is_some_and(|select| select.from.is_empty());
            }
            self.depth += 1;
            ControlFlow::Continue(())
        }

        fn post_visit_query(&mut self, _: &Query) -> ControlFlow<()> {
            self.depth -= 1;
            if self.depth == 0 {
                self.from_free_subquery = false;
            }
            ControlFlow::Continue(())
        }

        fn pre_visit_expr(&mut self, expr: &Expr) -> ControlFlow<()> {
            if self.blocked_depth > 0 || self.blocked_roots.remove(&std::ptr::from_ref(expr)) {
                self.blocked_depth += 1;
                return ControlFlow::Continue(());
            }
            if self.depth == 0 || self.depth == 1 && self.from_free_subquery {
                collect_pruned_children(expr, &mut self.blocked_roots);
            }
            if self.runs_early(expr) {
                let outer_owned = self.depth == 1
                    && self.from_free_subquery
                    && matches!(expr, Expr::Function(function)
                        if function.over.is_none() && qualified_outer_argument(function));
                if self.depth == 0 || outer_owned {
                    (self.visit)(expr);
                }
                self.depth += 1;
            }
            ControlFlow::Continue(())
        }

        fn post_visit_expr(&mut self, expr: &Expr) -> ControlFlow<()> {
            if self.blocked_depth > 0 {
                self.blocked_depth -= 1;
                return ControlFlow::Continue(());
            }
            if self.runs_early(expr) {
                self.depth -= 1;
            }
            ControlFlow::Continue(())
        }
    }

    let _ = expr.visit(&mut EagerFunctions {
        visit,
        phase,
        depth: 0,
        from_free_subquery: false,
        blocked_depth: 0,
        blocked_roots: FxHashSet::default(),
    });
}
