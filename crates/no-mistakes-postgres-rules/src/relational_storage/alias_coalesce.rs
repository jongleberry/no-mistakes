use super::alias::{is_foreign_key, resolve_column, AliasCheck};
use super::alias_check::expr_proves_exactly_one;
use super::alias_sql::{column_ident, function_call_name, function_expr_args, strip_check};
use no_mistakes_postgres_engine::CatalogTable;
use no_mistakes_postgres_sql::parse_postgres_expression;
use sqlparser::ast::Expr;
use std::collections::BTreeSet;

pub(super) fn try_check(table: &CatalogTable, column: &str, expr: &Expr) -> Option<AliasCheck> {
    let sources = parse_coalesce_sources(table, column, expr)?;
    Some(check_coalesce_alias(table, &sources))
}

fn parse_coalesce_sources<'a>(
    table: &'a CatalogTable,
    column: &str,
    expr: &Expr,
) -> Option<Vec<&'a str>> {
    let Expr::Function(function) = expr else {
        return None;
    };
    if function_call_name(function).as_deref() != Some("coalesce") {
        return None;
    }
    let args = function_expr_args(function)?;
    if args.len() < 2 {
        return None;
    }
    let mut sources = Vec::with_capacity(args.len());
    let mut seen = BTreeSet::new();
    for arg in args {
        let name = resolve_column(table, &column_ident(arg)?)?;
        if name == column || !seen.insert(name) {
            return None;
        }
        sources.push(name);
    }
    Some(sources)
}

fn check_coalesce_alias(table: &CatalogTable, sources: &[&str]) -> AliasCheck {
    let missing_fks: Vec<&str> = sources
        .iter()
        .copied()
        .filter(|source| !is_foreign_key(table, source))
        .collect();
    let expected: BTreeSet<&str> = sources.iter().copied().collect();
    let (mut has_validated, mut has_unvalidated) = (false, false);
    for check in &table.check_constraints {
        let Some(expr) = parse_postgres_expression(&strip_check(&check.definition)) else {
            continue;
        };
        if expr_proves_exactly_one(table, &expected, &expr) {
            if check.validated {
                has_validated = true;
                break;
            }
            has_unvalidated = true;
        }
    }
    if missing_fks.is_empty() && has_validated {
        return AliasCheck::Matched;
    }
    let mut parts = Vec::new();
    if !missing_fks.is_empty() {
        parts.push(format!(
            "source column(s) {} have no foreign key",
            missing_fks.join(", ")
        ));
    }
    if !has_validated {
        let cols = sources.join(", ");
        let msg = if has_unvalidated {
            format!("the CHECK proving exactly one of ({cols}) is non-null is not validated")
        } else {
            format!("no validated CHECK proves exactly one of ({cols}) is non-null")
        };
        parts.push(msg);
    }
    AliasCheck::Mismatch(Some(format!(
        "COALESCE alias is missing required proofs: {}",
        parts.join(" and ")
    )))
}
