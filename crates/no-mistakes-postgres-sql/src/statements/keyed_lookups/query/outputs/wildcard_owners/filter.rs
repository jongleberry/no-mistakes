use super::{factor_wildcards, function_wildcards, local_relation_key, WildcardOwners};
use crate::erased_visit::VisitErased;
use crate::fx::FxHashSet;
use crate::idents::{ident_key, relation_part_key, unwrap_expr};
use crate::statements::keyed_lookups::{
    grouping::grouping_keys, query::values_column_ordinal, table::output_label,
};
use sqlparser::ast::{
    Distinct, Expr, GroupByExpr, ObjectName, OrderByKind, Query, Select, SetExpr, TableFactor,
    Visitor,
};
use std::ops::ControlFlow;

pub(super) fn uses_local_row(filter: &Expr, owners: &WildcardOwners) -> bool {
    filter
        .visit_erased(&mut FilterReferences {
            owners,
            nested: WildcardOwners::default(),
            output_labels: FxHashSet::default(),
        })
        .is_break()
}

struct FilterReferences<'a> {
    owners: &'a WildcardOwners,
    nested: WildcardOwners,
    output_labels: FxHashSet<*const Expr>,
}

impl FilterReferences<'_> {
    fn reads_local(&self, key: &str) -> bool {
        !self.nested.contains(key) && self.owners.contains(key)
    }

    fn mark_labels<'a>(&mut self, select: &Select, expressions: impl Iterator<Item = &'a Expr>) {
        let labels: FxHashSet<_> = select.projection.iter().filter_map(output_label).collect();
        self.output_labels.extend(expressions.map(unwrap_expr)
            .filter(|expr| matches!(expr, Expr::Identifier(name) if labels.contains(&ident_key(name))))
            .map(std::ptr::from_ref));
    }
}

impl Visitor for FilterReferences<'_> {
    type Break = ();

    fn pre_visit_query(&mut self, query: &Query) -> ControlFlow<()> {
        self.nested.enter_query(query);
        let order = query.order_by.as_ref().and_then(|order| match &order.kind {
            OrderByKind::Expressions(items) => Some(items),
            _ => None,
        });
        if let Some(order) = order {
            let expressions = order.iter().map(|item| &item.expr);
            match crate::output_label::leftmost_output(&query.body) {
                SetExpr::Select(select) => self.mark_labels(select, expressions),
                SetExpr::Values(values) => {
                    let width = values
                        .rows
                        .first()
                        .into_iter()
                        .flat_map(|row| row.iter())
                        .filter(|expr| {
                            !matches!(
                                unwrap_expr(expr),
                                Expr::Wildcard(_) | Expr::QualifiedWildcard(_, _)
                            )
                        })
                        .count();
                    self.output_labels.extend(expressions.map(unwrap_expr).filter(|expr| {
                        matches!(expr, Expr::Identifier(name) if values_column_ordinal(&ident_key(name)).is_some_and(|ordinal| ordinal <= width))
                    }).map(std::ptr::from_ref));
                }
                _ => {}
            }
        }
        ControlFlow::Continue(())
    }

    fn post_visit_query(&mut self, _: &Query) -> ControlFlow<()> {
        self.nested.leave_query();
        ControlFlow::Continue(())
    }

    fn pre_visit_select(&mut self, select: &Select) -> ControlFlow<()> {
        self.nested.enter_select(select);
        if let Some(Distinct::On(expressions)) = &select.distinct {
            self.mark_labels(select, expressions.iter());
        }
        if let GroupByExpr::Expressions(expressions, _) = &select.group_by {
            self.mark_labels(select, grouping_keys(expressions).into_iter());
        }
        ControlFlow::Continue(())
    }

    fn post_visit_select(&mut self, select: &Select) -> ControlFlow<()> {
        self.nested.leave_select(select);
        ControlFlow::Continue(())
    }

    fn pre_visit_table_factor(&mut self, factor: &TableFactor) -> ControlFlow<()> {
        self.nested.enter_factor(factor);
        if factor_wildcards(factor).any(|name| self.reads_local(&local_relation_key(name))) {
            return ControlFlow::Break(());
        }
        ControlFlow::Continue(())
    }

    fn post_visit_table_factor(&mut self, factor: &TableFactor) -> ControlFlow<()> {
        self.nested.leave_factor(factor);
        ControlFlow::Continue(())
    }

    fn pre_visit_expr(&mut self, expr: &Expr) -> ControlFlow<()> {
        self.nested.enter_expression(expr);
        let reads_local = match expr {
            Expr::Identifier(name) => {
                let column = ident_key(name);
                !self.output_labels.contains(&std::ptr::from_ref(expr))
                    && !self.nested.contains_column(&column)
                    && (self.owners.contains_column(&column)
                        || self.reads_local(&relation_part_key(&column))
                        || self.owners.has_unknown_columns())
            }
            Expr::QualifiedWildcard(name, _) => self.reads_local(&local_relation_key(name)),
            Expr::CompoundIdentifier(parts) if parts.len() >= 2 => self.reads_local(
                &local_relation_key(&ObjectName::from(parts[..parts.len() - 1].to_vec())),
            ),
            Expr::Function(function) => {
                function_wildcards(function).any(|name| self.reads_local(&local_relation_key(name)))
            }
            _ => false,
        };
        if reads_local {
            ControlFlow::Break(())
        } else {
            ControlFlow::Continue(())
        }
    }

    fn post_visit_expr(&mut self, expr: &Expr) -> ControlFlow<()> {
        self.nested.leave_expression(expr);
        ControlFlow::Continue(())
    }
}

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod tests;
