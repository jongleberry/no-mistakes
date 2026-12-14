use super::super::{auxiliary, dependencies, resolve};
use super::owned_index_keys;
use crate::schema_state::{
    SchemaCoverageCategory, SchemaProvenance, SchemaState, SqlQualifiedName,
};
use std::collections::BTreeSet;
mod resolved;
pub(in crate::schema_state::replay) use resolved::{drop_resolved_key, drop_resolved_keys};

pub(in crate::schema_state::replay) fn drop_table(
    state: &mut SchemaState,
    table: &SqlQualifiedName,
    if_exists: bool,
    cascade: bool,
    provenance: &SchemaProvenance,
) {
    let Some(key) = resolve::relation_key(state, table) else {
        let dropped_schema = match table.schema.as_deref() {
            Some("pg_temp") => None,
            Some(schema) => Some(schema.to_owned()),
            None => dropped_possible_schema(state, table)
                .or_else(|| unambiguous_persistent_schema(state, &table.name).map(str::to_owned)),
        };
        let target_may_exist = (state.has_relation_opacity() && !is_proven_absent(state, table))
            || resolve::may_drop_commented_table(state, table);
        if table.schema.as_deref() == Some("pg_temp") {
            if let Some(targets) = state
                .comment_targets
                .get_mut(crate::idents::stored_identifier(&table.name))
            {
                targets.remove("pg_temp");
            }
        }
        if let Some(schema) = dropped_schema {
            conditional::retire_unreplayed_drop(
                state,
                (schema, table.name.clone()),
                cascade,
                provenance,
            );
        }
        if cascade && (!if_exists || target_may_exist) {
            resolve::apply_opaque(
                state,
                None,
                &SchemaCoverageCategory::ALL,
                "DROP TABLE CASCADE on unknown target",
                provenance,
            );
            auxiliary::invalidate_view_candidates(state, table, provenance);
        }
        return;
    };
    let proven_target = table.schema.is_some()
        || !super::super::possible_tables::earlier_untracked_binding(state, &key.0, &key.1);
    drop_resolved_keys(
        state,
        vec![key],
        cascade,
        &BTreeSet::new(),
        provenance,
        proven_target,
    );
}

fn dropped_possible_schema(state: &SchemaState, table: &SqlQualifiedName) -> Option<String> {
    if state.possible_tables.is_empty() {
        return None;
    }
    // The caller has ruled out a definite binding before the first possible table.
    resolve::effective_search_path(state)
        .into_iter()
        .take_while(|schema| {
            !super::super::possible_tables::may_have_untracked_binding(state, schema, &table.name)
        })
        .find(|schema| {
            state
                .possible_tables
                .contains_key(&(schema.clone(), table.name.clone()))
        })
}

mod conditional;
mod dependents;
pub(in crate::schema_state::replay) use conditional::{
    mark_possible_drop, record_conditional_drop, retire_absent_table,
};
use dependents::invalidate_possible_dependents;
mod markers;
mod rename;
mod renamed;
mod uncertain;
use markers::unambiguous_persistent_schema;
pub(in crate::schema_state::replay) use markers::{
    invalidate_created_table, invalidate_dropped_name, invalidate_opaque_presence, is_proven_absent,
};
pub(in crate::schema_state::replay) use rename::{
    handle_opaque_rename, mark_unmodeled_temp_rename, record_rename, record_unresolved_rename,
};

#[cfg(test)]
mod review_gap_tests;
#[cfg(test)]
mod review_tests;
#[cfg(test)]
mod temp_and_replacement_tests;
#[cfg(test)]
mod tests;
