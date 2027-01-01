use no_mistakes_postgres_sql::idents::{ident_key, object_name_identity, unwrap_expr};
use sqlparser::ast::{Expr, TableFactor};
use std::collections::BTreeMap;

pub(super) fn record_factor(
    factor: &TableFactor,
    non_nullable: &mut BTreeMap<String, (String, String)>,
    counts: &mut BTreeMap<String, usize>,
) {
    if let TableFactor::Table {
        name,
        alias,
        args: None,
        ..
    } = factor
    {
        let full = object_name_identity(name);
        let explicit_alias = alias
            .as_ref()
            .map(|a| ident_key(&a.name))
            .unwrap_or_default();
        let q = if explicit_alias.is_empty() {
            no_mistakes_postgres_sql::idents::relation_suffix_name(&full).to_string()
        } else {
            explicit_alias.clone()
        };
        *counts.entry(q.clone()).or_default() += 1;
        non_nullable.insert(q, (full, explicit_alias));
    }
}

pub(super) fn direct_column(expr: &Expr) -> Option<(Option<String>, String)> {
    match unwrap_expr(expr) {
        Expr::Identifier(id) => Some((None, ident_key(id))),
        Expr::CompoundIdentifier(parts) => match parts.as_slice() {
            [q, col] => Some((Some(ident_key(q)), ident_key(col))),
            _ => None,
        },
        _ => None,
    }
}

pub(super) fn expr_col_name(expr: &Expr) -> String {
    direct_column(expr).map_or_else(String::new, |(_, col)| col)
}

pub(super) fn qualifier_key(raw: &str) -> String {
    if raw.starts_with('"') && raw.ends_with('"') && raw.len() >= 2 {
        raw[1..raw.len() - 1].replace("\"\"", "\"")
    } else {
        raw.to_ascii_lowercase()
    }
}
