use crate::catalog::{names::split_name, CatalogView, SchemaCatalog, TriggerEvent};
use no_mistakes_postgres_sql::erased_visit::VisitErased;
use no_mistakes_postgres_sql::idents::{ident_key, object_name_identity};
use sqlparser::ast::{
    Expr, GroupByExpr, Query, SetExpr, TableFactor, TableInheritance, Visit, Visitor,
};
use std::collections::BTreeSet;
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
    let is_simple_query = query.with.is_none()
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
    let mut visited = BTreeSet::from([view.name.clone()]);
    if !is_pure_node(catalog, &select.projection, &mut visited)
        || !is_pure_node(catalog, &select.selection, &mut visited)
    {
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

fn is_pure_node<N: Visit>(
    catalog: &SchemaCatalog,
    node: &N,
    visited: &mut BTreeSet<String>,
) -> bool {
    struct Pure<'a> {
        catalog: &'a SchemaCatalog,
        visited: &'a mut BTreeSet<String>,
    }
    impl Visitor for Pure<'_> {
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
                TableFactor::Table {
                    name, args: None, ..
                } => {
                    let relation = object_name_identity(name);
                    if is_pure_read_relation(self.catalog, &relation, self.visited) {
                        ControlFlow::Continue(())
                    } else {
                        ControlFlow::Break(())
                    }
                }
                TableFactor::Derived { .. }
                | TableFactor::NestedJoin { .. }
                | TableFactor::UNNEST { .. } => ControlFlow::Continue(()),
                _ => ControlFlow::Break(()),
            }
        }
    }
    node.visit_erased(&mut Pure { catalog, visited })
        .is_continue()
}

fn is_pure_read_relation(
    catalog: &SchemaCatalog,
    relation: &str,
    visited: &mut BTreeSet<String>,
) -> bool {
    let (schema, bare) = split_name(relation);
    if schema.is_some() {
        if catalog.relation(relation).is_some() {
            return true;
        }
        let Some(view) = catalog.view_relation(relation) else {
            return false;
        };
        return is_pure_read_view(catalog, view, visited);
    }
    let has_table = catalog
        .tables()
        .any(|table| split_name(&table.name).1 == bare);
    let views: Vec<_> = catalog
        .views()
        .filter(|view| split_name(&view.name).1 == bare)
        .collect();
    (has_table || !views.is_empty())
        && views
            .into_iter()
            .all(|view| is_pure_read_view(catalog, view, visited))
}

fn is_pure_read_view(
    catalog: &SchemaCatalog,
    view: &CatalogView,
    visited: &mut BTreeSet<String>,
) -> bool {
    if view.materialized {
        return true;
    }
    if !visited.insert(view.name.clone()) {
        return false;
    }
    let pure = catalog
        .try_view_query(&view.name)
        .is_ok_and(|query: std::sync::Arc<Query>| is_pure_node(catalog, &*query, visited));
    visited.remove(&view.name);
    pure
}
