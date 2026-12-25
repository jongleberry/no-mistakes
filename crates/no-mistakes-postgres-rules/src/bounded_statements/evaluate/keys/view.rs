//! Pin evidence for a view whose definition projects a base primary key.
use super::super::view_key::{view_key, ViewKey};
use super::folded::stored_folded;
use super::Keys;
use no_mistakes_postgres_engine::statements::{SqlBarePinCandidate, SqlBoundItem, SqlPinSource};
use no_mistakes_postgres_engine::{CatalogTable, SchemaCatalog};
use no_mistakes_postgres_sql::erased_visit_fn::visit_expressions_mut;
use no_mistakes_postgres_sql::idents::ident_key;
use sqlparser::ast::{Expr, Ident};
use std::collections::BTreeMap;
use std::ops::ControlFlow;

pub(super) fn keys_for(
    item: &SqlBoundItem,
    item_index: usize,
    owners: &BTreeMap<String, usize>,
    subqueries: &[Option<super::super::Evaluation>],
    arrays: &[bool],
    catalog: &SchemaCatalog,
    name: &str,
) -> Keys {
    let Some(key) = view_key(catalog, name) else {
        return Vec::new();
    };
    if !item.column_aliases.is_empty() {
        return Vec::new();
    }
    let columns = pinned_columns(item, &key, catalog);
    let sources: Vec<_> = item
        .pins
        .iter()
        .enumerate()
        .map(|(index, pin)| {
            if !arrays[index]
                || super::super::may_read_outer(&pin.reads, catalog)
                || super::super::qualified::reads_outer(&pin.qualified_reads, catalog)
            {
                return None;
            }
            match &pin.source {
                SqlPinSource::Value => Some(Vec::new()),
                SqlPinSource::Items(items) | SqlPinSource::Array { items, .. } => {
                    Some(items.clone())
                }
                SqlPinSource::Query(_) => subqueries[index]
                    .as_ref()
                    .filter(|query| query.bounded)
                    .map(|_| Vec::new()),
                SqlPinSource::ArrayQuery(query) => subqueries[index]
                    .as_ref()
                    .filter(|evaluation| {
                        evaluation.bounded && super::super::scalar_output::single(query, catalog)
                    })
                    .map(|_| Vec::new()),
                SqlPinSource::StoredArray(_) | SqlPinSource::ReadQuery(_) => None,
            }
        })
        .collect();
    (0..item.pin_alternatives.max(1))
        .map(|alternative| {
            vec![key
                .visible
                .iter()
                .map(|column| {
                    item.pins
                        .iter()
                        .zip(&sources)
                        .zip(&columns)
                        .filter_map(|((pin, source), pinned)| {
                            (names(pinned, column)
                                && pin.alternative.is_none_or(|branch| branch == alternative)
                                && (!pin.unqualified_candidate
                                    || owners.get(&pin.column) == Some(&item_index)))
                            .then(|| source.clone())
                            .flatten()
                        })
                        .collect()
                })
                .collect()]
        })
        .collect()
}

/// Which pins fix a key column of the view.
pub(super) fn key_pins(item: &SqlBoundItem, name: &str, catalog: &SchemaCatalog) -> Vec<bool> {
    let Some(key) = view_key(catalog, name).filter(|_| item.column_aliases.is_empty()) else {
        return vec![false; item.pins.len()];
    };
    pinned_columns(item, &key, catalog)
        .iter()
        .map(|pinned| key.visible.iter().any(|column| names(pinned, column)))
        .collect()
}

pub(super) fn candidate_fixes_key(
    item: &SqlBoundItem,
    name: &str,
    candidate: &SqlBarePinCandidate,
    catalog: &SchemaCatalog,
) -> bool {
    let Some(key) = view_key(catalog, name).filter(|_| item.column_aliases.is_empty()) else {
        return false;
    };
    let pinned = match &candidate.expression {
        None => Some(candidate.column.clone()),
        Some(expression) => catalog
            .bounded_relation(&key.base)
            .and_then(|base| folded_key_column(expression, &key, base)),
    };
    key.visible.iter().any(|column| names(&pinned, column))
}

fn names(pinned: &Option<String>, column: &str) -> bool {
    pinned
        .as_ref()
        .is_some_and(|pinned| pinned.eq_ignore_ascii_case(column))
}

/// The view column that each pin fixes. A `CHECK` of the base table folds its key columns.
fn pinned_columns(
    item: &SqlBoundItem,
    key: &ViewKey,
    catalog: &SchemaCatalog,
) -> Vec<Option<String>> {
    let base = catalog.bounded_relation(&key.base);
    item.pins
        .iter()
        .map(|pin| match &pin.expression {
            None => Some(pin.column.clone()),
            Some(expression) => folded_key_column(expression, key, base?),
        })
        .collect()
}

fn folded_key_column(expression: &Expr, key: &ViewKey, base: &CatalogTable) -> Option<String> {
    let mut on_base = expression.clone();
    let renamed: ControlFlow<()> = visit_expressions_mut(&mut on_base, |expr| {
        if let Expr::Identifier(ident) = expr {
            let name = ident_key(ident);
            let Some(index) = key.visible.iter().position(|column| *column == name) else {
                return ControlFlow::Break(());
            };
            *ident = Ident::with_quote('"', &key.physical[index]);
        }
        ControlFlow::Continue(())
    });
    let physical = renamed
        .is_continue()
        .then(|| stored_folded(&on_base, base))??;
    let index = key.physical.iter().position(|column| *column == physical)?;
    Some(key.visible[index].clone())
}
