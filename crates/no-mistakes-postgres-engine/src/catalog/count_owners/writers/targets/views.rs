use crate::catalog::{CatalogView, SchemaCatalog, TriggerEvent};
use no_mistakes_postgres_sql::idents::{ident_key, object_name_identity};
use sqlparser::ast::{
    Expr, GroupByExpr, Query, SetExpr, TableFactor, TableInheritance, Visit, Visitor,
};
use std::ops::ControlFlow;

mod columns;

pub(super) struct ViewStep {
    pub(super) relation: String,
    pub(super) columns: Vec<String>,
    pub(super) only: bool,
}

pub(super) fn resolve_step(
    catalog: &SchemaCatalog,
    view: &CatalogView,
    raw_relation: &str,
    event: TriggerEvent,
    columns: &[String],
) -> Result<ViewStep, String> {
    let err = || format!("writes through view {raw_relation}");
    if view.materialized {
        return Err(err());
    }
    let query = catalog.try_view_query(&view.name).map_err(|_| err())?;
    let is_simple_query = is_pure_query(&query)
        && query.with.is_none()
        && query.limit_clause.is_none()
        && query.fetch.is_none()
        && query.locks.is_empty();
    let SetExpr::Select(select) = &*query.body else {
        return Err(err());
    };
    let is_simple_select = is_simple_query
        && select.distinct.is_none()
        && select.having.is_none()
        && select.named_window.is_empty()
        && matches!(&select.group_by, GroupByExpr::Expressions(exprs, mods) if exprs.is_empty() && mods.is_empty());
    if !is_simple_select {
        return Err(err());
    }
    let [from] = select.from.as_slice() else {
        return Err(err());
    };
    if !from.joins.is_empty() {
        return Err(err());
    }
    let TableFactor::Table {
        name,
        alias,
        args: None,
        sample: None,
        with_ordinality: false,
        inheritance,
        ..
    } = &from.relation
    else {
        return Err(err());
    };
    if alias.as_ref().is_some_and(|a| !a.columns.is_empty()) {
        return Err(err());
    }
    let qualifier = match alias {
        Some(alias) => ident_key(&alias.name),
        None => ident_key(
            name.0
                .last()
                .and_then(|part| part.as_ident())
                .ok_or_else(err)?,
        ),
    };
    let mapped_columns = if event == TriggerEvent::Update && !columns.is_empty() {
        columns::map_columns(
            &select.projection,
            columns,
            &qualifier,
            name,
            alias.is_some(),
        )
        .ok_or_else(err)?
    } else {
        Vec::new()
    };
    Ok(ViewStep {
        relation: object_name_identity(name),
        columns: mapped_columns,
        only: matches!(inheritance, Some(TableInheritance::Only { .. })),
    })
}

fn is_pure_query(query: &Query) -> bool {
    struct Pure;
    impl Visitor for Pure {
        type Break = ();

        fn pre_visit_expr(&mut self, expr: &Expr) -> ControlFlow<()> {
            if matches!(expr, Expr::Function(_)) {
                ControlFlow::Break(())
            } else {
                ControlFlow::Continue(())
            }
        }

        fn pre_visit_table_factor(&mut self, factor: &TableFactor) -> ControlFlow<()> {
            match factor {
                TableFactor::Table { args: None, .. }
                | TableFactor::Derived { .. }
                | TableFactor::NestedJoin { .. }
                | TableFactor::UNNEST { .. } => ControlFlow::Continue(()),
                _ => ControlFlow::Break(()),
            }
        }
    }
    query.visit(&mut Pure).is_continue()
}
