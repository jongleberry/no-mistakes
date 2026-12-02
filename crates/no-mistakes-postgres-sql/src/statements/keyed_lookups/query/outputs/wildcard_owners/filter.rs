use super::{local_relation_key, WildcardOwners};
use crate::erased_visit::VisitErased;
use sqlparser::ast::{Expr, ObjectName, Query, Visitor};
use std::ops::ControlFlow;

pub(super) fn uses_local_row(filter: &Expr, owners: &WildcardOwners) -> bool {
    filter
        .visit_erased(&mut FilterReferences {
            owners,
            query_depth: 0,
        })
        .is_break()
}

struct FilterReferences<'a> {
    owners: &'a WildcardOwners,
    query_depth: usize,
}

impl Visitor for FilterReferences<'_> {
    type Break = ();

    fn pre_visit_query(&mut self, _: &Query) -> ControlFlow<()> {
        self.query_depth += 1;
        ControlFlow::Continue(())
    }

    fn post_visit_query(&mut self, _: &Query) -> ControlFlow<()> {
        self.query_depth -= 1;
        ControlFlow::Continue(())
    }

    fn pre_visit_expr(&mut self, expr: &Expr) -> ControlFlow<()> {
        if self.query_depth > 0 {
            return ControlFlow::Continue(());
        }
        let key = match expr {
            Expr::QualifiedWildcard(name, _) => local_relation_key(name),
            Expr::CompoundIdentifier(parts) if parts.len() >= 2 => {
                local_relation_key(&ObjectName::from(parts[..parts.len() - 1].to_vec()))
            }
            _ => return ControlFlow::Continue(()),
        };
        if self.owners.contains(&key) {
            ControlFlow::Break(())
        } else {
            ControlFlow::Continue(())
        }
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
        assert_eq!(local, [true, true, false, false]);
    }
}
