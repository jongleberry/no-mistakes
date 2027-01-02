use super::{keys, BOUNDED_VIEW_MARKER};
use crate::statements::{
    SqlBoundItem, SqlBoundItemKind, SqlPinSource, SqlRelationPredicateFact, SqlSelectFact,
};
use crate::{CatalogView, SchemaCatalog};
use no_mistakes_postgres_sql::idents::ident_key;
use sqlparser::ast::{GroupByExpr, JoinConstraint, JoinOperator, Query, SelectItem, SetExpr};
use std::collections::{BTreeMap, BTreeSet};

mod columns;
use columns::{direct_column, expr_col_name, projection_blocks_pushdown, record_factor};
use no_mistakes_postgres_sql::sql_names::normalize_identifier;

pub(super) fn pushed_columns_for_item(
    item: &SqlBoundItem,
    bounded: &[bool],
    outer_bounded: &BTreeSet<String>,
) -> BTreeSet<String> {
    let mut pushed = BTreeSet::new();
    let alternatives = item.pin_alternatives.max(1);
    let mut by_col: BTreeMap<String, BTreeSet<Option<usize>>> = BTreeMap::new();
    for pin in &item.pins {
        if !pin.reads.is_empty() || pin.null_safe || pin.unqualified_candidate {
            continue;
        }
        let has_outer_driver = !pin.qualified_reads.is_empty()
            && pin
                .qualified_reads
                .iter()
                .all(|qr| outer_bounded.contains(&normalize_identifier(&qr.qualifier)));
        let has_local_driver = match &pin.source {
            SqlPinSource::Items(sources) => {
                !sources.is_empty()
                    && sources
                        .iter()
                        .all(|idx| bounded.get(*idx).copied().unwrap_or(false))
            }
            SqlPinSource::Value => has_outer_driver,
            _ => false,
        };
        if !has_local_driver || (!has_outer_driver && !pin.qualified_reads.is_empty()) {
            continue;
        }
        by_col
            .entry(pin.column.clone())
            .or_default()
            .insert(pin.alternative);
    }
    for (col, alts) in by_col {
        if alts.contains(&None)
            || (0..alternatives)
                .all(|alt| item.rejected_alternatives.contains(&alt) || alts.contains(&Some(alt)))
        {
            pushed.insert(col);
        }
    }
    pushed
}

pub(super) fn apply_pushed_keys(
    view: &CatalogView,
    query: &Query,
    pushed_cols: &BTreeSet<String>,
    selects: &mut [SqlSelectFact],
    catalog: &SchemaCatalog,
) {
    if view.materialized
        || pushed_cols.is_empty()
        || query.with.is_some()
        || query.limit_clause.is_some()
        || query.fetch.is_some()
    {
        return;
    }
    let SetExpr::Select(select) = &*query.body else {
        return;
    };
    if select.distinct.is_some()
        || select.having.is_some()
        || !matches!(&select.group_by, GroupByExpr::Expressions(items, m)
            if items.is_empty() && m.is_empty())
        || projection_blocks_pushdown(select, catalog)
    {
        return;
    }
    let mut non_nullable: BTreeMap<String, (String, String)> = BTreeMap::new();
    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    for from in &select.from {
        record_factor(&from.relation, &mut non_nullable, &mut counts);
        for join in &from.joins {
            let is_inner = matches!(
                join.join_operator,
                JoinOperator::Join(JoinConstraint::On(_) | JoinConstraint::Using(_))
                    | JoinOperator::Inner(JoinConstraint::On(_) | JoinConstraint::Using(_))
                    | JoinOperator::CrossJoin(_)
            );
            if is_inner {
                record_factor(&join.relation, &mut non_nullable, &mut counts);
            }
        }
    }
    non_nullable.retain(|q, _| counts.get(q) == Some(&1));

    let mut table_cols: BTreeMap<(String, String), BTreeSet<String>> = BTreeMap::new();
    for item in &select.projection {
        let (expr, out_name) = match item {
            SelectItem::ExprWithAlias { expr, alias } => (expr, ident_key(alias)),
            SelectItem::UnnamedExpr(expr) => (expr, expr_col_name(expr)),
            _ => continue,
        };
        if !pushed_cols.contains(&out_name) {
            continue;
        }
        let Some((qual, col)) = direct_column(expr) else {
            continue;
        };
        if let Some(target) = qual.as_ref().and_then(|q| non_nullable.get(q)).or_else(|| {
            if qual.is_none() && non_nullable.len() == 1 {
                non_nullable.values().next()
            } else {
                None
            }
        }) {
            table_cols.entry(target.clone()).or_default().insert(col);
        }
    }
    let start = select.select_token.0.span.start;
    let top_position = (start.line as usize, start.column as usize);
    if top_position == (0, 0) {
        return;
    }
    let mut relations: Vec<&mut SqlRelationPredicateFact> = selects
        .iter_mut()
        .filter(|fact| fact.sql_position == top_position)
        .flat_map(|fact| &mut fact.relations)
        .collect();
    for ((table_name, explicit_alias), cols) in table_cols {
        let Some(table) = catalog.bounded_relation(&table_name) else {
            continue;
        };
        if !keys::unique_key_columns_cover(catalog, table, &cols) {
            continue;
        }
        for relation in &mut relations {
            let rel_alias = relation
                .alias
                .as_deref()
                .map(normalize_identifier)
                .unwrap_or_default();
            if rel_alias == explicit_alias
                && catalog
                    .bounded_relation(&relation.table)
                    .is_some_and(|t| t.name == table.name)
                && !relation
                    .constrained_columns
                    .iter()
                    .any(|c| c == BOUNDED_VIEW_MARKER)
            {
                relation
                    .constrained_columns
                    .push(BOUNDED_VIEW_MARKER.to_owned());
            }
        }
    }
}

pub(super) fn view_target<'a>(
    item: &SqlBoundItem,
    catalog: &'a SchemaCatalog,
) -> Option<&'a CatalogView> {
    let SqlBoundItemKind::Table(name) = &item.kind else {
        return None;
    };
    catalog.view_relation(name).filter(|v| !v.materialized)
}
