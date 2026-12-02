use super::{factor_wildcards, function_wildcards, local_relation_key, WildcardOwners};
use crate::erased_visit::VisitErased;
use crate::fx::FxHashSet;
use crate::idents::{ident_key, relation_part_key, unwrap_expr};
use crate::statements::keyed_lookups::table::output_label;
use sqlparser::ast::{Expr, ObjectName, OrderByKind, Query, Select, TableFactor, Visitor};
use std::ops::ControlFlow;

pub(super) fn uses_local_row(filter: &Expr, owners: &WildcardOwners) -> bool {
    filter
        .visit_erased(&mut FilterReferences {
            owners,
            nested: WildcardOwners::default(),
            order_labels: FxHashSet::default(),
        })
        .is_break()
}

struct FilterReferences<'a> {
    owners: &'a WildcardOwners,
    nested: WildcardOwners,
    order_labels: FxHashSet<*const Expr>,
}

impl FilterReferences<'_> {
    fn reads_local(&self, key: &str) -> bool {
        !self.nested.contains(key) && self.owners.contains(key)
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
        if let Some((order, select)) =
            order.zip(crate::output_label::leftmost_output(&query.body).as_select())
        {
            let labels: FxHashSet<_> = select.projection.iter().filter_map(output_label).collect();
            self.order_labels.extend(
                order.iter().map(|item| unwrap_expr(&item.expr))
                    .filter(|expr| matches!(expr, Expr::Identifier(name) if labels.contains(&ident_key(name))))
                    .map(std::ptr::from_ref),
            );
        }
        ControlFlow::Continue(())
    }

    fn post_visit_query(&mut self, _: &Query) -> ControlFlow<()> {
        self.nested.leave_query();
        ControlFlow::Continue(())
    }

    fn pre_visit_select(&mut self, select: &Select) -> ControlFlow<()> {
        self.nested.enter_select(select);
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
                !self.order_labels.contains(&std::ptr::from_ref(expr))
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
mod tests {
    use super::*;
    use sqlparser::ast::{SelectItem, Statement};
    use sqlparser::dialect::PostgreSqlDialect;
    use sqlparser::parser::Parser;

    #[test]
    fn aggregate_filters_distinguish_local_projected_rows_and_nested_aliases() {
        let sql = include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../test-cases/rules/postgres-no-duplicate-keyed-lookups/fixture/review-aggregate-demand/filter-ownership.sql"
        ));
        let stmts = Parser::parse_sql(&PostgreSqlDialect {}, sql).unwrap();
        let [Statement::Query(query)] = stmts.as_slice() else {
            panic!("expected one saved SELECT");
        };
        let select = query.body.as_select().unwrap();
        let mut owners = WildcardOwners::default();
        owners.enter_select(select);
        let local: Vec<_> = select
            .projection
            .iter()
            .map(|item| {
                let SelectItem::UnnamedExpr(Expr::Function(function)) = item else {
                    panic!("expected a filtered aggregate");
                };
                uses_local_row(function.filter.as_deref().unwrap(), &owners)
            })
            .collect();
        assert_eq!(
            local,
            [
                true, true, false, false, true, false, true, true, false, true, false, false,
                false, true, true
            ]
        );
    }

    #[test]
    fn bare_columns_keep_wildcard_aggregates_local() {
        let sql = include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../test-cases/rules/postgres-no-duplicate-keyed-lookups/fixture/review-aggregate-demand/bare-aggregate-ownership.sql"
        ));
        let statements = Parser::parse_sql(&PostgreSqlDialect {}, sql).unwrap();
        let [known, table, aliased_table] = statements.as_slice() else {
            panic!("expected three saved SELECTs");
        };
        for (statement, unknown_columns) in [(known, false), (table, true), (aliased_table, true)] {
            let Statement::Query(query) = statement else {
                panic!("expected a saved SELECT");
            };
            let outer = query.body.as_select().unwrap();
            let TableFactor::Derived { subquery, .. } = &outer.from[0].joins[0].relation else {
                panic!("expected a lateral query");
            };
            let local = subquery.body.as_select().unwrap();
            let mut owners = WildcardOwners::default();
            owners.enter_select(local);
            assert_eq!(owners.has_unknown_columns(), unknown_columns);
            for item in &local.projection {
                let SelectItem::UnnamedExpr(Expr::Function(function)) = item else {
                    panic!("expected an aggregate call");
                };
                assert_eq!(owners.uses_outside_wildcard(function), Some(false));
            }
        }
    }
}
