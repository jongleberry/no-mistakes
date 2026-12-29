use super::table::Comparison;
mod predicate;
use crate::catalog::names::split_key;
use crate::catalog::snapshot::SnapshotIndex;
use crate::catalog::{bounded::nulls_not_distinct, expression_matches};
use no_mistakes_postgres_sql::{
    idents::pg_quote_ident, SchemaCoverageCategory as Category, SchemaIndex, SchemaRelation,
};

use std::collections::BTreeMap;

mod column_types;
pub(super) use column_types::{matching_column_type, merge_table};

pub(super) fn merge<'a>(
    relation: &SchemaRelation,
    baseline: &mut BTreeMap<String, SnapshotIndex>,
    candidate: &BTreeMap<String, SnapshotIndex>,
    table: Option<&crate::catalog::snapshot::SnapshotTable>,
    column_type: impl Fn(&str) -> Option<(&'a str, bool)>,
    context: &mut Comparison<'_>,
) {
    let inventory_proven = relation.coverage.indexes.is_proven();
    for (name, index) in &relation.indexes {
        let key = pg_quote_ident(name);
        if !inventory_proven && !index.proven {
            match candidate.get(&key) {
                Some(supplied) => {
                    baseline.insert(key, supplied.clone());
                }
                None => {
                    baseline.remove(&key);
                }
            }
            continue;
        }
        let known = baseline.entry(key.clone()).or_insert_with(|| {
            let mut index = crate::catalog::from_state::convert_index(index);
            super::withhold_index_state(&mut index);
            index
        });
        let supplied = candidate.get(&key);
        let Some((supplied, reprinted)) = supplied
            .filter(|supplied| equivalent(index, known, supplied))
            .and_then(|supplied| {
                predicate::compare(
                    index,
                    &supplied.predicate,
                    &column_type,
                    table.map(|t| (relation, t)),
                )
                .map(|reprinted| (supplied, reprinted))
            })
        else {
            context.record(
                ("index", Some(&key)),
                Some(Category::Indexes),
                &index.provenance,
                "structure",
                &Some(shape(known)),
                &supplied.map(shape),
            );
            continue;
        };
        if known
            .attached_partition
            .zip(supplied.attached_partition)
            .is_some_and(|(left, right)| left != right)
        {
            context.record(
                ("index", Some(&key)),
                Some(Category::Indexes),
                &index.provenance,
                "attachedPartition",
                &known.attached_partition,
                &supplied.attached_partition,
            );
            continue;
        }
        // Identical migration text can bind different operators across CREATE.
        // Downstream prefix checks must see the casts that distinguish them.
        if reprinted {
            known.predicate.clone_from(&supplied.predicate);
            known.predicate_ast = None;
            known.predicate_requires_operator_identity = true;
        }
        known.valid = supplied.valid;
        known.ready = supplied.ready;
        known.live = supplied.live.or(known.live);
        known.state_unobserved = false;
        // A legacy supplement can confirm a constraint without reporting liveness.
        // Keep replay proofs separate from the observed index state.
        let preserve_replay = supplied.valid && supplied.ready && supplied.live.is_none();
        known.static_uniqueness &= preserve_replay;
        known.migration_index_proof &= preserve_replay;
        known.migration_lookup_proof &= preserve_replay;
        known.attached_partition = known.attached_partition.or(supplied.attached_partition);
        for (left, right) in known.keys.iter_mut().zip(&supplied.keys) {
            left.ordering_supported = right.ordering_supported.or(left.ordering_supported);
            left.opclass = left.opclass.take().or_else(|| right.opclass.clone());
            left.collation = left.collation.take().or_else(|| right.collation.clone());
        }
    }
    let extra: Vec<_> = candidate
        .iter()
        .filter(|(name, _)| !baseline.contains_key(*name))
        .map(|(name, supplied)| (name.clone(), supplied.clone()))
        .collect();
    for (name, supplied) in extra {
        if inventory_proven {
            context.record(
                ("index", Some(&name)),
                Some(Category::Indexes),
                &relation.provenance,
                "structure",
                &None,
                &Some(shape(&supplied)),
            );
        } else {
            baseline.insert(name, supplied);
        }
    }
}

fn equivalent(index: &SchemaIndex, known: &SnapshotIndex, supplied: &SnapshotIndex) -> bool {
    known.access_method == supplied.access_method
        && known.unique == supplied.unique
        && known.primary == supplied.primary
        && (!(known.unique || known.primary)
            || nulls_not_distinct(&known.definition) == nulls_not_distinct(&supplied.definition))
        && known.constraint_backed == supplied.constraint_backed
        && known
            .immediate
            .zip(supplied.immediate)
            .is_none_or(|(left, right)| left == right)
        && known.include_columns == supplied.include_columns
        && known.keys.len() == supplied.keys.len()
        && known
            .keys
            .iter()
            .zip(&supplied.keys)
            .zip(&index.keys)
            .all(|((left, right), key)| {
                left.column == right.column
                    && (left.column.is_some()
                        || expression_matches(&left.expression, &right.expression, false))
                    && left.descending == right.descending
                    && left.nulls_first == right.nulls_first
                    && same_explicit_identity(left.opclass.as_deref(), right.opclass.as_deref())
                    && same_explicit_identity(left.collation.as_deref(), right.collation.as_deref())
                    // Replay cannot determine comparator support for an implicit expression, custom opclass, or collation.
                    && (!known.access_method.eq_ignore_ascii_case("btree")
                        || key.column.is_none()
                        || key.opclass.is_some()
                        || key.collation.is_some()
                        || left
                            .ordering_supported
                            .zip(right.ordering_supported)
                            .is_none_or(|(left, right)| left == right))
            })
}

fn same_explicit_identity(known: Option<&str>, supplied: Option<&str>) -> bool {
    match known {
        None => true,
        Some(expected) => supplied.is_some_and(|actual| same_pg_object_name(expected, actual)),
    }
}

fn same_pg_object_name(expected: &str, actual: &str) -> bool {
    match (split_key(expected), split_key(actual)) {
        ((Some(s1), n1), (Some(s2), n2)) => s1 == s2 && n1 == n2,
        ((None, n1), (_, n2)) => n1 == n2,
        ((Some(_), _), (None, _)) => false,
    }
}

fn shape(index: &SnapshotIndex) -> serde_json::Value {
    serde_json::json!({
        "accessMethod": index.access_method,
        "unique": index.unique,
        "primary": index.primary,
        "constraintBacked": index.constraint_backed,
        "immediate": index.immediate,
        "includedColumns": index.include_columns,
        "predicate": index.predicate,
        "keys": index.keys,
        "definition": index.definition,
    })
}

#[cfg(test)]
mod detach_tests;
#[cfg(test)]
mod tests;
