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
    let competitors = competing_targets(state, &schemas, &owners, &name.name, cascade);
    if name.schema.is_none() && owners.len() == 1 {
        let owner = &owners[0];
        if !competitors.keys.is_empty()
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
    if cascade && owners.is_empty() && !competitors.keys.is_empty() {
        if let Some(affected) =
            super::conditional_drop::referencing_constraints(state, &[], competitors)
        {
            for key in affected {
                resolve::mark_non_primary_constraint_gap(
                    state,
                    key,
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
        let relation = state
            .relations
            .get_mut(owner)
            .expect("resolved index owner");
        let removed = relation.indexes.remove(&name.name);
        relation
            .removed_indexes
            .extend(removed.map(|index| (index, provenance.clone())));
        state.sync_relation_namespace(owner);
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
            || schemas
                .iter()
                .any(|schema| state.schema_has_uncertain_index_coverage(schema)))
    {
        super::super::dependencies::invalidate_referencing_constraints(
            state,
            dropped_owner,
            "DROP INDEX CASCADE may drop dependent foreign keys",
            provenance,
        );
    }
}

type RelationKey = (String, String);

#[derive(Default)]
pub(super) struct Competitors {
    pub(super) keys: crate::schema_state::CompetingIndexes,
    pub(super) unknown: std::collections::BTreeSet<RelationKey>,
}

// Only the first reachable binding is definitely removed when it exists.
// Later candidates can still lose dependents on paths where it was absent.
fn competing_targets(
    state: &mut SchemaState,
    schemas: &[String],
    owners: &[(String, String)],
    name: &str,
    cascade: bool,
) -> Competitors {
    let mut targets = Competitors::default();
    let mut reachable = schemas.len();
    let mut shadowed = false;
    'path: for (position, schema) in schemas.iter().enumerate() {
        let key = (schema.clone(), name.to_owned());
        shadowed |= state.possibly_moved_index(schema, name);
        if let Some(candidates) = state.competing_sequence_indexes.get(&key) {
            if shadowed {
                targets.keys.extend(candidates.clone());
            } else {
                targets.keys.extend(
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
                // This schema already has a definite owner for this name.
                reachable = position;
                break 'path;
            }
            shadowed = true;
        }
    }
    if cascade && !targets.keys.is_empty() {
        targets.expand(state, &schemas[..reachable]);
    }
    targets
}

impl Competitors {
    fn expand(&mut self, state: &SchemaState, schemas: &[String]) {
        for schema in schemas {
            if let Some(names) = state.uncertain_index_coverage_names(schema) {
                for name in names {
                    let key = (schema.clone(), name.clone());
                    if state
                        .relations
                        .get(&key)
                        .is_some_and(|relation| !relation.coverage.index_removals_only())
                    {
                        self.unknown.insert(key);
                    }
                }
            }
        }
        let parents: Vec<_> = self
            .keys
            .iter()
            .filter(|(key, columns)| {
                !columns.is_empty()
                    && state.relations.get(*key).is_some_and(|relation| {
                        relation.kind == super::SchemaRelationKind::PartitionedTable
                    })
            })
            .map(|(key, columns)| (key.clone(), columns.clone()))
            .collect();
        for (parent, columns) in parents {
            for child in super::super::dependencies::possible_partition_descendants(
                state,
                vec![parent.clone()],
            ) {
                if child != parent {
                    self.keys.entry(child).or_default().extend(columns.clone());
                }
            }
        }
    }
}
