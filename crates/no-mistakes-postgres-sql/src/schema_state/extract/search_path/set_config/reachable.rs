use super::ident_parts;
use crate::erased_visit::VisitErased;
use sqlparser::ast::{
    Expr, Function, FunctionArg, FunctionArgExpr, FunctionArguments, Query, Select, SelectItem,
    Visitor,
};
use std::ops::ControlFlow;

pub(super) fn visit_reachable_expressions(query: &Query, f: impl FnMut(&Expr)) {
    struct ReachableVisitor<F> {
        skipped_ctes: Vec<*const Query>,
        skip_depth: usize,
        f: F,
    }

    impl<F: FnMut(&Expr)> Visitor for ReachableVisitor<F> {
        type Break = ();

        fn pre_visit_query(&mut self, query: &Query) -> ControlFlow<()> {
            if self.skip_depth > 0 || self.skipped_ctes.contains(&std::ptr::from_ref(query)) {
                self.skip_depth += 1;
                return ControlFlow::Continue(());
            }
            if let Some(with) = &query.with {
                let reachable = crate::statements::reachable_ctes(query, with, false);
                for (index, cte) in with.cte_tables.iter().enumerate() {
                    if !reachable.contains(&index) {
                        self.skipped_ctes
                            .push(std::ptr::from_ref(cte.query.as_ref()));
                    }
                }
            }
            ControlFlow::Continue(())
        }

        fn post_visit_query(&mut self, _: &Query) -> ControlFlow<()> {
            self.skip_depth = self.skip_depth.saturating_sub(1);
            ControlFlow::Continue(())
        }

        fn pre_visit_expr(&mut self, expr: &Expr) -> ControlFlow<()> {
            if self.skip_depth == 0 {
                (self.f)(expr);
            }
            ControlFlow::Continue(())
        }
    }

    let mut visitor = ReachableVisitor {
        skipped_ctes: Vec::new(),
        skip_depth: 0,
        f,
    };
    let _ = query.visit_erased(&mut visitor);
}

pub(super) fn projection_may_aggregate(select: &Select) -> bool {
    struct OuterAggVisitor {
        subquery_depth: usize,
    }

    impl Visitor for OuterAggVisitor {
        type Break = ();

        fn pre_visit_query(&mut self, _: &Query) -> ControlFlow<()> {
            self.subquery_depth += 1;
            ControlFlow::Continue(())
        }

        fn post_visit_query(&mut self, _: &Query) -> ControlFlow<()> {
            self.subquery_depth = self.subquery_depth.saturating_sub(1);
            ControlFlow::Continue(())
        }

        fn pre_visit_expr(&mut self, expr: &Expr) -> ControlFlow<()> {
            if self.subquery_depth > 0 {
                return ControlFlow::Continue(());
            }
            if let Expr::Function(function) = expr {
                if function_may_aggregate(function) {
                    return ControlFlow::Break(());
                }
            }
            ControlFlow::Continue(())
        }
    }

    select
        .projection
        .iter()
        .filter_map(|item| match item {
            SelectItem::UnnamedExpr(expr) | SelectItem::ExprWithAlias { expr, .. } => Some(expr),
            _ => None,
        })
        .any(|expr| {
            expr.visit_erased(&mut OuterAggVisitor { subquery_depth: 0 })
                .is_break()
        })
}

fn function_may_aggregate(function: &Function) -> bool {
    if function.over.is_some() {
        return false;
    }
    if function.filter.is_some() || !function.within_group.is_empty() {
        return true;
    }
    if let FunctionArguments::List(list) = &function.args {
        if list.duplicate_treatment.is_some()
            || list.args.iter().any(|arg| {
                matches!(
                    arg,
                    FunctionArg::Unnamed(
                        FunctionArgExpr::Wildcard | FunctionArgExpr::QualifiedWildcard(_)
                    )
                )
            })
        {
            return true;
        }
    }
    let parts = ident_parts(&function.name);
    match parts.as_slice() {
        [name] => !matches!(name.as_str(), "coalesce" | "nullif" | "greatest" | "least"),
        [schema, name] if schema == "pg_catalog" => {
            !crate::statements::catalog_nonaggregate_name(name)
        }
        _ => true,
    }
}
