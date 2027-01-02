use crate::SchemaCatalog;
use no_mistakes_postgres_sql::idents::{ident_key, object_name_identity, unwrap_expr};
use sqlparser::ast::{Expr, Function, Select, SelectItem, TableFactor};
use std::collections::BTreeMap;
use std::ops::ControlFlow;

pub(super) fn projection_blocks_pushdown(select: &Select, catalog: &SchemaCatalog) -> bool {
    if !select.named_window.is_empty() || select.qualify.is_some() {
        return true;
    }
    select.projection.iter().any(|item| match item {
        SelectItem::UnnamedExpr(expr) | SelectItem::ExprWithAlias { expr, .. } => {
            no_mistakes_postgres_sql::erased_visit_fn::visit_expressions(expr, |child| {
                if let Expr::Function(func) = child {
                    if func.over.is_some()
                        || func.filter.is_some()
                        || !func.within_group.is_empty()
                        || !is_safe_pushdown_scalar_function(func, catalog)
                    {
                        return ControlFlow::Break(());
                    }
                }
                ControlFlow::Continue(())
            })
            .is_break()
        }
        _ => false,
    })
}

fn is_safe_pushdown_scalar_function(func: &Function, catalog: &SchemaCatalog) -> bool {
    let identity = object_name_identity(&func.name);
    let bare = identity.strip_prefix("pg_catalog.").unwrap_or(&identity);
    if matches!(
        bare,
        "coalesce"
            | "nullif"
            | "least"
            | "greatest"
            | "lower"
            | "upper"
            | "btrim"
            | "ltrim"
            | "rtrim"
            | "trim"
            | "length"
            | "char_length"
            | "octet_length"
            | "substr"
            | "substring"
            | "left"
            | "right"
            | "concat"
            | "concat_ws"
            | "replace"
            | "split_part"
            | "abs"
            | "ceil"
            | "ceiling"
            | "floor"
            | "round"
            | "trunc"
            | "ln"
            | "log"
            | "sqrt"
            | "date_trunc"
            | "extract"
            | "to_char"
            | "now"
            | "current_timestamp"
            | "current_date"
            | "localtimestamp"
    ) {
        return true;
    }
    let mut matches = catalog
        .functions()
        .filter(|entry| entry.name == identity || entry.name == bare)
        .peekable();
    matches.peek().is_some()
        && matches.all(|entry| {
            entry.returns_set == Some(false)
                && matches!(entry.volatility.as_str(), "immutable" | "stable")
        })
}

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
