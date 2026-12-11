use super::{
    feasible_index_owners, index_names, resolve, SchemaProvenance, SchemaState, SqlQualifiedName,
};

pub(in crate::schema_state::replay) fn drop_index(
    state: &mut SchemaState,
    name: &SqlQualifiedName,
    if_exists: bool,
    cascade: bool,
    provenance: &SchemaProvenance,
) {
    let schemas = match &name.schema {
        Some(schema) => vec![schema.clone()],
        None => resolve::effective_search_path(state),
    };
    let (owners, unambiguous) = feasible_index_owners(state, name);
    if let Some(schema) = &name.schema {
        state.clear_moved_index(schema, &name.name);
    }
    if name.schema.is_none() && owners.len() == 1 {
        let owner = &owners[0];
        if schemas
            .iter()
            .take_while(|schema| *schema != &owner.0)
            .any(|schema| state.possibly_moved_index(schema, &name.name))
        {
            withhold_drop(state, owner, name, cascade, provenance);
            return;
        }
    }
    if !owners.is_empty() && !unambiguous && (name.schema.is_none() || owners.len() > 1) {
        index_names::mark_uncertain_drop(state, owners, cascade, provenance);
        return;
    }
    let dropped_owner = owners.into_iter().next();
    if let Some(owner) = &dropped_owner {
        state
            .relations
            .get_mut(owner)
            .expect("resolved index owner")
            .indexes
            .remove(&name.name);
        let partition_keys = super::super::alter::drop_partition_indexes(state, owner, &name.name);
        if cascade {
            for (partition, columns) in partition_keys {
                super::super::alter::drop_referencing_foreign_keys(
                    state, &partition, &columns, provenance,
                );
            }
        }
    }
    if cascade
        && (dropped_owner.is_some()
            || !if_exists
            || state.has_relation_opacity()
            || state.relations.iter().any(|((schema, _), relation)| {
                schemas.contains(schema) && !relation.coverage.indexes.is_proven()
            }))
    {
        super::super::dependencies::invalidate_referencing_constraints(
            state,
            dropped_owner,
            "DROP INDEX CASCADE may drop dependent foreign keys",
            provenance,
        );
    }
}

fn withhold_drop(
    state: &mut SchemaState,
    owner: &(String, String),
    name: &SqlQualifiedName,
    cascade: bool,
    provenance: &SchemaProvenance,
) {
    let reason = "index drop may resolve to an index from a conditional view move";
    let index = state
        .relations
        .get_mut(owner)
        .and_then(|relation| relation.indexes.get_mut(&name.name))
        .expect("resolved index");
    index.proven = false;
    resolve::apply_additive_index_opaque(state, owner.clone(), reason, provenance);
    if cascade {
        super::super::dependencies::invalidate_referencing_constraints(
            state,
            Some(owner.clone()),
            reason,
            provenance,
        );
    }
}
