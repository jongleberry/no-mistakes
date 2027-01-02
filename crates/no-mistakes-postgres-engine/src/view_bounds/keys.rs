use crate::{CatalogIndexInfo, CatalogTable, SchemaCatalog};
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
                    && terms
                        .iter()
                        .all(|term| !same_predicate(range_expr, term, true))
                    && terms
                        .iter()
                        .all(|term| conjuncts.iter().any(|c| same_predicate(c, term, false)))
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
    table.primary_key.as_deref().is_some_and(covers)
        || table
            .unique_constraints
            .iter()
            .any(|uq| covers(&uq.columns))
        || catalog
            .unique_keys(&table.name)
            .iter()
            .any(|key| covers(key))
}

#[derive(PartialEq, Eq)]
enum ComparisonOp {
    Eq,
    NotEq,
    Lt,
    LtEq,
    IsDistinctFrom,
    IsNotDistinctFrom,
}

fn unwrap_operand(mut expr: &Expr, strip_casts: bool) -> &Expr {
    loop {
        match expr {
            Expr::Nested(inner) => expr = inner,
            Expr::Cast { expr: inner, .. } if strip_casts => expr = inner,
            _ => return expr,
        }
    }
}

fn canonical_comparison(expr: &Expr, strip_casts: bool) -> Option<(ComparisonOp, &Expr, &Expr)> {
    match unwrap_operand(expr, false) {
        Expr::BinaryOp { left, op, right } => {
            let (l, r) = (
                unwrap_operand(left, strip_casts),
                unwrap_operand(right, strip_casts),
            );
            match op {
                BinaryOperator::Eq => Some((ComparisonOp::Eq, l, r)),
                BinaryOperator::NotEq => Some((ComparisonOp::NotEq, l, r)),
                BinaryOperator::Lt => Some((ComparisonOp::Lt, l, r)),
                BinaryOperator::LtEq => Some((ComparisonOp::LtEq, l, r)),
                BinaryOperator::Gt => Some((ComparisonOp::Lt, r, l)),
                BinaryOperator::GtEq => Some((ComparisonOp::LtEq, r, l)),
                _ => None,
            }
        }
        Expr::IsDistinctFrom(left, right) => Some((
            ComparisonOp::IsDistinctFrom,
            unwrap_operand(left, strip_casts),
            unwrap_operand(right, strip_casts),
        )),
        Expr::IsNotDistinctFrom(left, right) => Some((
            ComparisonOp::IsNotDistinctFrom,
            unwrap_operand(left, strip_casts),
            unwrap_operand(right, strip_casts),
        )),
        _ => None,
    }
}

fn same_predicate(a: &Expr, b: &Expr, strip_casts: bool) -> bool {
    if unwrap_operand(a, strip_casts) == unwrap_operand(b, strip_casts) {
        return true;
    }
    let (Some((aop, al, ar)), Some((bop, bl, br))) = (
        canonical_comparison(a, strip_casts),
        canonical_comparison(b, strip_casts),
    ) else {
        return false;
    };
    if aop != bop {
        return false;
    }
    match aop {
        ComparisonOp::Eq
        | ComparisonOp::NotEq
        | ComparisonOp::IsDistinctFrom
        | ComparisonOp::IsNotDistinctFrom => (al == bl && ar == br) || (al == br && ar == bl),
        ComparisonOp::Lt | ComparisonOp::LtEq => al == bl && ar == br,
    }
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
