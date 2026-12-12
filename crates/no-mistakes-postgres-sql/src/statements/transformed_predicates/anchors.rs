mod occurrence;
pub(super) use occurrence::{has_join_equality, reads_probe_row};
use occurrence::{key, occurrence};

use super::super::row_variant::is_row_variant;
use super::super::select::uses::{columns::bare, scope::BaseRel};
use super::super::value::PlaceholderPositions;
use super::super::SqlTransformedColumnProbeFact as Probe;
use super::scope::{base_relations, outer_column, owner, push_factor, qualifier};
use crate::erased_visit_fn::visit_expressions;
use sqlparser::ast::{BinaryOperator as Op, Expr, InTarget, JoinOperator, TableWithJoins};
use std::ops::ControlFlow;

pub(super) struct Anchor {
    occurrence: String,
    probe: Probe,
    correlated: bool,
    join_equality: bool,
}

pub(super) fn collect(
    tables: &[&TableWithJoins],
    selection: Option<&Expr>,
    ctes: &[String],
    outer: &[BaseRel],
    positions: PlaceholderPositions<'_>,
) -> Vec<Anchor> {
    let mut out = Vec::new();
    if let Some(expr) = selection {
        conjuncts(
            expr,
            super::Clause::Where,
            (&base_relations(tables, ctes), outer),
            positions,
            &mut out,
        );
    }
    for table in tables {
        let mut visible = Vec::new();
        push_factor(&table.relation, ctes, &mut visible);
        for join in &table.joins {
            let start = visible.len();
            push_factor(&join.relation, ctes, &mut visible);
            if !matches!(
                join.join_operator,
                JoinOperator::Join(_)
                    | JoinOperator::Inner(_)
                    | JoinOperator::Left(_)
                    | JoinOperator::LeftOuter(_)
            ) {
                continue;
            }
            if let Some(expr) = super::super::select::join_expr(&join.join_operator) {
                let mut joined = Vec::new();
                conjuncts(
                    expr,
                    super::Clause::Join,
                    (&visible, outer),
                    positions,
                    &mut joined,
                );
                out.extend(joined.into_iter().filter(|anchor| {
                    visible[start..]
                        .iter()
                        .any(|rel| key(rel) == anchor.occurrence)
                }));
            }
        }
    }
    out
}

fn conjuncts(
    expr: &Expr,
    clause: super::Clause,
    (rels, outer): (&[BaseRel], &[BaseRel]),
    positions: PlaceholderPositions<'_>,
    out: &mut Vec<Anchor>,
) {
    match expr {
        Expr::Nested(inner) => conjuncts(inner, clause, (rels, outer), positions, out),
        Expr::BinaryOp {
            left,
            op: Op::And,
            right,
        } => {
            conjuncts(left, clause, (rels, outer), positions, out);
            conjuncts(right, clause, (rels, outer), positions, out);
        }
        Expr::BinaryOp {
            left,
            op: op @ (Op::Eq | Op::Gt | Op::GtEq | Op::Lt | Op::LtEq),
            right,
        } => {
            let join_equality = clause == super::Clause::Join && *op == Op::Eq;
            let outer = if *op == Op::Eq { outer } else { &[] };
            record(left, right, join_equality, (rels, outer), positions, out);
            record(right, left, join_equality, (rels, outer), positions, out);
        }
        Expr::AnyOp {
            left,
            compare_op: Op::Eq,
            right,
            ..
        } => {
            record(left, right, false, (rels, &[]), positions, out);
        }
        Expr::Between {
            expr,
            negated: false,
            low,
            high,
        } if independent(low, occurrence(rels, expr), rels, positions) => {
            record(expr, high, false, (rels, &[]), positions, out);
        }
        _ => {}
    }
}

fn record(
    expr: &Expr,
    other: &Expr,
    join_equality: bool,
    (rels, outer): (&[BaseRel], &[BaseRel]),
    positions: PlaceholderPositions<'_>,
    out: &mut Vec<Anchor>,
) {
    let Some((_, column)) = bare(expr, positions) else {
        return;
    };
    let Some(occurrence) = occurrence(rels, expr) else {
        return;
    };
    let correlated = outer_column(other, rels, outer, positions);
    if !correlated && !independent(other, Some(occurrence), rels, positions) {
        return;
    }
    let (table, candidate_tables) = owner(rels, qualifier(expr).as_deref());
    out.push(Anchor {
        occurrence: occurrence.to_string(),
        correlated,
        join_equality: join_equality && !correlated,
        probe: Probe {
            table,
            column,
            candidate_tables,
        },
    });
}

fn independent(
    expr: &Expr,
    target: Option<&str>,
    rels: &[BaseRel],
    positions: PlaceholderPositions<'_>,
) -> bool {
    visit_expressions(expr, |child| {
        let unsafe_value = match child {
            Expr::Subquery(_)
            | Expr::Exists { .. }
            | Expr::In {
                target: InTarget::Subquery(_),
                ..
            }
            | Expr::Collate { .. } => true,
            Expr::Function(function) if is_row_variant(&function.name) => true,
            Expr::Identifier(_) | Expr::CompoundIdentifier(_)
                if bare(child, positions).is_some() =>
            {
                occurrence(rels, child).is_none_or(|source| Some(source) == target)
            }
            _ => false,
        };
        if unsafe_value {
            ControlFlow::Break(())
        } else {
            ControlFlow::Continue(())
        }
    })
    .is_continue()
}

pub(super) fn for_column(
    anchors: &[Anchor],
    rels: &[BaseRel],
    expr: &Expr,
    comparison: bool,
) -> Vec<Probe> {
    let Some(occurrence) = occurrence(rels, expr) else {
        return Vec::new();
    };
    anchors
        .iter()
        .filter(|anchor| anchor.occurrence == occurrence && (comparison || !anchor.correlated))
        .map(|anchor| anchor.probe.clone())
        .collect()
}
