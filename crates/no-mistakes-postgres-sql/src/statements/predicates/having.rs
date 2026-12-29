//! PostgreSQL considers each top-level HAVING conjunct separately for pushdown.
use crate::erased_visit_fn::visit_expressions;
use crate::idents::{catalog_object_name, ident_key, unwrap_expr};
use crate::statement_facts::index_filter::IndexFilter;
use crate::statements::{
    bounds,
    value::{is_placeholder_ident_at, PlaceholderPositions},
    value_form,
};
use sqlparser::ast::{BinaryOperator, Expr, GroupByExpr, Ident, Select, TableWithJoins};
use std::ops::ControlFlow;

#[derive(Default)]
pub(in crate::statements) struct Filters<'a> {
    conditions: Vec<&'a Expr>,
    uncertain: bool,
}

impl<'a> Filters<'a> {
    pub(in crate::statements) fn any(&self) -> bool {
        self.uncertain || !self.conditions.is_empty()
    }

    pub(super) fn index_filter(
        &self,
        selection: Option<&Expr>,
        tables: &[TableWithJoins],
        positions: PlaceholderPositions<'_>,
    ) -> Option<IndexFilter> {
        IndexFilter::collect(
            selection,
            tables,
            positions,
            &self.conditions,
            self.uncertain,
        )
    }

    fn collect(&mut self, expr: &'a Expr, keys: &[Expr], positions: PlaceholderPositions<'_>) {
        if let Expr::BinaryOp {
            left,
            op: BinaryOperator::And,
            right,
        } = unwrap_expr(expr)
        {
            self.collect(left, keys, positions);
            self.collect(right, keys, positions);
            return;
        }
        match classify(expr, keys, positions) {
            Placement::Scan => self.conditions.push(expr),
            Placement::Unknown => self.uncertain = true,
            Placement::Group => {}
        }
    }
}

enum Placement {
    Scan,
    Group,
    Unknown,
}

fn classify(expr: &Expr, keys: &[Expr], positions: PlaceholderPositions<'_>) -> Placement {
    let mut uncertain = false;
    let mut column = false;
    let result = visit_expressions(expr, |node| {
        if value_form::is_subquery_value(node) {
            // The subquery has its own column and aggregate scope.
            return ControlFlow::Break(Placement::Unknown);
        }
        if let Expr::Function(f) = node {
            if bounds::is_aggregate(&f.name) {
                return ControlFlow::Break(Placement::Group);
            }
            let name = catalog_object_name(&f.name).unwrap_or_default();
            match name.strip_prefix("pg_catalog.").unwrap_or(&name) {
                "random" | "clock_timestamp" | "nextval" | "gen_random_uuid" | "grouping" => {
                    return ControlFlow::Break(Placement::Group)
                }
                "now"
                | "transaction_timestamp"
                | "statement_timestamp"
                | "current_timestamp"
                | "lower"
                | "upper"
                | "abs" => {}
                _ => uncertain = true,
            }
        }
        if matches!(node, Expr::Identifier(id) if is_placeholder_ident_at(id, positions)) {
            return ControlFlow::Continue(());
        }
        if let Some(id) = column_name(node) {
            column = true;
            if !required(keys, id) {
                if named(keys, id) {
                    return ControlFlow::Break(Placement::Group);
                }
                // An ordinal or output alias may stand for this column.
                uncertain = true;
            }
        }
        ControlFlow::Continue(())
    });
    match result {
        ControlFlow::Break(placement) => placement,
        ControlFlow::Continue(()) if !column => Placement::Group,
        ControlFlow::Continue(()) if uncertain => Placement::Unknown,
        ControlFlow::Continue(()) => Placement::Scan,
    }
}

// An unrelated grouping set says nothing about an unresolved ordinal or alias.
fn named(keys: &[Expr], column: &Ident) -> bool {
    keys.iter().any(|key| match unwrap_expr(key) {
        Expr::GroupingSets(sets) | Expr::Cube(sets) | Expr::Rollup(sets) => {
            sets.iter().any(|set| named(set, column))
        }
        Expr::Tuple(items) => named(items, column),
        expr => column_name(expr).is_some_and(|id| ident_key(id) == ident_key(column)),
    })
}

pub(in crate::statements) fn scan_filters<'a>(
    select: &'a Select,
    positions: PlaceholderPositions<'_>,
) -> Filters<'a> {
    let mut filters = Filters::default();
    if let (Some(expr), GroupByExpr::Expressions(keys, _)) = (&select.having, &select.group_by) {
        if !keys.is_empty() {
            filters.collect(expr, keys, positions);
        }
    }
    filters
}

fn column_name(expr: &Expr) -> Option<&Ident> {
    match expr {
        Expr::Identifier(id) => Some(id),
        Expr::CompoundIdentifier(parts) => parts.last(),
        _ => None,
    }
}

// ROLLUP and CUBE include the empty set. A separate grouping key can
// still guarantee the column in every output group.
fn required(keys: &[Expr], column: &Ident) -> bool {
    keys.iter().any(|key| match unwrap_expr(key) {
        Expr::GroupingSets(sets) => sets.iter().all(|set| required(set, column)),
        Expr::Tuple(items) => required(items, column),
        expr => column_name(expr).is_some_and(|id| ident_key(id) == ident_key(column)),
    })
}
