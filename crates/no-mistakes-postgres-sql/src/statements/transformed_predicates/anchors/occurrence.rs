use super::{bare, owner, qualifier, BaseRel, Expr, PlaceholderPositions};
use crate::erased_visit::VisitErased;
use sqlparser::ast::{Query, Visitor};
use std::ops::ControlFlow;

pub(super) fn key(rel: &BaseRel) -> &str {
    rel.alias.as_deref().unwrap_or(&rel.table)
}

pub(super) fn occurrence<'a>(rels: &'a [BaseRel], expr: &Expr) -> Option<&'a str> {
    let qualifier = qualifier(expr);
    let mut matches = rels.iter().filter(|rel| {
        qualifier.as_deref().map_or(rels.len() == 1, |qualifier| {
            let (table, _) = owner(std::slice::from_ref(*rel), Some(qualifier));
            !table.is_empty()
        })
    });
    match (matches.next(), matches.next()) {
        (Some(rel), None) if !rel.unknown => Some(key(rel)),
        _ => None,
    }
}

pub(in super::super) fn has_join_equality(
    anchors: &[super::Anchor],
    relations: &[BaseRel],
    probe: &Expr,
    column: &str,
) -> bool {
    occurrence(relations, probe).is_some_and(|target| {
        anchors.iter().any(|anchor| {
            anchor.join_equality && anchor.occurrence == target && anchor.probe.column == column
        })
    })
}

pub(in super::super) fn reads_probe_row(
    bound: &Expr,
    probe: &Expr,
    relations: &[BaseRel],
    positions: PlaceholderPositions<'_>,
) -> bool {
    let Some(target) = occurrence(relations, probe) else {
        return false;
    };
    bound
        .visit_erased(&mut ProbeReads {
            target: Some(target),
            relations,
            positions,
            query_depth: 0,
        })
        .is_break()
}

pub(in super::super) fn reads_local_column(
    operand: &Expr,
    relations: &[BaseRel],
    positions: PlaceholderPositions<'_>,
) -> bool {
    operand
        .visit_erased(&mut ProbeReads {
            target: None,
            relations,
            positions,
            query_depth: 0,
        })
        .is_break()
}

struct ProbeReads<'scope, 'positions> {
    target: Option<&'scope str>,
    relations: &'scope [BaseRel],
    positions: PlaceholderPositions<'positions>,
    query_depth: usize,
}

impl Visitor for ProbeReads<'_, '_> {
    type Break = ();

    fn pre_visit_query(&mut self, _: &Query) -> ControlFlow<()> {
        self.query_depth += 1;
        ControlFlow::Continue(())
    }

    fn post_visit_query(&mut self, _: &Query) -> ControlFlow<()> {
        self.query_depth -= 1;
        ControlFlow::Continue(())
    }

    fn pre_visit_expr(&mut self, expr: &Expr) -> ControlFlow<()> {
        if self.query_depth == 0
            && bare(expr, self.positions).is_some()
            && match self.target {
                Some(target) => occurrence(self.relations, expr) == Some(target),
                // A bare name may fall through to the outer scope in a subquery.
                None => qualifier(expr).is_some() && occurrence(self.relations, expr).is_some(),
            }
        {
            ControlFlow::Break(())
        } else {
            ControlFlow::Continue(())
        }
    }
}
