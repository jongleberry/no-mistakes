use super::super::{names, possible_tables};
use super::{resolve, SchemaCoverageCategory, SchemaProvenance, SchemaState, SqlQualifiedName};

pub(in crate::schema_state::replay) fn index_owner(
    state: &SchemaState,
    name: &SqlQualifiedName,
) -> Option<(String, String)> {
    index_owners(state, name).next()
}

fn index_owners<'a>(
    state: &'a SchemaState,
    name: &'a SqlQualifiedName,
) -> impl Iterator<Item = (String, String)> + 'a {
    name.schema
        .as_ref()
        .map_or_else(
            || resolve::effective_search_path(state),
            |schema| vec![schema.clone()],
        )
        .into_iter()
        .filter_map(|schema| {
            resolve::schema_relations(state, &schema)
                .find(|relation| relation.indexes.contains_key(&name.name))
                .map(|relation| (schema.clone(), relation.name.clone()))
        })
}

pub(in crate::schema_state::replay) fn feasible_index_owners(
    state: &SchemaState,
    name: &SqlQualifiedName,
) -> (Vec<(String, String)>, bool) {
    let mut owners = Vec::new();
    for key in index_owners(state, name) {
        let index = &state.relations[&key].indexes[&name.name];
        let proven_binding = index.proven
            && !index.name_uncertain
            && !state.possibly_removed_tables.contains(&key)
            && state.relations[&key]
                .view
                .as_ref()
                .is_none_or(|view| view.has_proven_presence());
        let unambiguous =
            proven_binding && owners.is_empty() && unshadowed_index_name(state, name, &key.0);
        owners.push(key);
        if proven_binding {
            return (owners, unambiguous);
        }
    }
    (owners, false)
}

pub(in crate::schema_state::replay) fn opaque_index(
    state: &mut SchemaState,
    name: &SqlQualifiedName,
    reason: &str,
    provenance: &SchemaProvenance,
) {
    let owner = index_owner(state, name).map(|(schema, name)| SqlQualifiedName {
        schema: Some(schema),
        name,
    });
    resolve::apply_opaque(
        state,
        owner.as_ref(),
        &[SchemaCoverageCategory::Indexes],
        reason,
        provenance,
    );
}

pub(in crate::schema_state::replay) fn conditional_drop_index(
    state: &mut SchemaState,
    name: &SqlQualifiedName,
    provenance: &SchemaProvenance,
) {
    let reason = "conditional DROP INDEX may execute";
    if let Some(owner) = index_owner(state, name).filter(|key| {
        let relation = &state.relations[key];
        relation.kind == crate::schema_state::SchemaRelationKind::Table
            && unshadowed_index_name(state, name, &key.0)
            && relation.indexes.get(&name.name).is_some_and(|index| {
                index.proven && !index.name_uncertain && index.partition_of.is_none()
            })
    }) {
        resolve::mark_resolved_gap(
            state,
            owner,
            &[SchemaCoverageCategory::Indexes],
            reason,
            provenance,
        );
    } else {
        resolve::poison_all_defined(state, &SchemaCoverageCategory::ALL, reason, provenance);
    }
}

pub(super) fn mark_uncertain_drop(
    state: &mut SchemaState,
    owners: Vec<(String, String)>,
    cascade: bool,
    provenance: &SchemaProvenance,
) {
    let reason = "DROP INDEX may reach a later search-path binding";
    if cascade {
        resolve::poison_all_defined(
            state,
            &[
                SchemaCoverageCategory::Indexes,
                SchemaCoverageCategory::Constraints,
            ],
            reason,
            provenance,
        );
    } else {
        let affected = super::super::dependencies::possible_partition_descendants(state, owners);
        for (schema, name) in affected {
            let table = SqlQualifiedName {
                schema: Some(schema),
                name,
            };
            resolve::apply_scoped_opaque(
                state,
                &table,
                &[SchemaCoverageCategory::Indexes],
                reason,
                provenance,
            );
        }
    }
}

fn unshadowed_index_name(state: &SchemaState, name: &SqlQualifiedName, owner: &str) -> bool {
    name.schema.is_some()
        || resolve::effective_search_path(state)
            .iter()
            .take_while(|schema| schema.as_str() != owner)
            .all(|schema| {
                !matches!(schema.as_str(), "pg_catalog" | "information_schema")
                    && !possible_tables::may_have_untracked_binding(state, schema, &name.name)
                    && !resolve::schema_name_taken(state, schema, &name.name)
                    && !names::namespace_is_uncertain(state, schema)
                    && !names::possibly_occupied(state, schema, &name.name)
            })
}

#[cfg(test)]
mod tests;
