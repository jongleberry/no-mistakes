use super::{
    alias_case, alias_coalesce, alias_sql, compile::Compiled, findings::RawColumn, types::Policy,
};
use no_mistakes_postgres_engine::{CatalogCheck, CatalogColumn, CatalogTable, SchemaCatalog};
use no_mistakes_postgres_sql::parse_postgres_expression;
use sqlparser::ast::{BinaryOperator, Expr, Ident};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum AliasCheck {
    Matched,
    Mismatch(Option<String>),
}

pub(super) fn check_aliases(
    compiled: &Compiled,
    catalog: &SchemaCatalog,
    raw: &BTreeMap<String, RawColumn>,
) -> (BTreeSet<String>, BTreeMap<String, Option<String>>) {
    let mut shaped = BTreeSet::new();
    let mut mismatches = BTreeMap::new();
    for (object, column) in raw {
        if !matches!(column.policy, Policy::Identifier(_))
            || !compiled.aliases.iter().any(|e| e.matches_object(object))
        {
            continue;
        }
        let result = catalog
            .logical_tables()
            .find(|table| table.name == column.table)
            .map_or(AliasCheck::Mismatch(None), |table| {
                check_alias(Some(catalog), table, &column.column)
            });
        match result {
            AliasCheck::Matched => {
                shaped.insert(object.clone());
            }
            AliasCheck::Mismatch(detail) => {
                mismatches.insert(object.clone(), detail);
            }
        }
    }
    (shaped, mismatches)
}

pub(super) fn check_alias(
    catalog: Option<&SchemaCatalog>,
    table: &CatalogTable,
    column: &str,
) -> AliasCheck {
    let Some(found) = find_column(table, column) else {
        return AliasCheck::Mismatch(None);
    };
    let name = found.name.as_str();
    let generated = found.generated_expression.as_deref();
    let default = found.default_expression.as_deref();
    if expression_is_alias(table, generated)
        || expression_is_alias(table, default)
        || table
            .check_constraints
            .iter()
            .any(|check| check_is_self_root(table, name, check))
    {
        return AliasCheck::Matched;
    }
    if let Some(expr) = generated.and_then(parse_postgres_expression) {
        let expr = alias_sql::unwrap_nested(&expr);
        if let Some(result) = alias_coalesce::try_check(table, name, expr) {
            return result;
        }
        if let Some(result) = alias_case::try_check(catalog, table, name, expr) {
            return result;
        }
    }
    AliasCheck::Mismatch(None)
}

fn expression_is_alias(table: &CatalogTable, expression: Option<&str>) -> bool {
    let Some(ident) = expression.and_then(single_column_sql) else {
        return false;
    };
    sql_is_primary_key(table, &ident) || sql_is_foreign_key(table, &ident)
}

fn check_is_self_root(table: &CatalogTable, column: &str, check: &CatalogCheck) -> bool {
    let Some(expression) = parse_postgres_expression(&alias_sql::strip_check(&check.definition))
    else {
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
    Some((
        alias_sql::column_ident(left)?,
        alias_sql::column_ident(right)?,
    ))
}

fn single_column_sql(sql: &str) -> Option<Ident> {
    alias_sql::column_ident(&parse_postgres_expression(sql)?)
}

fn find_column<'a>(table: &'a CatalogTable, column: &str) -> Option<&'a CatalogColumn> {
    table.columns.iter().find(|item| item.name == column)
}

pub(super) fn resolve_column<'a>(table: &'a CatalogTable, ident: &Ident) -> Option<&'a str> {
    table
        .columns
        .iter()
        .find(|item| sql_matches_catalog(ident, &item.name))
        .map(|item| item.name.as_str())
}

pub(super) fn is_primary_key(table: &CatalogTable, column: &str) -> bool {
    table
        .primary_key
        .as_ref()
        .is_some_and(|columns| columns.iter().any(|name| name == column))
}

pub(super) fn is_sole_primary_key(table: &CatalogTable, column: &str) -> bool {
    table
        .primary_key
        .as_deref()
        .is_some_and(|columns| columns.len() == 1 && columns[0] == column)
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

pub(super) fn sql_matches_catalog(ident: &Ident, catalog_name: &str) -> bool {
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
