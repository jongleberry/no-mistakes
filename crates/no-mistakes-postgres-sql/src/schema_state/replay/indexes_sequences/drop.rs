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
    let competitors = competing_targets(state, &schemas, &owners, &name.name);
    if name.schema.is_none() && owners.len() == 1 {
        let owner = &owners[0];
        if !competitors.is_empty()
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
                competitors,
            )
            .is_none()
            {
                index_names::mark_uncertain_drop(state, owners, cascade, provenance);
            }
            return;
        }
    }
    if cascade && owners.is_empty() && !competitors.is_empty() {
        if let Some(affected) =
            super::conditional_drop::referencing_constraints(state, &[], competitors)
        {
            for key in affected {
                resolve::mark_resolved_gap(
                    state,
                    key,
                    &[super::SchemaCoverageCategory::Constraints],
                    "DROP INDEX CASCADE may remove a competing foreign key",
                    provenance,
                );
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

// Only the first reachable binding is definitely removed when it exists.
// Later candidates can still lose dependents on paths where it was absent.
fn competing_targets(
    state: &mut SchemaState,
    schemas: &[String],
    owners: &[(String, String)],
    name: &str,
) -> crate::schema_state::CompetingIndexes {
    let mut targets = crate::schema_state::CompetingIndexes::new();
    let mut shadowed = false;
    for schema in schemas {
        let key = (schema.clone(), name.to_owned());
        shadowed |= state.possibly_moved_index(schema, name);
        if let Some(candidates) = state.competing_sequence_indexes.get(&key) {
            if shadowed {
                targets.extend(candidates.clone());
            } else {
                targets.extend(
                    state
                        .competing_sequence_indexes
                        .remove(&key)
                        .expect("matched competing index"),
                );
            }
            shadowed = true;
        }
        for owner in owners.iter().filter(|owner| &owner.0 == schema) {
            let rel = &state.relations[owner];
            let index = &rel.indexes[name];
            if index.proven && !index.name_uncertain && !rel.may_be_absent() {
                return targets;
            }
            shadowed = true;
        }
    }
    targets
}
