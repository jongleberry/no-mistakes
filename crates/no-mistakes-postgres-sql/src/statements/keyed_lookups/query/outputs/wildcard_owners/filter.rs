use super::{factor_wildcards, function_wildcards, local_relation_key, WildcardOwners};
use crate::erased_visit::VisitErased;
use crate::fx::FxHashSet;
use crate::idents::{dot_field_names, ident_key, relation_part_key, unwrap_expr};
use crate::statements::keyed_lookups::{grouping::grouping_keys, query::values_column_ordinal};
use sqlparser::ast::{
    Distinct, Expr, GroupByExpr, ObjectName, OrderByKind, Query, Select, SelectItem,
    SelectItemQualifiedWildcardKind, SetExpr, TableFactor, Values, Visitor,
};
use std::ops::ControlFlow;
mod labels;

pub(super) fn uses_local_row(
    filter: &Expr,
    owners: &WildcardOwners,
    enclosing: Option<&WildcardOwners>,
) -> bool {
    filter
        .visit_erased(&mut FilterReferences {
            owners,
            enclosing,
            nested: WildcardOwners::default(),
            output_labels: FxHashSet::default(),
            field_names: FxHashSet::default(),
        })
        .is_break()
}

struct FilterReferences<'a> {
    owners: &'a WildcardOwners,
    enclosing: Option<&'a WildcardOwners>,
    nested: WildcardOwners,
    output_labels: FxHashSet<*const Expr>,
    field_names: FxHashSet<*const Expr>,
}

impl FilterReferences<'_> {
    fn reads_local(&self, key: &str) -> bool {
        !self.nested.contains(key) && self.owners.contains(key)
    }

    fn mark_values_labels<'a>(
        &mut self,
        values: &Values,
        expressions: impl Iterator<Item = &'a Expr>,
    ) {
        let width = values.rows.first().and_then(|row| {
            row.iter().try_fold(0, |width, expr| {
                let columns = match unwrap_expr(expr) {
                    Expr::QualifiedWildcard(relation, _) => {
                        self.wildcard_width(&local_relation_key(relation))
                    }
                    Expr::Wildcard(_) => None,
                    _ => Some(1),
                }?;
                Some(width + columns)
            })
        });
        self.output_labels.extend(
            expressions
                .map(unwrap_expr)
                .filter(|expr| {
                    matches!(expr, Expr::Identifier(name) if values_column_ordinal(&ident_key(name))
                .is_some_and(|ordinal| width.is_none_or(|width| ordinal <= width)))
                })
                .map(std::ptr::from_ref),
        );
    }

    fn wildcard_width(&self, qualifier: &str) -> Option<usize> {
        let layout = self.wildcard_layout(qualifier)?;
        layout.complete.then_some(layout.columns.len())
    }

    fn wildcard_layout(&self, qualifier: &str) -> Option<&super::shape::Layout> {
        self.nested
            .local
            .iter()
            .rev()
            .chain(self.owners.local.iter().rev())
            .chain(
                self.enclosing
                    .into_iter()
                    .flat_map(|owners| owners.local.iter().rev()),
            )
            .find_map(|scope| scope.inputs.qualifiers.get(qualifier))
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
                SetExpr::Select(select) => self.mark_labels(Some(query), select, expressions),
                SetExpr::Values(values) => self.mark_values_labels(values, expressions),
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
        if select.projection.iter().any(|item| {
            matches!(item, SelectItem::QualifiedWildcard(
                SelectItemQualifiedWildcardKind::ObjectName(name), _
            ) if self.reads_local(&local_relation_key(name)))
        }) {
            return ControlFlow::Break(());
        }
        if let Some(Distinct::On(expressions)) = &select.distinct {
            self.mark_labels(None, select, expressions.iter());
        }
        if let GroupByExpr::Expressions(expressions, _) = &select.group_by {
            self.mark_labels(None, select, grouping_keys(expressions).into_iter());
        }
        ControlFlow::Continue(())
    }

    fn post_visit_select(&mut self, select: &Select) -> ControlFlow<()> {
        self.nested.leave_select(select);
        ControlFlow::Continue(())
    }

    fn pre_visit_table_factor(&mut self, factor: &TableFactor) -> ControlFlow<()> {
        self.nested.enter_factor(factor);
        self.field_names.extend(
            crate::idents::table_factor_named_argument_labels(factor).map(std::ptr::from_ref),
        );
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
                    && !self.field_names.remove(&std::ptr::from_ref(expr))
                    && !self.nested.contains_column(&column)
                    && !self.nested.has_unknown_columns()
                    && (self.owners.contains_column(&column)
                        || self.reads_local(&relation_part_key(&column))
                            && self
                                .enclosing
                                .is_none_or(|owners| !owners.contains_column(&column))
                        || self.owners.has_unknown_columns())
            }
            Expr::CompoundFieldAccess { access_chain, .. } => {
                self.field_names
                    .extend(dot_field_names(access_chain).map(std::ptr::from_ref));
                false
            }
            Expr::QualifiedWildcard(name, _) => self.reads_local(&local_relation_key(name)),
            Expr::CompoundIdentifier(parts) if parts.len() >= 2 => self.reads_local(
                &local_relation_key(&ObjectName::from(parts[..parts.len() - 1].to_vec())),
            ),
            Expr::Function(function) => {
                self.field_names
                    .extend(crate::idents::named_argument_labels(function).map(std::ptr::from_ref));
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
