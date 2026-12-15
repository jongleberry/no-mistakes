use super::super::{columns::unresolved_type_search_path, resolve};
use super::named;
use crate::schema_state::{
    view_sources, RelationCoverage, SchemaCoverageCategory as Cat, SchemaProvenance,
    SchemaRelation, SchemaRelationKind, SchemaState, SchemaView, SqlQualifiedName,
    SqlSchemaCreateView,
};
use columns::view_kind;
use std::collections::{BTreeMap, BTreeSet};
mod aggregates;
mod binding;
pub(super) mod columns;
pub(super) mod dependents;
mod drop_candidates;
pub(in super::super) use dependents::{cascade_relation_dependents, invalidate_possible_removals};
pub(super) use dependents::{cascade_relation_dependents_in, invalidate_possible_removals_in};
pub(in crate::schema_state::replay) use drop_candidates::drop;
mod definition;
pub(in crate::schema_state::replay) use definition::rename_output;
use definition::view_kind;
mod outputs;
pub(super) mod regclass;
mod rename;
mod schema_move;
mod skipped;
mod wildcard;
pub(in crate::schema_state::replay) use columns::{
    column_dependents, rename_column_dependency, rename_relation_dependency,
};
pub(in crate::schema_state::replay::auxiliary) use rename::rename;
pub(super) use skipped::{
    conditional_view, invalidate_targets, invalidate_view_mutation, set_schema,
};
type RelationKey = (String, String);
pub(in crate::schema_state::replay) fn create(
    state: &mut SchemaState,
    create: &SqlSchemaCreateView,
    at: &SchemaProvenance,
    known_path: bool,
) {
    let (bindings, unresolved_relations) = binding::resolve_sources(state, &create.relations);
    let unresolved_source_path =
        binding::unresolved_source_path(state, &unresolved_relations, known_path);
    let (unresolved_source_path_limits, candidate_steps) = binding::source_candidates(
        state,
        &unresolved_relations,
        unresolved_source_path.as_deref().unwrap_or_default(),
    );
    let temporary = create.temporary
        || create.name.schema.as_deref() == Some("pg_temp")
        || (!create.materialized
            && bindings
                .iter()
                .any(|(_, key)| key.0 == "pg_temp" || state.relations[key].temporary));
    let schema = if temporary {
        "pg_temp".to_string()
    } else {
        resolve::creation_schema(state, create.name.schema.as_deref())
    };
    let key = (schema.clone(), create.name.name.clone());
    let previous = state
        .relations
        .get(&key)
        .filter(|rel| rel.view.as_ref().is_none_or(|v| !v.possibly_removed));
    if previous.is_some() && (!create.replace || previous.is_some_and(|rel| rel.view.is_none())) {
        return;
    }
    let regclass = regclass::bind(state, &create.query);
    let dependencies_complete = create.dependencies_complete
        && bindings.len() == create.relations.len()
        && !regclass.unresolved;
    let (bound, unavailable_wildcard) = match view_sources::qualify(&create.query, &bindings) {
        Some(query) => wildcard::freeze(state, query),
        None => (None, wildcard::unavailable(&create.query)),
    };
    let calls = aggregates::remaining_calls(state, &create.functions, known_path);
    let types = super::type_references::bound_types(state, &create.query);
    let unqualified_type = types.candidates.iter().any(|ty| ty.schema.is_none());
    let type_candidate_search_path = unresolved_type_search_path(state, unqualified_type);
    let rendered = bound
        .as_deref()
        .map(|query| definition::render(query, &create.column_aliases));
    let error = rendered.as_ref().and_then(|r| r.as_ref().err().copied());
    let definition = rendered.and_then(Result::ok);
    let function_calls = named::view_function_dependencies(state, calls, known_path);
    let definition_stale = definition.is_none()
        || function_calls
            .candidates
            .iter()
            .any(|key| !state.functions[key].has_proven_identity())
        || regclass.unqualified
        || types.unqualified_row_type
        || types.unresolved_array
        || function_calls.has_unbound_call();
    let definition = definition.unwrap_or_else(|| create.query.to_string());
    let dependencies: BTreeSet<_> = bindings.into_iter().map(|(_, key)| key).collect();
    let unshadowed_qualifiers =
        columns::row_names(state, &create.query, &dependencies, dependencies_complete);
    let direct_columns = dependencies
        .first()
        .filter(|_| dependencies.len() == 1)
        .and_then(|key| columns::direct_columns(&create.query, &state.relations[key]));
    let natural_join = dependencies_complete
        .then(|| columns::natural_join_columns(&create.query, state, &dependencies))
        .flatten();
    let comment = previous.and_then(|old| old.comment.clone());
    let creation_step = binding::creation_step(state, &key, create, at);
    let comment_uncertain = previous.is_some_and(|old| old.comment_uncertain);
    let comment_provenance = previous.and_then(|old| old.comment_provenance.clone());
    let triggers = previous.map(|old| old.triggers.clone()).unwrap_or_default();
    let mut coverage = RelationCoverage::proven();
    if let Some(old) = previous.map(|view| &view.coverage) {
        coverage.triggers.clone_from(&old.triggers);
        coverage.table_comments.clone_from(&old.table_comments);
    }
    let columns = outputs::replay(
        state,
        bound.as_deref(),
        create,
        at,
        dependencies_complete && !definition_stale,
        known_path,
    );
    if columns.is_none() {
        coverage.mark_unknown(Cat::Columns, "view output types require query analysis", at);
    }
    drop_candidates::retire_replaced_view_definition(state, create, &key);
    state.relations.insert(
        key.clone(),
        SchemaRelation {
            possibly_absent: false,
            possible_replacements: Vec::new(),
            replacement_only: false,
            schema,
            name: create.name.name.clone(),
            kind: view_kind(create.materialized),
            temporary,
            foreign_server: None,
            partition_rename: None,
            partition_of: None,
            unresolved_partition_parent: None,
            partition_default: false,
            inherited_from: Vec::new(),
            partition_key: None,
            partition_key_ast: None,
            comment,
            comment_provenance,
            comment_uncertain,
            table_comment_removed_at: None,
            columns: columns.unwrap_or_default(),
            primary_key: None,
            unique_constraints: BTreeMap::new(),
            foreign_keys: BTreeMap::new(),
            check_constraints: BTreeMap::new(),
            indexes: BTreeMap::new(),
            coverage,
            provenance: at.clone(),
            view: Some(SchemaView {
                creation_step,
                candidate_steps,
                wildcard_layout: unavailable_wildcard
                    .as_ref()
                    .and_then(|_| wildcard::recovery_layout(state, create, known_path)),
                definition,
                direct_columns,
                natural_join_columns: natural_join.as_ref().map(|join| join.keys.clone()),
                natural_filter_owners: natural_join.map(|join| join.owners).unwrap_or_default(),
                type_dependencies: types.named_types,
                type_candidates: types.candidates,
                type_candidate_search_path,
                definition_stale,
                grouping_unproven: error == Some(definition::RelabelError::Grouping),
                unsupported_grouping: error == Some(definition::RelabelError::Expression),
                unavailable_wildcard,
                moved_source_paths: BTreeMap::new(),
                unshadowed_qualifiers,
                dependencies,
                conditional_renames: BTreeSet::new(),
                unresolved_source_path,
                unresolved_source_path_limits,
                unresolved_relations,
                regclass_dependencies: regclass.bound,
                row_type_dependencies: types.row_types,
                cascade_step: None,
                possibly_removed: false,
                identity_uncertain: false,
                function_candidates: function_calls.candidates,
                function_call_candidates: function_calls.names,
                unbound_function_signature: function_calls.unbound_signature,
                function_dependencies: function_calls.exact,
                dependencies_complete,
            }),
            triggers,
            policies: BTreeMap::new(),
            row_security_enabled: false,
            row_security_provenance: None,
            row_security_forced: false,
        },
    );
    state.sync_relation_namespace(&key);
}
