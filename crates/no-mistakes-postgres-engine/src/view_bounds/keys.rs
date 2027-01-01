use crate::{CatalogIndexInfo, CatalogTable, SchemaCatalog};
use no_mistakes_postgres_sql::idents::unwrap_expr;
use sqlparser::ast::{BinaryOperator, Expr};
use std::collections::BTreeSet;

pub(super) fn indexed_column(catalog: &SchemaCatalog, table: &CatalogTable, column: &str) -> bool {
    constraint_column(table, column)
        || catalog.migration_index_covers(&table.name, column, false)
        || table
            .indexes
            .iter()
            .any(|index| index_column(index, column))
}

pub(super) fn key_column(catalog: &SchemaCatalog, table: &CatalogTable, column: &str) -> bool {
    !catalog.has_inheritance_descendants(&table.name)
        && (constraint_column(table, column)
            || catalog.migration_index_covers(&table.name, column, true)
            || table
                .indexes
                .iter()
                .any(|index| index.unique && index_column(index, column)))
}

pub(super) fn partial_range_column(
    table: &CatalogTable,
    column: &str,
    conjuncts: &[Expr],
    range_expr: &Expr,
) -> bool {
    table.indexes.iter().any(|index| {
        index.valid
            && index.ready
            && index.live
            && index.access_method.eq_ignore_ascii_case("btree")
            && index.keys.first().and_then(|key| key.column.as_deref()) == Some(column)
            && index.predicate_terms.as_deref().is_some_and(|terms| {
                !terms.is_empty()
                    && terms.iter().all(|term| !same_predicate(range_expr, term))
                    && terms
                        .iter()
                        .all(|term| conjuncts.iter().any(|c| same_predicate(c, term)))
            })
    })
}

pub(super) fn unique_key_columns_cover(
    catalog: &SchemaCatalog,
    table: &CatalogTable,
    columns: &BTreeSet<String>,
) -> bool {
    if catalog.has_inheritance_descendants(&table.name) {
        return false;
    }
    let covers = |key: &[String]| !key.is_empty() && key.iter().all(|col| columns.contains(col));
    if table.primary_key.as_ref().is_some_and(|pk| covers(pk)) {
        return true;
    }
    if table
        .unique_constraints
        .iter()
        .any(|uq| covers(&uq.columns))
    {
        return true;
    }
    table.indexes.iter().any(|index| {
        index.unique
            && index.valid
            && index.ready
            && index.live
            && index.predicate.is_none()
            && !index.keys.is_empty()
            && index
                .keys
                .iter()
                .all(|key| key.column.as_deref().is_some_and(|c| columns.contains(c)))
    })
}

fn same_predicate(a: &Expr, b: &Expr) -> bool {
    let (a, b) = (unwrap_expr(a), unwrap_expr(b));
    if a == b {
        return true;
    }
    if let (
        Expr::BinaryOp {
            left: al,
            op: aop,
            right: ar,
        },
        Expr::BinaryOp {
            left: bl,
            op: bop,
            right: br,
        },
    ) = (a, b)
    {
        if aop == bop && matches!(aop, BinaryOperator::Eq | BinaryOperator::NotEq) {
            return (unwrap_expr(al) == unwrap_expr(bl) && unwrap_expr(ar) == unwrap_expr(br))
                || (unwrap_expr(al) == unwrap_expr(br) && unwrap_expr(ar) == unwrap_expr(bl));
        }
    }
    false
}

fn constraint_column(table: &CatalogTable, column: &str) -> bool {
    table
        .primary_key
        .as_ref()
        .is_some_and(|key| first(key, column))
        || table
            .unique_constraints
            .iter()
            .any(|key| first(&key.columns, column))
}

fn first(columns: &[String], column: &str) -> bool {
    columns.first().is_some_and(|key| {
        key == column || *key == no_mistakes_postgres_sql::idents::relation_part_key(column)
    })
}

fn index_column(index: &CatalogIndexInfo, column: &str) -> bool {
    index.valid
        && index.ready
        && index.live
        && index.predicate.is_none()
        && index.access_method.eq_ignore_ascii_case("btree")
        && index.keys.first().and_then(|key| key.column.as_deref()) == Some(column)
}
