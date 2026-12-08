use super::{columns::expression, table::Comparison};
use crate::catalog::snapshot::{SnapshotIndex, SnapshotTable};
use crate::catalog::{bounded::nulls_not_distinct, normalize_expression};
use no_mistakes_postgres_sql::{
    idents::pg_quote_ident, SchemaCoverageCategory as Category, SchemaIndex, SchemaRelation,
};

pub(super) fn merge(
    relation: &SchemaRelation,
    baseline: &mut SnapshotTable,
    candidate: &SnapshotTable,
    context: &mut Comparison<'_>,
) {
    if !relation.coverage.indexes.is_proven() {
        baseline.indexes.clone_from(&candidate.indexes);
        return;
    }
    for (name, index) in &relation.indexes {
        let key = pg_quote_ident(name);
        let known = baseline.indexes.entry(key.clone()).or_insert_with(|| {
            let mut index = crate::catalog::from_state::convert_index(index);
            super::withhold_index_state(&mut index);
            index
        });
        let supplied = candidate.indexes.get(&key);
        let matched = supplied.filter(|supplied| equivalent(index, known, supplied));
        if matched.is_none() {
            context.record(
                ("index", Some(&key)),
                Some(Category::Indexes),
                &index.provenance,
                "structure",
                &Some(shape(known)),
                &supplied.map(shape),
            );
        }
        if let Some(supplied) = matched {
            known.valid = supplied.valid;
            known.ready = supplied.ready;
            known.live = supplied.live.or(known.live);
            known.static_uniqueness = false;
            known.attached_partition = supplied.attached_partition;
            for (left, right) in known.keys.iter_mut().zip(&supplied.keys) {
                left.ordering_supported = right.ordering_supported.or(left.ordering_supported);
            }
        }
    }
    for (name, supplied) in candidate
        .indexes
        .iter()
        .filter(|(name, _)| !baseline.indexes.contains_key(*name))
    {
        context.record(
            ("index", Some(name)),
            Some(Category::Indexes),
            &relation.provenance,
            "structure",
            &None,
            &Some(shape(supplied)),
        );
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
        && expression(&known.predicate) == expression(&supplied.predicate)
        && known.keys.len() == supplied.keys.len()
        && known
            .keys
            .iter()
            .zip(&supplied.keys)
            .zip(&index.keys)
            .all(|((left, right), key)| {
                left.column == right.column
                    && (left.column.is_some()
                        || normalize_expression(&left.expression)
                            == normalize_expression(&right.expression))
                    && left.descending == right.descending
                    && left.nulls_first == right.nulls_first
                    // Replay cannot determine comparator support for an implicit expression key.
                    && (key.column.is_none() && key.opclass.is_none()
                        || left
                            .ordering_supported
                            .zip(right.ordering_supported)
                            .is_none_or(|(left, right)| left == right))
            })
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
