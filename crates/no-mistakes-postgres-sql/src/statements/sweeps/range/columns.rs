use super::table_column;
use crate::idents::{ident_key, implicit_output_label};
use sqlparser::ast::{Expr, OrderBy, OrderByKind, Select, SelectItem};
use std::collections::BTreeMap;

pub(super) fn collect_order_columns(
    order: &OrderBy,
    select: &Select,
    names: &[String],
    allow_bare: bool,
    recovered_placeholder_positions: &[(u32, u32)],
) -> Vec<String> {
    let OrderByKind::Expressions(expressions) = &order.kind else {
        return Vec::new();
    };
    let aliases: BTreeMap<String, Option<String>> = select
        .projection
        .iter()
        .filter_map(|item| match item {
            SelectItem::ExprWithAlias { expr, alias } => Some((
                ident_key(alias),
                table_column(expr, names, allow_bare, recovered_placeholder_positions),
            )),
            SelectItem::UnnamedExpr(expr) => implicit_output_label(expr).map(|label| {
                (
                    label,
                    table_column(expr, names, allow_bare, recovered_placeholder_positions),
                )
            }),
            _ => None,
        })
        .collect();
    expressions
        .iter()
        .filter_map(|expression| match &expression.expr {
            Expr::Identifier(ident) => match aliases.get(&ident_key(ident)) {
                Some(underlying) => underlying.clone(),
                None => table_column(
                    &expression.expr,
                    names,
                    allow_bare,
                    recovered_placeholder_positions,
                ),
            },
            other => table_column(other, names, allow_bare, recovered_placeholder_positions),
        })
        .collect()
}
