mod bound;
mod occurrence;
pub(super) use occurrence::{has_join_equality, reads_local_column, reads_probe_row};
use occurrence::{key, occurrence};

use super::super::select::uses::{columns::bare, scope::BaseRel};
use super::super::value::PlaceholderPositions;
use super::super::{SqlCorrelation, SqlTransformedColumnProbeFact as Probe};
use super::scope::{base_relations, correlation, owner, push_factor, qualifier};
use sqlparser::ast::{BinaryOperator as Op, Expr, InTarget, JoinOperator, TableWithJoins};

pub(super) struct Anchor {
    occurrence: String,
    probe: Probe,
    correlated: Option<SqlCorrelation>,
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
        } if bound::inspect(low, occurrence(rels, expr), rels, positions).independent => {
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
    let correlated = correlation(other, rels, outer, positions);
    let join_equality = if correlated.is_some() {
        join_equality
    } else {
        let bound = bound::inspect(other, Some(occurrence), rels, positions);
        if !bound.independent {
            return;
        }
        join_equality && !bound.reads_whole_row
    };
    let (table, candidate_tables) = owner(rels, qualifier(expr).as_deref());
    out.push(Anchor {
        occurrence: occurrence.to_string(),
        correlated,
        join_equality,
        probe: Probe {
            table,
            column,
            candidate_tables,
        },
    });
}

pub(super) fn for_column(
    anchors: &[Anchor],
    rels: &[BaseRel],
    expr: &Expr,
    comparison: bool,
) -> Vec<(Probe, Option<SqlCorrelation>)> {
    let Some(occurrence) = occurrence(rels, expr) else {
        return Vec::new();
    };
    anchors
        .iter()
        .filter(|anchor| anchor.occurrence == occurrence)
        // Wrapped comparisons already carry their own column evidence.
        .map(|anchor| {
            (
                anchor.probe.clone(),
                if comparison && matches!(anchor.correlated, Some(SqlCorrelation::Column(_))) {
                    None
                } else {
                    anchor.correlated.clone()
                },
            )
        })
        .collect()
}
