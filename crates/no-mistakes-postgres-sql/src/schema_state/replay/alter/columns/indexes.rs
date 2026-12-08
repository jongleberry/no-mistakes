use super::expressions;
use crate::schema_state::SchemaIndex;
use std::collections::{BTreeMap, BTreeSet};

pub(super) fn intersects(columns: &[String], removed: &BTreeSet<String>) -> bool {
    columns.iter().any(|column| removed.contains(column))
}

pub(super) fn drop_for_columns(
    indexes: &mut BTreeMap<String, SchemaIndex>,
    removed: &BTreeSet<String>,
    cascade: bool,
) -> (Vec<Vec<String>>, Vec<String>) {
    let mut keys = Vec::new();
    let mut dropped_names = Vec::new();
    indexes.retain(|name, index| {
        if !index_references(index, removed) {
            return true;
        }
        dropped_names.push(name.clone());
        if cascade {
            keys.extend(referenced_key_columns(index));
        }
        false
    });
    (keys, dropped_names)
}

pub(in crate::schema_state::replay::alter) fn referenced_key_columns(
    index: &SchemaIndex,
) -> Option<Vec<String>> {
    if index.unique && index.immediate && index.predicate.is_none() {
        index.keys.iter().map(|key| key.column.clone()).collect()
    } else {
        None
    }
}

fn index_references(index: &SchemaIndex, removed: &BTreeSet<String>) -> bool {
    intersects(&index.include_columns, removed)
        || index.keys.iter().any(|key| {
            key.column
                .as_ref()
                .is_some_and(|column| removed.contains(column))
        })
        || index.ast.as_ref().is_some_and(|ast| {
            removed.iter().any(|column| {
                ast.columns
                    .iter()
                    .any(|key| expressions::references(&key.column.expr, column))
                    || ast
                        .predicate
                        .as_ref()
                        .is_some_and(|expr| expressions::references(expr, column))
            })
        })
}
