use super::{keys, ownership, propagation};
use no_mistakes_postgres_engine::statements::{SqlBoundItem, SqlBoundItemKind, SqlPinSource};
use no_mistakes_postgres_engine::SchemaCatalog;
use std::collections::BTreeSet;

pub(in crate::bounded_statements) fn bound(
    items: &mut Vec<SqlBoundItem>,
    bounded: &mut Vec<bool>,
    outer_bounded: &BTreeSet<String>,
    catalog: &SchemaCatalog,
) {
    let synthetic = promote_outer_pins(items, bounded, outer_bounded);
    for item in items.iter_mut() {
        item.pins.retain(|pin| {
            (matches!(pin.source, SqlPinSource::Value)
                || matches!(&pin.source, SqlPinSource::Items(sources) if !sources.is_empty()))
                && pin.column != "ctid"
                && pin.reads.is_empty()
                && pin.qualified_reads.is_empty()
        });
        item.predicate_conjuncts.clear();
        item.alternative_predicates.clear();
        item.nonnull_columns.clear();
        item.strict_nonnull_columns.clear();
        item.rejected_alternatives.clear();
        if !matches!(item.kind, SqlBoundItemKind::Table(_)) {
            item.pins.clear();
        }
    }
    let owners = ownership::owners(items, catalog);
    let views = super::super::view_bounds::ViewBounds::default();
    let mut keys: Vec<_> = items
        .iter()
        .enumerate()
        .map(|(index, item)| {
            keys::prepare(
                items,
                index,
                (&owners, None, None),
                &item.pins.iter().map(|_| None).collect::<Vec<_>>(),
                &vec![true; item.pins.len()],
                catalog,
                &views,
            )
            .0
        })
        .collect();
    // Require a driver per key; see docs/rules/postgres-materialized-view-shape.md.
    for item in &mut keys {
        for alternative in item {
            for key in alternative {
                let drivers = key
                    .iter()
                    .flatten()
                    .filter(|source| !source.is_empty())
                    .cloned()
                    .collect();
                key.push(drivers);
            }
        }
    }
    propagation::bound(&keys, bounded);
    if let Some(driver) = synthetic {
        items.truncate(driver);
        bounded.truncate(driver);
    }
}

fn promote_outer_pins(
    items: &mut Vec<SqlBoundItem>,
    bounded: &mut Vec<bool>,
    outer_bounded: &BTreeSet<String>,
) -> Option<usize> {
    if outer_bounded.is_empty() {
        return None;
    }
    let driver = items.len();
    let mut promoted = false;
    for item in items.iter_mut() {
        if !matches!(item.kind, SqlBoundItemKind::Table(_)) {
            continue;
        }
        for pin in &mut item.pins {
            if !pin.reads.is_empty() || pin.qualified_reads.is_empty() {
                continue;
            }
            if !pin
                .qualified_reads
                .iter()
                .all(|qr| outer_bounded.contains(&qualifier_key(&qr.qualifier)))
            {
                continue;
            }
            pin.qualified_reads.clear();
            match &mut pin.source {
                SqlPinSource::Value => {
                    pin.source = SqlPinSource::Items(vec![driver]);
                    promoted = true;
                }
                SqlPinSource::Items(sources) => {
                    if !sources.contains(&driver) {
                        sources.push(driver);
                    }
                    promoted = true;
                }
                _ => {}
            }
        }
    }
    if !promoted {
        return None;
    }
    items.push(SqlBoundItem {
        kind: SqlBoundItemKind::Other,
        possible_temporary: None,
        alias: None,
        alias_explicit: false,
        column_aliases: Vec::new(),
        line: 0,
        column: 0,
        pins: Vec::new(),
        predicate_conjuncts: Vec::new(),
        pg_catalog_first: false,
        qualified_values: Vec::new(),
        key_schema: None,
        alternative_predicates: Vec::new(),
        nonnull_columns: Vec::new(),
        strict_nonnull_columns: Vec::new(),
        pin_alternatives: 1,
        rejected_alternatives: Vec::new(),
        lateral: false,
        lateral_reads: Vec::new(),
        lateral_qualified_reads: Vec::new(),
        only: false,
        set_operation_arm: false,
    });
    bounded.push(true);
    Some(driver)
}

fn qualifier_key(raw: &str) -> String {
    if raw.starts_with('"') && raw.ends_with('"') && raw.len() >= 2 {
        raw[1..raw.len() - 1].replace("\"\"", "\"")
    } else {
        raw.to_ascii_lowercase()
    }
}
