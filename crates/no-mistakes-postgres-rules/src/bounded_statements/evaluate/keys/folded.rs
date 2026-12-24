//! What equality on `lower(col)`, and on the other recognized functions, says about `col`.
//! See plugins/no-mistakes/skills/no-mistakes/references/rules/postgres-bounded-statements-proof.md.
use super::implied::{bare_column, function_argument, source_column, text_family_column};
use no_mistakes_postgres_engine::statements::{SqlBoundItem, SqlBoundPin};
use no_mistakes_postgres_engine::CatalogTable;
use no_mistakes_postgres_sql::bound_expr::{canonical_bound_expr, conjuncts_of};
use no_mistakes_postgres_sql::idents::unwrap_expr;
use sqlparser::ast::{BinaryOperator, CastKind, DataType, Expr, TableConstraint};
use sqlparser::{dialect::PostgreSqlDialect, parser::Parser, tokenizer::Token};

/// The physical column that each pin of `item` fixes.
pub(super) fn pinned_columns(item: &SqlBoundItem, table: &CatalogTable) -> Vec<Option<String>> {
    item.pins
        .iter()
        .map(|pin| match &pin.expression {
            None => Some(pin.column.clone()),
            // A positional alias can give one column the name of another.
            Some(_) if !item.column_aliases.is_empty() => None,
            Some(expression) => stored_folded(expression, table),
        })
        .collect()
}

/// `lower(col)` equals `col` when a validated `CHECK (col = lower(col))` holds for each row.
/// A null `col` passes the check, but then `lower(col)` is null too.
fn stored_folded(expression: &Expr, table: &CatalogTable) -> Option<String> {
    let (function, column) = folded(expression, table)?;
    table
        .check_constraints
        .iter()
        .filter(|check| check.validated)
        .filter_map(|check| check_conjuncts(&check.definition))
        .flatten()
        .any(|conjunct| {
            let Expr::BinaryOp {
                left,
                op: BinaryOperator::Eq,
                right,
            } = &conjunct
            else {
                return false;
            };
            [(left, right), (right, left)]
                .into_iter()
                .any(|(raw, call)| {
                    text_column(raw, table).as_ref() == Some(&column)
                        && folded(call, table).as_ref() == Some(&(function.clone(), column.clone()))
                })
        })
        .then_some(column)
}

fn check_conjuncts(definition: &str) -> Option<Vec<Expr>> {
    let mut parser = Parser::new(&PostgreSqlDialect {})
        .try_with_sql(definition)
        .ok()?;
    let Ok(Some(TableConstraint::Check(check))) = parser.parse_optional_table_constraint() else {
        return None;
    };
    if parser.peek_token().token != Token::EOF || check.enforced == Some(false) {
        return None;
    }
    let mut conjuncts = Vec::new();
    conjuncts_of(&canonical_bound_expr(&check.expr), &mut conjuncts);
    Some(conjuncts)
}

/// Whether this pin's equality can only hold for a row whose `column` is not null.
pub(super) fn rejects_null(pin: &SqlBoundPin, column: &str, table: &CatalogTable) -> bool {
    if pin.null_safe {
        return false;
    }
    match &pin.expression {
        None => !pin.unqualified_candidate && pin.column == column,
        Some(expression) => source_column(expression, table)
            .or_else(|| folded(expression, table).map(|(_, argument)| argument))
            .is_some_and(|argument| argument == column),
    }
}

/// The recognized function and its text column, also as PostgreSQL stores it for `varchar`:
/// `lower((col)::text)`.
fn folded(expression: &Expr, table: &CatalogTable) -> Option<(String, String)> {
    let Expr::Function(function) = unwrap_expr(expression) else {
        return None;
    };
    let (name, argument) = function_argument(function)?;
    Some((name, text_column(argument, table)?))
}

/// A bare text column, or its cast to `text`. A cast to `varchar(n)` can change the value.
fn text_column(expression: &Expr, table: &CatalogTable) -> Option<String> {
    let inner = match unwrap_expr(expression) {
        Expr::Cast {
            kind: CastKind::Cast | CastKind::DoubleColon,
            expr,
            data_type: DataType::Text,
            format: None,
        } => expr,
        other => other,
    };
    bare_column(inner).filter(|column| text_family_column(table, column))
}

#[cfg(test)]
#[path = "folded_tests.rs"]
mod tests;
