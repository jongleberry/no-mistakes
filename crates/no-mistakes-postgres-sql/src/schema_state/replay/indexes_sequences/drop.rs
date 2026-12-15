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
    let mut earlier_competitor = false;
    for schema in &schemas {
        let key = (schema.clone(), name.name.clone());
        if state.competing_sequence_indexes.remove(&key).is_some() {
            earlier_competitor = true;
            break;
        }
        if owners.iter().any(|owner| &owner.0 == schema)
            || state.possibly_moved_index(schema, &name.name)
        {
            break;
        }
    }
    if name.schema.is_none() && owners.len() == 1 {
        let owner = &owners[0];
        if earlier_competitor
            || schemas
                .iter()
                .take_while(|schema| *schema != &owner.0)
                .any(|schema| state.possibly_moved_index(schema, &name.name))
        {
            // A moved index may win lookup. Follow only actual attachments.
            if super::conditional_drop::mark_tree(
                state,
                owner.clone(),
                &name.name,
                cascade,
                provenance,
            )
            .is_none()
            {
                index_names::mark_uncertain_drop(state, owners, cascade, provenance);
            }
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
