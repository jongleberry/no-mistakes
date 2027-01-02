use super::super::{keys, scalar};
use crate::statements::{SqlBoundItem, SqlBoundItemKind};
use crate::SchemaCatalog;
use no_mistakes_postgres_sql::idents::{ident_key, unwrap_expr};
use sqlparser::ast::{BinaryOperator, Expr};

pub(super) fn mark(
    items: &[SqlBoundItem],
    bounded: &mut [bool],
    functions: &[String],
    catalog: &SchemaCatalog,
) {
    for (index, item) in items.iter().enumerate() {
        if bounded[index] {
            continue;
        }
        let SqlBoundItemKind::Table(name) = &item.kind else {
            continue;
        };
        let Some(table) = catalog.bounded_relation(name) else {
            continue;
        };
        if catalog.has_inheritance_descendants(&table.name) {
            continue;
        }
        if item
            .predicate_conjuncts
            .iter()
            .any(|expr| matches_partial_range(expr, table, &item.predicate_conjuncts, functions))
        {
            bounded[index] = true;
        }
    }
}

fn matches_partial_range(
    expr: &Expr,
    table: &crate::CatalogTable,
    conjuncts: &[Expr],
    functions: &[String],
) -> bool {
    match unwrap_expr(expr) {
        Expr::BinaryOp {
            left,
            op:
                BinaryOperator::Gt | BinaryOperator::GtEq | BinaryOperator::Lt | BinaryOperator::LtEq,
            right,
        } => column_of(left)
            .filter(|_| scalar::scalar(right, functions))
            .or_else(|| column_of(right).filter(|_| scalar::scalar(left, functions)))
            .is_some_and(|col| keys::partial_range_column(table, &col, conjuncts, expr)),
        Expr::Between {
            expr: target,
            negated: false,
            low,
            high,
        } => {
            scalar::scalar(low, functions)
                && scalar::scalar(high, functions)
                && column_of(target)
                    .is_some_and(|col| keys::partial_range_column(table, &col, conjuncts, expr))
        }
        _ => false,
    }
}

fn column_of(expr: &Expr) -> Option<String> {
    match unwrap_expr(expr) {
        Expr::Identifier(id) => Some(ident_key(id)),
        Expr::CompoundIdentifier(parts) => match parts.as_slice() {
            [_, col] => Some(ident_key(col)),
            _ => None,
        },
        _ => None,
    }
}
