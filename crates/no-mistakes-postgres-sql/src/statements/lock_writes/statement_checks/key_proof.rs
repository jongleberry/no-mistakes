use super::{cte_delete, helpers, simple_select_table, PlaceholderPositions, StatementLockCheck};
use crate::idents::ident_key;
use sqlparser::ast::{Expr, Query, SelectItem, SetExpr, TableFactor, Visit, Visitor};
use std::ops::ControlFlow;

pub(super) fn redundancy(
    query: &Query,
    relation: &str,
    column: String,
    from_guard: bool,
) -> StatementLockCheck {
    StatementLockCheck::RedundantSubquery {
        relation: relation.to_owned(),
        non_null_column: (!explicit_non_null(query, &column)).then_some(column),
        from_guard,
    }
}

pub(super) fn explicit_non_null(query: &Query, column: &str) -> bool {
    simple_select_table(query)
        .and_then(|table| helpers::qualifier(&table.relation))
        .is_some_and(|qualifier| {
            matches!(query.body.as_ref(), SetExpr::Select(select)
                if select.selection.as_ref().is_some_and(|selection|
                    cte_delete::non_null(selection, &qualifier, column)))
        })
}

pub(super) fn uncorrelated(query: &Query, table: &TableFactor, outer: Option<&str>) -> bool {
    helpers::qualifier(table).is_some_and(|name| {
        let outer = outer.filter(|outer| *outer != name);
        query
            .visit(&mut Local {
                query,
                name: &name,
                outer,
            })
            .is_continue()
    })
}

struct Local<'a> {
    query: &'a Query,
    name: &'a str,
    outer: Option<&'a str>,
}

impl Visitor for Local<'_> {
    type Break = ();

    fn pre_visit_query(&mut self, query: &Query) -> ControlFlow<()> {
        if std::ptr::eq(query, self.query) {
            ControlFlow::Continue(())
        } else {
            ControlFlow::Break(())
        }
    }

    fn pre_visit_expr(&mut self, expr: &Expr) -> ControlFlow<()> {
        match expr {
            Expr::CompoundIdentifier(parts) if !matches!(parts.as_slice(), [table, _] if ident_key(table) == self.name) => {
                ControlFlow::Break(())
            }
            Expr::Identifier(name) if self.outer.is_some_and(|outer| ident_key(name) == outer) => {
                ControlFlow::Break(())
            }
            _ => ControlFlow::Continue(()),
        }
    }
}

pub(super) fn projects_only(query: &Query, key: &str, positions: PlaceholderPositions<'_>) -> bool {
    let SetExpr::Select(select) = query.body.as_ref() else {
        return false;
    };
    let [SelectItem::UnnamedExpr(expr) | SelectItem::ExprWithAlias { expr, .. }] =
        select.projection.as_slice()
    else {
        return false;
    };
    let qualifier =
        simple_select_table(query).and_then(|table| helpers::qualifier(&table.relation));
    helpers::column(expr, qualifier.as_deref(), positions).as_deref() == Some(key)
}

pub(super) fn cte_projection<'a>(
    query: &Query,
    ctes: &std::collections::BTreeMap<String, super::VisibleCte<'a>>,
    positions: PlaceholderPositions<'_>,
) -> Option<super::VisibleCte<'a>> {
    if query.with.is_some() || !query.locks.is_empty() {
        return None;
    }
    let table = simple_select_table(query)?;
    let relation = helpers::access(&table.relation, None, positions).relation?;
    ctes.get(&relation).copied()
}
