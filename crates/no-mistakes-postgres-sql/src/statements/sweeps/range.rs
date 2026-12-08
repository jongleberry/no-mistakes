mod columns;

use super::conjuncts;
use super::page::select_and_order;
use crate::idents::{ident_key, object_name_ident, object_name_key, unwrap_expr};
use crate::statements::SqlRangeSweepFact;
use columns::collect_order_columns;
use sqlparser::ast::{BinaryOperator, Expr, Query, Spanned, TableFactor, UnaryOperator};

/// Collect range-compared WHERE columns and ORDER BY columns for each base table in a
/// limited or cursor-driven query.
pub(super) fn collect_query(
    query: &Query,
    ctes: &[String],
    recovered_placeholder_positions: &[(u32, u32)],
    out: &mut Vec<SqlRangeSweepFact>,
) {
    let Some((select, order)) = select_and_order(query) else {
        return;
    };
    let allow_bare = select.from.len() == 1 && select.from[0].joins.is_empty();
    let relations = select.from.iter().flat_map(|from| {
        std::iter::once(&from.relation).chain(from.joins.iter().map(|join| &join.relation))
    });
    for relation in relations {
        let TableFactor::Table {
            name,
            alias,
            args: None,
            sample: None,
            ..
        } = relation
        else {
            continue;
        };
        let table = object_name_key(name);
        if name.0.len() == 1 && ctes.contains(&table) {
            continue;
        }
        let mut names: Vec<String> = object_name_ident(name).map(ident_key).into_iter().collect();
        names.extend(alias.as_ref().map(|alias| ident_key(&alias.name)));
        let mut range_columns = Vec::new();
        if let Some(selection) = &select.selection {
            walk_selection(
                selection,
                &names,
                allow_bare,
                recovered_placeholder_positions,
                &mut range_columns,
            );
        }
        range_columns.sort();
        range_columns.dedup();
        let mut order_columns = order
            .map(|order| {
                collect_order_columns(
                    order,
                    select,
                    &names,
                    allow_bare,
                    recovered_placeholder_positions,
                )
            })
            .unwrap_or_default();
        order_columns.sort();
        order_columns.dedup();
        if range_columns.is_empty() && order_columns.is_empty() {
            continue;
        }
        let at = name.span().start;
        out.push(SqlRangeSweepFact {
            line: (at.line as usize).max(1),
            column: (at.column as usize).max(1),
            table,
            range_columns,
            order_columns,
        });
    }
}

fn table_column(
    expr: &Expr,
    names: &[String],
    allow_bare: bool,
    recovered_placeholder_positions: &[(u32, u32)],
) -> Option<String> {
    let column = conjuncts::column(expr, names, recovered_placeholder_positions)?;
    if !allow_bare && matches!(unwrap_expr(expr), Expr::Identifier(_)) {
        return None;
    }
    Some(column)
}

fn walk_selection(
    expr: &Expr,
    names: &[String],
    allow_bare: bool,
    recovered_placeholder_positions: &[(u32, u32)],
    out: &mut Vec<String>,
) {
    match unwrap_expr(expr) {
        Expr::UnaryOp {
            op: UnaryOperator::Not,
            expr,
        } => walk_selection(
            expr,
            names,
            allow_bare,
            recovered_placeholder_positions,
            out,
        ),
        Expr::BinaryOp {
            op: BinaryOperator::And | BinaryOperator::Or,
            left,
            right,
        } => {
            walk_selection(
                left,
                names,
                allow_bare,
                recovered_placeholder_positions,
                out,
            );
            walk_selection(
                right,
                names,
                allow_bare,
                recovered_placeholder_positions,
                out,
            );
        }
        Expr::BinaryOp {
            op:
                BinaryOperator::Gt | BinaryOperator::GtEq | BinaryOperator::Lt | BinaryOperator::LtEq,
            left,
            right,
        } => {
            collect_operand_columns(
                left,
                names,
                allow_bare,
                recovered_placeholder_positions,
                out,
            );
            collect_operand_columns(
                right,
                names,
                allow_bare,
                recovered_placeholder_positions,
                out,
            );
        }
        Expr::Between { expr, .. } => {
            collect_operand_columns(
                expr,
                names,
                allow_bare,
                recovered_placeholder_positions,
                out,
            );
        }
        _ => {}
    }
}

fn collect_operand_columns(
    expr: &Expr,
    names: &[String],
    allow_bare: bool,
    recovered_placeholder_positions: &[(u32, u32)],
    out: &mut Vec<String>,
) {
    match unwrap_expr(expr) {
        Expr::Tuple(items) => {
            for item in items {
                collect_operand_columns(
                    item,
                    names,
                    allow_bare,
                    recovered_placeholder_positions,
                    out,
                );
            }
        }
        other => {
            if let Some(col) =
                table_column(other, names, allow_bare, recovered_placeholder_positions)
            {
                out.push(col);
            }
        }
    }
}
