use super::super::resolve;
use super::named;
use crate::schema_state::{
    RelationCoverage, SchemaCoverageCategory as Cat, SchemaProvenance, SchemaRelation,
    SchemaRelationKind, SchemaState, SchemaView, SqlQualifiedName, SqlSchemaCreateView,
};
use std::collections::{BTreeMap, BTreeSet};
mod binding;
mod columns;
mod dependents;
mod drop_candidates;
pub(in crate::schema_state::replay) use dependents::{
    cascade_relation_dependents, invalidate_possible_removals,
};
pub(in crate::schema_state::replay::auxiliary) use dependents::{
    cascade_relation_dependents_in, invalidate_possible_removals_in,
};
mod definition;
pub(super) mod regclass;
mod schema_move;
mod skipped;
mod wildcard;
pub(in crate::schema_state::replay) use columns::{
    column_dependents, rename_column_dependency, rename_relation_dependency,
};
pub(in crate::schema_state::replay::auxiliary) use skipped::{
    conditional_view, invalidate_targets, invalidate_view_mutation, rename, set_schema,
};
type RelationKey = (String, String);
pub(in crate::schema_state::replay) fn create(
    state: &mut SchemaState,
    create: &SqlSchemaCreateView,
    at: &SchemaProvenance,
) {
    let bindings: Vec<_> = create
        .relations
        .iter()
        .filter_map(|name| resolve::relation_key(state, name).map(|key| (name, key)))
        .collect();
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
    let previous = state.relations.get(&key).filter(|relation| {
        !relation
            .view
            .as_ref()
            .is_some_and(|view| view.possibly_removed)
    });
    if previous.is_some() && (!create.replace || previous.is_some_and(|rel| rel.view.is_none())) {
        return;
    }
    let regclass = regclass::bind(state, &create.query);
    let dependencies_complete = create.dependencies_complete
        && bindings.len() == create.relations.len()
        && !regclass.unresolved;
    let bound =
        binding::qualify(&create.query, &bindings).and_then(|query| wildcard::freeze(state, query));
    let types = super::type_references::bound_types(state, &create.query);
    let definition = bound
        .as_deref()
        .and_then(|query| definition::render(query, &create.column_aliases));
    let function_calls = named::view_function_dependencies(state, &create.functions);
    let definition_stale = definition.is_none()
        || function_calls
            .candidates
            .iter()
            .any(|key| !state.functions[key].has_proven_identity())
        || regclass.unqualified
        || types.unqualified_row_type
        || types.unresolved_array
        || create
            .functions
            .iter()
            .any(|call| call.name.schema.is_none());
    let definition = definition.unwrap_or_else(|| create.query.to_string());
    let dependencies: BTreeSet<_> = bindings.into_iter().map(|(_, key)| key).collect();
    let direct_columns = if dependencies.len() == 1 {
        dependencies
            .first()
            .and_then(|key| columns::direct_columns(&create.query, &state.relations[key]))
    } else {
        None
    };
    let comment = previous.and_then(|old| old.comment.clone());
    let comment_provenance = previous.and_then(|old| old.comment_provenance.clone());
    let triggers = previous.map(|old| old.triggers.clone()).unwrap_or_default();
    let mut coverage = RelationCoverage::proven();
    if let Some(old) = previous {
        coverage.triggers.clone_from(&old.coverage.triggers);
    }
    coverage.mark_unknown(Cat::Columns, "view output types require query analysis", at);
    drop_candidates::retire_replaced_view_definition(state, create, &key);
    state.relations.insert(
        key,
        SchemaRelation {
            possibly_absent: false,
            possible_replacements: Vec::new(),
            replacement_only: false,
            possible_replacement_parents: Default::default(),
            schema,
            name: create.name.name.clone(),
            kind: if create.materialized {
                SchemaRelationKind::MaterializedView
            } else {
                SchemaRelationKind::View
            },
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
            columns: Vec::new(),
            primary_key: None,
            unique_constraints: BTreeMap::new(),
            foreign_keys: BTreeMap::new(),
            check_constraints: BTreeMap::new(),
            indexes: BTreeMap::new(),
            coverage,
            provenance: at.clone(),
            view: Some(SchemaView {
                definition,
                direct_columns,
                type_dependencies: types.enums,
                type_candidates: types.candidates,
                definition_stale,
                dependencies,
                regclass_dependencies: regclass.bound,
                row_type_dependencies: types.row_types,
                possibly_removed: false,
                function_candidates: function_calls.candidates,
                function_call_candidates: function_calls.names,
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
}

pub(in crate::schema_state::replay) fn drop(
    state: &mut SchemaState,
    name: &SqlQualifiedName,
    materialized: bool,
    if_exists: bool,
    cascade: bool,
    at: &SchemaProvenance,
    can_retire_possible_binding: bool,
) {
    let kind = view_kind(materialized);
    let retire = can_retire_possible_binding && !cascade;
    if name.schema.is_none()
        && drop_candidates::mark_ambiguous_drop(state, name, kind, cascade, retire, at)
    {
        return;
    }
    let key = resolve::relation_key(state, name).filter(|key| state.relations[key].kind == kind);
    if retire {
        drop_candidates::retire_single_drop(state, name, key.as_ref(), kind);
    }
    if let Some(key) = key {
        state.relations.remove(&key);
        if cascade {
            cascade_relation_dependents(state, &[key], at);
        }
    } else if cascade && (!if_exists || state.has_relation_opacity()) {
        resolve::poison_all_defined(
            state,
            &[Cat::Columns, Cat::Indexes, Cat::Triggers],
            "DROP VIEW CASCADE on an unknown target",
            at,
        );
        for view in state
            .relations
            .values_mut()
            .filter_map(|rel| rel.view.as_mut())
        {
            view.dependencies_complete = false;
        }
    }
}

fn view_kind(materialized: bool) -> SchemaRelationKind {
    if materialized {
        SchemaRelationKind::MaterializedView
    } else {
        SchemaRelationKind::View
    }
}
