use super::{index_constraints, not_null, unmodeled, RelationKey, SchemaProvenance, SchemaState};

pub(in crate::schema_state::replay::alter) fn rename(
    state: &mut SchemaState,
    key: RelationKey,
    old: &str,
    new: &str,
    only: bool,
    provenance: &SchemaProvenance,
) {
    let local = state
        .relations
        .get_mut(&key)
        .expect("existing mutation target");
    if let Some(check) = local.check_constraints.remove(old) {
        let recurse = !only && !check.no_inherit;
        insert_renamed_check(local, check, new);
        if recurse {
            rename_inherited_checks(state, key, old, new);
        }
    } else if let Some(mut fk) = local.foreign_keys.remove(old) {
        fk.name = new.to_string();
        local.foreign_keys.insert(fk.name.clone(), fk);
        rename_partition_foreign_key_links(state, &key, old, new);
    } else if local
        .indexes
        .get(old)
        .is_some_and(|index| index.constraint_backed)
    {
        index_constraints::rename_on_relation(state, &key, old, new, provenance);
    } else if let Some(primary) = local.primary_key.as_mut().filter(|primary| {
        unmodeled::could_name_primary_key(primary, old)
            || (primary.uncertain_name_base.is_none() && primary.name == old)
    }) {
        primary.name = new.to_owned();
        primary.uncertain_name_base = None;
        primary.possible_names = None;
    } else {
        not_null::rename(state, key, old, new, only, provenance);
    }
}

fn rename_inherited_checks(state: &mut SchemaState, key: RelationKey, old: &str, new: &str) {
    for descendant in super::super::mutation_targets(state, key, false)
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
            let check = table
                .check_constraints
                .remove(old)
                .expect("inherited constraint");
            insert_renamed_check(table, check, new);
        }
    }
}

fn insert_renamed_check(
    table: &mut crate::schema_state::SchemaRelation,
    mut check: crate::schema_state::SchemaCheckConstraint,
    new: &str,
) {
    check.name = new.to_string();
    table.check_constraints.insert(check.name.clone(), check);
}

fn rename_partition_foreign_key_links(
    state: &mut SchemaState,
    key: &RelationKey,
    old: &str,
    new: &str,
) {
    let links = state.relations.values_mut().flat_map(|relation| {
        relation
            .foreign_keys
            .values_mut()
            .filter_map(|fk| fk.partition_of.as_mut())
    });
    for (schema, table, name) in links {
        if *schema == key.0 && *table == key.1 && name == old {
            *name = new.to_string();
        }
    }
}
