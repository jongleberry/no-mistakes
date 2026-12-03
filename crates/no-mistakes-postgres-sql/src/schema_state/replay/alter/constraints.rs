use super::{index_constraints, RelationKey};
use crate::schema_state::{SchemaCoverageCategory as Cat, SchemaProvenance, SchemaState};
mod descendants;
pub(super) use descendants::drop_partition_indexes;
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
    let Some(columns) = take_index_constraint(relation, name) else {
        if cascade && (!if_exists || !relation.coverage.constraints.is_proven()) {
            super::super::dependencies::invalidate_referencing_constraints(
                state,
                Some(key),
                "DROP CONSTRAINT CASCADE target is unproven",
                provenance,
            );
        }
        return;
    };
    drop_partition_indexes(state, &key, name);
    if cascade {
        drop_referencing_foreign_keys(state, &key, &columns, provenance);
    }
}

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

fn drop_referencing_foreign_keys(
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

pub(super) fn rename(state: &mut SchemaState, key: RelationKey, old: &str, new: &str, only: bool) {
    let local = state
        .relations
        .get_mut(&key)
        .expect("existing mutation target");
    let new = new.to_string();
    if let Some(mut check) = local.check_constraints.remove(old) {
        let recurse = !only && !check.no_inherit;
        check.name.clone_from(&new);
        local.check_constraints.insert(new.clone(), check);
        if recurse {
            for descendant in super::mutation_targets(state, key, false)
                .into_iter()
                .skip(1)
            {
                let table = state
                    .relations
                    .get_mut(&descendant)
                    .expect("existing mutation target");
                if table
                    .check_constraints
                    .get(old)
                    .is_some_and(|check| check.inheritance_count > 0)
                {
                    if let Some(mut check) = table.check_constraints.remove(old) {
                        check.name.clone_from(&new);
                        table.check_constraints.insert(new.clone(), check);
                    }
                }
            }
        }
        return;
    }
    if let Some(mut fk) = local.foreign_keys.remove(old) {
        fk.name.clone_from(&new);
        local.foreign_keys.insert(new.clone(), fk);
        for relation in state.relations.values_mut() {
            for fk in relation.foreign_keys.values_mut() {
                if let Some((schema, table, name)) = &mut fk.partition_of {
                    if *schema == key.0 && *table == key.1 && name == old {
                        name.clone_from(&new);
                    }
                }
            }
        }
        return;
    }
    if local
        .indexes
        .get(old)
        .is_some_and(|index| index.constraint_backed)
    {
        index_constraints::rename_on_relation(state, &key, old, &new);
    }
}
