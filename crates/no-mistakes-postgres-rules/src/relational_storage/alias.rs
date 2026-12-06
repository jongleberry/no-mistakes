use no_mistakes_postgres_engine::{CatalogCheck, CatalogColumn, CatalogTable};
use no_mistakes_postgres_sql::parse_postgres_expression;
use sqlparser::ast::{BinaryOperator, Expr, Ident};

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
    let Some(ident) = expression.and_then(single_column_sql) else {
        return false;
    };
    sql_is_primary_key(table, &ident) || sql_is_foreign_key(table, &ident)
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
            if matches!(op, BinaryOperator::And) {
                return has_primary_key_equality(table, column, left)
                    || has_primary_key_equality(table, column, right);
            }
            false
        }
        _ => false,
    }
}

fn pairs_column_and_primary_key(
    table: &CatalogTable,
    column: &str,
    left: &Ident,
    right: &Ident,
) -> bool {
    (sql_matches_catalog(left, column) && sql_is_primary_key(table, right))
        || (sql_matches_catalog(right, column) && sql_is_primary_key(table, left))
}

fn equality_names(left: &Expr, right: &Expr) -> Option<(Ident, Ident)> {
    Some((column_ident(left)?, column_ident(right)?))
}

fn single_column_sql(sql: &str) -> Option<Ident> {
    column_ident(&parse_postgres_expression(sql)?)
}

fn column_ident(expression: &Expr) -> Option<Ident> {
    match expression {
        Expr::Nested(inner) => column_ident(inner),
        Expr::Identifier(ident) => Some(ident.clone()),
        Expr::CompoundIdentifier(parts) => parts.last().cloned(),
        _ => None,
    }
}

fn find_column<'a>(table: &'a CatalogTable, column: &str) -> Option<&'a CatalogColumn> {
    table.columns.iter().find(|item| item.name == column)
}

pub(super) fn is_primary_key(table: &CatalogTable, column: &str) -> bool {
    table
        .primary_key
        .as_ref()
        .is_some_and(|columns| columns.iter().any(|name| name == column))
}

pub(super) fn is_foreign_key(table: &CatalogTable, column: &str) -> bool {
    table
        .foreign_keys
        .iter()
        .any(|key| key.columns.iter().any(|name| name == column))
}

fn sql_is_primary_key(table: &CatalogTable, ident: &Ident) -> bool {
    table
        .primary_key
        .as_ref()
        .is_some_and(|columns| columns.iter().any(|name| sql_matches_catalog(ident, name)))
}

fn sql_is_foreign_key(table: &CatalogTable, ident: &Ident) -> bool {
    table.foreign_keys.iter().any(|key| {
        key.columns
            .iter()
            .any(|name| sql_matches_catalog(ident, name))
    })
}

fn sql_matches_catalog(ident: &Ident, catalog_name: &str) -> bool {
    if ident.quote_style.is_some() {
        ident.value == catalog_name
    } else {
        ident.value.to_ascii_lowercase() == catalog_name
    }
}

pub(super) fn is_identity(identity: &Option<String>) -> bool {
    identity.as_ref().is_some_and(|value| {
        matches!(
            value.trim().to_ascii_lowercase().as_str(),
            "a" | "d" | "always" | "by default"
        )
    })
}

fn strip_check(definition: &str) -> String {
    let trimmed = definition.trim();
    let prefix = "check";
    if trimmed
        .get(..prefix.len())
        .is_some_and(|head| head.eq_ignore_ascii_case(prefix))
    {
        let boundary = trimmed[prefix.len()..].chars().next();
        if boundary.is_some_and(|ch| ch.is_whitespace() || ch == '(') {
            return trimmed[prefix.len()..].trim_start().to_string();
        }
    }
    trimmed.to_string()
}
