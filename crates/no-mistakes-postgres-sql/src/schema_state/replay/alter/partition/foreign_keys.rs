use super::{resolve, RelationKey, SchemaProvenance, SchemaState};

pub(in crate::schema_state::replay) fn copy_foreign_keys(
    state: &mut SchemaState,
    parent: &RelationKey,
    child: &RelationKey,
    provenance: &SchemaProvenance,
) {
    let names: Vec<_> = state.relations[parent]
        .foreign_keys
        .keys()
        .cloned()
        .collect();
    for name in names {
        copy_foreign_key(state, parent, child, &name, provenance);
    }
}

pub(in crate::schema_state::replay) fn propagate_foreign_key(
    state: &mut SchemaState,
    root: &RelationKey,
    name: &str,
    provenance: &SchemaProvenance,
) {
    let targets = resolve::descendant_closure(state, root.clone(), false);
    let mut constraints = std::collections::BTreeMap::from([(root.clone(), name.to_string())]);
    for target in targets.into_iter().skip(1) {
        let parent = state.relations[&target]
            .partition_of
            .clone()
            .expect("partition parent");
        let name = &constraints[&parent];
        let copied = copy_foreign_key(state, &parent, &target, name, provenance);
        constraints.insert(target, copied);
    }
}

fn copy_foreign_key(
    state: &mut SchemaState,
    parent: &RelationKey,
    child: &RelationKey,
    name: &str,
    provenance: &SchemaProvenance,
) -> String {
    let mut constraint = state.relations[parent].foreign_keys[name].clone();
    let relation = state.relations.get_mut(child).expect("existing partition");
    let link = (parent.0.clone(), parent.1.clone(), name.to_string());
    if let Some(equivalent) = relation.foreign_keys.values_mut().find(|fk| {
        fk.partition_of.as_ref() == Some(&link)
            || (fk.partition_of.is_none()
                && fk.columns == constraint.columns
                && fk.referenced_schema == constraint.referenced_schema
                && fk.referenced_table == constraint.referenced_table
                && fk.referenced_columns == constraint.referenced_columns
                && fk.match_kind == constraint.match_kind
                && fk.on_delete == constraint.on_delete
                && fk.on_update == constraint.on_update
                && fk.validated
                && fk.deferrable == constraint.deferrable
                && fk.initially_deferred == constraint.initially_deferred)
    }) {
        equivalent.partition_of = Some(link);
        return equivalent.name.clone();
    }
    let name = copied_constraint_name(name, |candidate| {
        crate::schema_state::replay::apply_constraints::constraint_name_taken(relation, candidate)
    });
    constraint.name.clone_from(&name);
    constraint.partition_of = Some(link);
    constraint.provenance = provenance.clone();
    relation.foreign_keys.insert(name.clone(), constraint);
    name
}

fn copied_constraint_name(base: &str, mut taken: impl FnMut(&str) -> bool) -> String {
    std::iter::once(base.to_owned())
        .chain((1usize..).map(|index| {
            let suffix = format!("_{index}");
            let end = base.floor_char_boundary(63 - suffix.len());
            format!("{}{suffix}", &base[..end])
        }))
        .find(|name| !taken(name))
        .expect("constraint name suffixes are unbounded")
}

pub(in crate::schema_state::replay) fn validate_foreign_key(
    state: &mut SchemaState,
    root: &RelationKey,
    name: &str,
) {
    let mut validated =
        std::collections::BTreeSet::from([(root.0.clone(), root.1.clone(), name.to_string())]);
    for (schema, table) in resolve::descendant_closure(state, root.clone(), false)
        .into_iter()
        .skip(1)
    {
        let key = (schema, table);
        let relation = state.relations.get_mut(&key).expect("known partition");
        for fk in relation.foreign_keys.values_mut() {
            if fk
                .partition_of
                .as_ref()
                .is_some_and(|parent| validated.contains(parent))
            {
                fk.validated = true;
                validated.insert((key.0.clone(), key.1.clone(), fk.name.clone()));
            }
        }
    }
}

pub(in crate::schema_state::replay) fn invalidate_partition_foreign_keys(
    state: &mut SchemaState,
    root: &RelationKey,
    provenance: &SchemaProvenance,
) {
    for key in resolve::descendant_closure(state, root.clone(), false)
        .into_iter()
        .skip(1)
    {
        let relation = state.relations.get_mut(&key).expect("known partition");
        relation.coverage.mark_unknown(
            super::Cat::Constraints,
            "partitioned foreign key cannot be resolved statically",
            provenance,
        );
    }
}
