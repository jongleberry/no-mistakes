use super::{index_constraints, RelationKey};
use crate::schema_state::{SchemaCoverageCategory as Cat, SchemaProvenance, SchemaState};
mod descendants;
mod not_null;
pub(in crate::schema_state::replay) use descendants::drop_partition_indexes;
use descendants::{drop_inherited_check, drop_partition_foreign_keys};

pub(super) fn drop(
    state: &mut SchemaState,
    key: RelationKey,
    name: &str,
    only: bool,
    if_exists: bool,
    cascade: bool,
    provenance: &SchemaProvenance,
) {
    if unmodeled::withhold_ambiguous_primary_drop(state, &key, name, cascade, provenance) {
        mark_unmodeled_nullability(state, &key, only, if_exists.then_some(name), provenance);
        return;
    }
    let relation = state
        .relations
        .get_mut(&key)
        .expect("existing mutation target");
    if let Some(check) = relation.check_constraints.remove(name) {
        if !check.no_inherit {
            drop_inherited_check(state, &key, name, only);
        }
        return;
    }
    if relation.foreign_keys.remove(name).is_some() {
        drop_partition_foreign_keys(state, &key, name);
        return;
    }
    let index = relation.indexes.get(name).cloned();
    let Some(columns) = take_index_constraint(relation, name) else {
        let may_cascade = cascade && (!if_exists || !relation.coverage.constraints.is_proven());
        mark_unmodeled_nullability(state, &key, only, if_exists.then_some(name), provenance);
        if may_cascade {
            super::super::dependencies::invalidate_referencing_constraints(
                state,
                Some(key),
                "DROP CONSTRAINT CASCADE target is unproven",
                provenance,
            );
        }
        return;
    };
    let removed = index.map(|index| (index, provenance.clone()));
    relation.removed_indexes.extend(removed);
    state.sync_relation_namespace(&key);
    let partition_keys = drop_partition_indexes(state, &key, name);
    if cascade {
        drop_referencing_foreign_keys(state, &key, &columns, provenance);
        for (partition, columns) in partition_keys {
            drop_referencing_foreign_keys(state, &partition, &columns, provenance);
        }
    }
}

mod unmodeled;
use unmodeled::mark_unmodeled_nullability;

fn take_index_constraint(
    relation: &mut crate::schema_state::SchemaRelation,
    name: &str,
) -> Option<Vec<String>> {
    let columns = if relation
        .primary_key
        .as_ref()
        .is_some_and(|pk| pk.name == name)
    {
        relation.primary_key.take()?.columns
    } else {
        relation.unique_constraints.remove(name)?.columns
    };
    relation.indexes.remove(name);
    Some(columns)
}

pub(in crate::schema_state::replay) fn drop_referencing_foreign_keys(
    state: &mut SchemaState,
    referenced: &RelationKey,
    columns: &[String],
    provenance: &SchemaProvenance,
) {
    let same_columns = |other: &[String]| {
        columns.len() == other.len() && columns.iter().all(|column| other.contains(column))
    };
    let ambiguous = state.relations[referenced].indexes.values().any(|index| {
        index.unique
            && index.immediate
            && index.predicate.is_none()
            && index.keys.len() == columns.len()
            && columns.iter().all(|column| {
                index
                    .keys
                    .iter()
                    .any(|key| key.column.as_ref() == Some(column))
            })
    });
    for relation in state.relations.values_mut() {
        let affected = |fk: &crate::schema_state::SchemaForeignKey| {
            fk.referenced_schema == referenced.0
                && fk.referenced_table == referenced.1
                && same_columns(&fk.referenced_columns)
        };
        if ambiguous {
            if relation.foreign_keys.values().any(affected) {
                relation.coverage.mark_unknown(
                    Cat::Constraints,
                    "foreign key can reference multiple unique indexes",
                    provenance,
                );
            }
        } else {
            relation.foreign_keys.retain(|_, fk| !affected(fk));
        }
    }
}

mod rename;
pub(super) use rename::rename;
