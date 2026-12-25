//! Collect bare-identifier sites compared via `=`, `IN`, or `IS NOT DISTINCT FROM`
//! against a column or expression of a base relation.
use super::super::super::value::{is_placeholder_ident_at, PlaceholderPositions};
use super::{rows, Resolver};
use crate::idents::{unwrap_expr, visit_child_exprs};
use crate::statements::SqlBarePinCandidate;
use sqlparser::ast::{BinaryOperator, Expr, InTarget};
use sqlparser::tokenizer::Location;

pub(in super::super) fn collect(
    expr: &Expr,
    resolver: &Resolver,
    restricted: &[usize],
    positions: PlaceholderPositions<'_>,
    out: &mut Vec<(usize, SqlBarePinCandidate)>,
) {
    let expr = unwrap_expr(expr);
    if let Some(columns) = rows::by_column(expr) {
        for column in &columns {
            collect(column, resolver, restricted, positions, out);
        }
        return;
    }
    match expr {
        Expr::BinaryOp {
            left,
            op: BinaryOperator::And | BinaryOperator::Or,
            right,
        } => {
            collect(left, resolver, restricted, positions, out);
            collect(right, resolver, restricted, positions, out);
        }
        Expr::BinaryOp {
            left,
            op: BinaryOperator::Eq,
            right,
        }
        | Expr::IsNotDistinctFrom(left, right) => {
            for (target, value) in [
                (left.as_ref(), right.as_ref()),
                (right.as_ref(), left.as_ref()),
            ] {
                let mut sites = Vec::new();
                collect_sites(value, positions, &mut sites);
                if !sites.is_empty() {
                    record_target(target, sites, resolver, restricted, out);
                }
            }
        }
        Expr::In {
            expr: target,
            target: InTarget::List(list),
            negated: false,
            ..
        } => {
            let mut sites = Vec::new();
            for value in list {
                collect_sites(value, positions, &mut sites);
            }
            if !sites.is_empty() {
                record_target(target, sites, resolver, restricted, out);
            }
        }
        _ => {}
    }
}

fn collect_sites(expr: &Expr, positions: PlaceholderPositions<'_>, out: &mut Vec<Location>) {
    match unwrap_expr(expr) {
        Expr::Subquery(_) | Expr::Exists { .. } => {}
        Expr::Identifier(ident) if !is_placeholder_ident_at(ident, positions) => {
            out.push(ident.span.start);
        }
        other => visit_child_exprs(other, &mut |child| collect_sites(child, positions, out)),
    }
}

fn record_target(
    target: &Expr,
    sites: Vec<Location>,
    resolver: &Resolver,
    restricted: &[usize],
    out: &mut Vec<(usize, SqlBarePinCandidate)>,
) {
    if let Some((item, column)) = resolver.column(target) {
        if restricted.contains(&item) && resolver.is_table(item) {
            out.push((
                item,
                SqlBarePinCandidate {
                    column,
                    unqualified_candidate: false,
                    expression: None,
                    sites,
                },
            ));
        }
    } else if let Some(column) = resolver.candidate_column(target) {
        for &item in restricted {
            if resolver.is_table(item) {
                out.push((
                    item,
                    SqlBarePinCandidate {
                        column: column.clone(),
                        unqualified_candidate: true,
                        expression: None,
                        sites: sites.clone(),
                    },
                ));
            }
        }
    } else {
        for &item in restricted {
            if resolver.is_table(item) {
                if let Some(expression) = resolver.canonical_for_item(target, item) {
                    out.push((
                        item,
                        SqlBarePinCandidate {
                            column: String::new(),
                            unqualified_candidate: false,
                            expression: Some(expression),
                            sites: sites.clone(),
                        },
                    ));
                }
            }
        }
    }
}
