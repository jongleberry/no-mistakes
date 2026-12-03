use super::{expressions, intersects};
use crate::schema_state::SchemaIndex;
use std::collections::{BTreeMap, BTreeSet};

pub(super) fn drop_for_columns(
    indexes: &mut BTreeMap<String, SchemaIndex>,
    removed: &BTreeSet<String>,
    cascade: bool,
) -> Vec<Vec<String>> {
    let mut keys = Vec::new();
    indexes.retain(|_, index| {
        if !index_references(index, removed) {
            return true;
        }
        if cascade {
            keys.extend(referenced_key_columns(index));
        }
        false
    });
    keys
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
