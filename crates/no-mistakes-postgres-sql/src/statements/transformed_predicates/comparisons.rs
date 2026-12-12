use super::scope::{matches_qualifier, qualifier};
use super::{Clause, PlaceholderPositions};
use crate::statements::select::uses::{columns::bare, scope::BaseRel};
use crate::statements::SqlTransformedColumnProbeFact as Probe;
use crate::statements::SqlTransformedColumnUseFact;
use sqlparser::ast::{BinaryOperator as Op, Expr, InTarget, Spanned, UnaryOperator};
use std::{ops::ControlFlow, sync::Arc};

pub(super) fn collect(
    predicate: &Expr,
    clause: Clause,
    scopes: (&[BaseRel], &[BaseRel], Option<&std::ops::Range<usize>>),
    anchors: &[super::anchors::Anchor],
    positions: PlaceholderPositions<'_>,
    out: &mut Vec<SqlTransformedColumnUseFact>,
) {
    match predicate {
        Expr::Nested(inner)
        | Expr::UnaryOp {
            op: UnaryOperator::Not,
            expr: inner,
        } => collect(inner, clause, scopes, anchors, positions, out),
        Expr::BinaryOp {
            left,
            op: Op::And | Op::Or,
            right,
        } => {
            collect(left, clause, scopes, anchors, positions, out);
            collect(right, clause, scopes, anchors, positions, out);
        }
        Expr::BinaryOp {
            left,
            op: Op::Eq | Op::Lt | Op::LtEq | Op::Gt | Op::GtEq,
            right,
        } => {
            let Some((left_owner, mut left)) =
                operand(left, clause, (scopes.0, scopes.1), anchors, positions)
            else {
                return;
            };
            let Some((right_owner, mut right)) =
                operand(right, clause, (scopes.0, scopes.1), anchors, positions)
            else {
                return;
            };
            if left_owner != right_owner && !(left_owner.0 && right_owner.0) {
                left.index_operand =
                    !left_owner.0 && scopes.2.is_none_or(|range| range.contains(&left_owner.1));
                right.index_operand =
                    !right_owner.0 && scopes.2.is_none_or(|range| range.contains(&right_owner.1));
                left.comparison_peer = Some(Box::new(right));
                out.push(left);
            }
        }
        _ => {}
    }
}

fn operand(
    mut expression: &Expr,
    clause: Clause,
    scopes: (&[BaseRel], &[BaseRel]),
    anchors: &[super::anchors::Anchor],
    positions: PlaceholderPositions<'_>,
) -> Option<((bool, usize), SqlTransformedColumnUseFact)> {
    while let Expr::Nested(inner) = expression {
        expression = inner;
    }
    if !matches!(
        expression,
        Expr::Function(_)
            | Expr::Cast { .. }
            | Expr::Case { .. }
            | Expr::UnaryOp { .. }
            | Expr::BinaryOp {
                op: Op::Plus | Op::Minus | Op::Multiply | Op::Divide | Op::Modulo,
                ..
            }
    ) {
        return None;
    }
    let (relations, outer) = scopes;
    let mut references = Vec::new();
    let mut bare_anchors = None;
    let mut relation = None;
    let complete = crate::erased_visit_fn::visit_expressions(expression, |expr| {
        if matches!(
            expr,
            Expr::Subquery(_)
                | Expr::Exists { .. }
                | Expr::In {
                    target: InTarget::Subquery(_),
                    ..
                }
        ) {
            return ControlFlow::Break(());
        }
        if let Some((_, column)) = bare(expr, positions) {
            let Some(qualifier) = qualifier(expr) else {
                return ControlFlow::Break(());
            };
            let Some((identity, table)) = resolve_qualifier(relations, outer, &qualifier) else {
                return ControlFlow::Break(());
            };
            if relation.is_some_and(|prior| prior != identity) {
                return ControlFlow::Break(());
            }
            relation = Some(identity);
            bare_anchors
                .get_or_insert_with(|| super::anchors::for_column(anchors, relations, expr, true));
            references.push(Probe {
                table: table.to_string(),
                column,
                candidate_tables: None,
            });
        }
        ControlFlow::Continue(())
    });
    if complete.is_break() {
        return None;
    }
    let first = references.first()?;
    let at = expression.span().start;
    Some((
        relation?,
        SqlTransformedColumnUseFact {
            table: first.table.clone(),
            column: first.column.clone(),
            candidate_tables: first.candidate_tables.clone(),
            clause,
            line: at.line.max(1) as usize,
            column_position: at.column.max(1) as usize,
            transformation: "comparison".into(),
            expression: Arc::new(expression.clone()),
            outer_join_residual: false,
            index_operand: true,
            expression_single_relation: true,
            expression_relations: Arc::new(references),
            expression_site: (at.line.max(1) as usize, at.column.max(1) as usize),
            bare_anchors: bare_anchors?,
            driving_probe: None,
            driving_probe_reads_target: false,
            driving_probe_anchored: false,
            comparison_peer: None,
        },
    ))
}

fn resolve_qualifier<'a>(
    local: &'a [BaseRel],
    outer: &'a [BaseRel],
    qualifier: &str,
) -> Option<((bool, usize), &'a str)> {
    for (is_outer, relations) in [(false, local), (true, outer)] {
        let mut matches = relations
            .iter()
            .enumerate()
            .filter(|(_, relation)| matches_qualifier(relation, qualifier));
        if let Some((index, relation)) = matches.next() {
            return (!relation.unknown && matches.next().is_none())
                .then_some(((is_outer, index), relation.table.as_str()));
        }
    }
    None
}
