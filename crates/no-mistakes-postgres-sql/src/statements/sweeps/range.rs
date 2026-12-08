mod columns;
mod opaque;

use super::page::select_and_order;
use crate::idents::{object_name_identity, object_name_key, unwrap_expr};
use crate::statements::SqlRangeSweepFact;
use columns::{collect_order_columns, RelationRef, SweepTargets};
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
        if name.0.len() == 1 && ctes.contains(&object_name_key(name)) {
            continue;
        }
        let table = object_name_identity(name);
        let rel = RelationRef::from_table(name, alias.as_ref());
        let mut range_columns = Vec::new();
        let mut order_columns = Vec::new();
        let mut unqualified_columns = Vec::new();
        let mut schema_qualified_columns = Vec::new();
        let mut opaque_columns = Vec::new();
        if let Some(selection) = &select.selection {
            let mut targets = SweepTargets {
                qualified: &mut range_columns,
                unqualified: &mut unqualified_columns,
                schema_qualified: &mut schema_qualified_columns,
                opaque: &mut opaque_columns,
            };
            walk_selection(
                selection,
                &rel,
                allow_bare,
                recovered_placeholder_positions,
                &mut targets,
            );
        }
        if let Some(order) = order {
            let mut targets = SweepTargets {
                qualified: &mut order_columns,
                unqualified: &mut unqualified_columns,
                schema_qualified: &mut schema_qualified_columns,
                opaque: &mut opaque_columns,
            };
            collect_order_columns(
                order,
                select,
                &rel,
                allow_bare,
                recovered_placeholder_positions,
                &mut targets,
            );
        }
        for list in [
            &mut range_columns,
            &mut order_columns,
            &mut unqualified_columns,
            &mut opaque_columns,
        ] {
            list.sort();
            list.dedup();
        }
        schema_qualified_columns.sort();
        schema_qualified_columns.dedup();
        if range_columns.is_empty()
            && order_columns.is_empty()
            && unqualified_columns.is_empty()
            && schema_qualified_columns.is_empty()
            && opaque_columns.is_empty()
        {
            continue;
        }
        let at = name.span().start;
        out.push(SqlRangeSweepFact {
            line: (at.line as usize).max(1),
            column: (at.column as usize).max(1),
            table,
            range_columns,
            order_columns,
            unqualified_columns,
            schema_qualified_columns,
            opaque_columns,
            has_column_aliases: alias.as_ref().is_some_and(|a| !a.columns.is_empty()),
        });
    }
}

fn walk_selection(
    expr: &Expr,
    rel: &RelationRef,
    allow_bare: bool,
    recovered_placeholder_positions: &[(u32, u32)],
    targets: &mut SweepTargets<'_>,
) {
    match unwrap_expr(expr) {
        Expr::UnaryOp {
            op: UnaryOperator::Not,
            expr,
        } => walk_selection(
            expr,
            rel,
            allow_bare,
            recovered_placeholder_positions,
            targets,
        ),
        Expr::BinaryOp {
            op: BinaryOperator::And | BinaryOperator::Or,
            left,
            right,
        } => {
            for side in [left, right] {
                walk_selection(
                    side,
                    rel,
                    allow_bare,
                    recovered_placeholder_positions,
                    targets,
                );
            }
        }
        Expr::BinaryOp {
            op:
                BinaryOperator::Gt | BinaryOperator::GtEq | BinaryOperator::Lt | BinaryOperator::LtEq,
            left,
            right,
        } => {
            for side in [left, right] {
                collect_operand_columns(
                    side,
                    rel,
                    allow_bare,
                    recovered_placeholder_positions,
                    targets,
                );
            }
        }
        Expr::Between { expr, .. } => {
            collect_operand_columns(
                expr,
                rel,
                allow_bare,
                recovered_placeholder_positions,
                targets,
            );
        }
        _ => {}
    }
}

fn collect_operand_columns(
    expr: &Expr,
    rel: &RelationRef,
    allow_bare: bool,
    recovered_placeholder_positions: &[(u32, u32)],
    targets: &mut SweepTargets<'_>,
) {
    match unwrap_expr(expr) {
        Expr::Tuple(items) => {
            for item in items {
                collect_operand_columns(
                    item,
                    rel,
                    allow_bare,
                    recovered_placeholder_positions,
                    targets,
                );
            }
        }
        other => targets.push_operand(other, rel, allow_bare, recovered_placeholder_positions),
    }
}
