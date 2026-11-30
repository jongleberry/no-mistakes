use crate::codebase::postgres::{
    parse_postgres_expression, CatalogCheck, CatalogColumn, CatalogTable,
};
use sqlparser::ast::{BinaryOperator, Expr};

pub(super) fn alias_matches(table: &CatalogTable, column: &str) -> bool {
    let Some(found) = find_column(table, column) else {
        return false;
    };
    let name = found.name.clone();
    let generated = found.generated_expression.clone();
    let default = found.default_expression.clone();
    expression_is_alias(table, generated.as_deref())
        || expression_is_alias(table, default.as_deref())
        || table
            .check_constraints
            .iter()
            .any(|check| check_is_self_root(table, &name, check))
}

fn expression_is_alias(table: &CatalogTable, expression: Option<&str>) -> bool {
    let Some(name) = expression.and_then(single_column_sql) else {
        return false;
    };
    is_primary_key(table, &name) || is_foreign_key(table, &name)
}

fn check_is_self_root(table: &CatalogTable, column: &str, check: &CatalogCheck) -> bool {
    let Some(expression) = parse_postgres_expression(&strip_check(&check.definition)) else {
        return false;
    };
    has_primary_key_equality(table, column, &expression)
}

fn has_primary_key_equality(table: &CatalogTable, column: &str, expression: &Expr) -> bool {
    match expression {
        Expr::Nested(inner) => has_primary_key_equality(table, column, inner),
        Expr::BinaryOp { left, op, right } => {
            if matches!(op, BinaryOperator::Eq)
                && equality_names(left, right).is_some_and(|(left_name, right_name)| {
                    pairs_column_and_primary_key(table, column, &left_name, &right_name)
                })
            {
                return true;
            }
            has_primary_key_equality(table, column, left)
                || has_primary_key_equality(table, column, right)
        }
        _ => false,
    }
}

fn pairs_column_and_primary_key(
    table: &CatalogTable,
    column: &str,
    left: &str,
    right: &str,
) -> bool {
    (eq_ident(left, column) && is_primary_key(table, right))
        || (eq_ident(right, column) && is_primary_key(table, left))
}

fn equality_names(left: &Expr, right: &Expr) -> Option<(String, String)> {
    Some((column_name(left)?, column_name(right)?))
}

fn single_column_sql(sql: &str) -> Option<String> {
    column_name(&parse_postgres_expression(sql)?)
}

fn column_name(expression: &Expr) -> Option<String> {
    match expression {
        Expr::Nested(inner) => column_name(inner),
        Expr::Identifier(ident) => Some(ident.value.clone()),
        Expr::CompoundIdentifier(parts) => parts.last().map(|ident| ident.value.clone()),
        _ => None,
    }
}

fn find_column<'a>(table: &'a CatalogTable, column: &str) -> Option<&'a CatalogColumn> {
    table
        .columns
        .iter()
        .find(|item| eq_ident(&item.name, column))
}

pub(super) fn is_primary_key(table: &CatalogTable, column: &str) -> bool {
    table
        .primary_key
        .as_ref()
        .is_some_and(|columns| columns.iter().any(|name| eq_ident(name, column)))
}

pub(super) fn is_foreign_key(table: &CatalogTable, column: &str) -> bool {
    table
        .foreign_keys
        .iter()
        .any(|key| key.columns.iter().any(|name| eq_ident(name, column)))
}

pub(super) fn is_identity(identity: &Option<String>) -> bool {
    identity.as_ref().is_some_and(|value| {
        matches!(
            value.trim().to_ascii_lowercase().as_str(),
            "a" | "d" | "always" | "by default"
        )
    })
}

fn eq_ident(left: &str, right: &str) -> bool {
    left.eq_ignore_ascii_case(right)
}

fn strip_check(definition: &str) -> String {
    let trimmed = definition.trim();
    if trimmed.len() >= 5 && trimmed[..5].eq_ignore_ascii_case("check") {
        let boundary = trimmed[5..].chars().next();
        if boundary.is_some_and(|ch| ch.is_whitespace() || ch == '(') {
            return trimmed[5..].trim_start().to_string();
        }
    }
    trimmed.to_string()
}
