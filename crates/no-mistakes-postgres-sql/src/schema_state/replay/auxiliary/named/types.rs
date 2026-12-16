use super::{super::super::dependencies, resolve};
use crate::schema_state::type_identity::{canonical_type_name, qualified_type_identity};
use crate::schema_state::{
    may_name_generated_array, SchemaCoverageCategory as Cat, SchemaProvenance, SchemaState,
    SqlQualifiedName,
};
use std::collections::BTreeSet;
mod array_candidates;
pub(in crate::schema_state::replay::auxiliary) use array_candidates::invalidate_possible_domain_cascade;

pub(super) fn drop(
    state: &mut SchemaState,
    name: &SqlQualifiedName,
    if_exists: bool,
    cascade: bool,
    event: &crate::schema_state::SqlSchemaAuxiliaryEvent,
    at: &SchemaProvenance,
) {
    let key = qualified_type_identity(
        state,
        name.schema.as_deref(),
        &name.name,
        &state.search_path,
    );
    let Some(key) =
        key.filter(|key| state.enums.contains_key(key) || state.domains.contains_key(key))
    else {
        if cascade {
            super::super::type_references::invalidate_view_candidates(state, name, at);
            super::invalidate_untracked_type_routines(state, name, at);
            if !if_exists || state.has_relation_opacity() {
                resolve::poison_all_defined(
                    state,
                    &Cat::ALL,
                    "DROP TYPE CASCADE on an unknown type",
                    at,
                );
            } else {
                invalidate_untracked_type_dependents(state, name, at);
                super::expression_dependents::invalidate_untracked_type(state, name, at);
            }
        }
        return;
    };
    if name.schema.is_none()
        && super::super::super::possible_tables::earlier_untracked_binding(state, &key.0, &key.1)
    {
        super::super::domains::shadowed_type(state, key, event, cascade, at);
        return;
    }
    drop_known_type(state, key, cascade, at);
}

pub(in crate::schema_state::replay::auxiliary) fn drop_known_type(
    state: &mut SchemaState,
    key: (String, String),
    cascade: bool,
    at: &SchemaProvenance,
) {
    let enum_root = state.enums.remove(&key).is_some();
    if !cascade {
        state
            .dropped_type_names
            .insert(key.clone(), state.opaque_statements.len());
        state.domains.remove(&key);
        super::super::domains::forget_base(state, &key);
        state.uncertain_domains.remove(&key);
        return;
    }
    let cascade = super::super::domains::remove_cascading_domains(state, &key);
    let domains = cascade.dropped;
    let possible = cascade.possible;
    super::super::type_references::invalidate_domain_view_removals(
        state,
        std::iter::once(&key).chain(&domains),
        &possible,
        None,
        at,
    );
    let domain_names = domains
        .iter()
        .map(|key| canonical_type_name(key, ""))
        .collect::<BTreeSet<_>>();
    let removed = |candidate: &(String, String)| candidate == &key || domains.contains(candidate);
    let matches_column = |column: &crate::schema_state::SchemaColumn| {
        column.enum_type.as_ref() == Some(&key)
            || column
                .domain_type
                .as_deref()
                .is_some_and(|name| domain_names.contains(name.trim_end_matches("[]")))
    };
    let views = super::super::type_references::view_dependents(state, removed, matches_column);
    if !views.is_empty() {
        super::super::views::cascade_relation_dependents(state, &views, at, true);
    }
    super::super::type_columns::drop(state, matches_column, at);
    array_candidates::invalidate(
        state,
        &key,
        &domains,
        &possible,
        None,
        at,
        &mut super::CascadeVisited::default(),
    );
    let routines: Vec<_> = state
        .functions
        .iter()
        .filter(|(_, function)| function.type_dependencies.iter().any(removed))
        .map(|(key, _)| key.clone())
        .collect();
    for function in routines {
        super::cascade_function(state, &function, at);
    }
    super::invalidate_domain_type_routines(state, &domains, false, at);
    super::invalidate_domain_type_routines(state, &possible, true, at);
    super::expression_dependents::drop_named_types(
        state,
        enum_root.then_some(&key),
        &domains,
        &possible,
        None,
        at,
    );
    let gaps = state.opaque_statements.len();
    state
        .dropped_type_names
        .extend(std::iter::once(key).chain(domains).map(|key| (key, gaps)));
}

pub(in crate::schema_state::replay::auxiliary) fn matches_type_or_array(
    candidate: &SqlQualifiedName,
    (schema, name): &(String, String),
) -> bool {
    (candidate.name == *name || may_name_generated_array(&candidate.name, name))
        && candidate
            .schema
            .as_ref()
            .is_none_or(|owner| owner == schema)
}

fn invalidate_untracked_type_dependents(
    state: &mut SchemaState,
    name: &SqlQualifiedName,
    at: &SchemaProvenance,
) {
    let affected: Vec<_> = state
        .relations
        .iter()
        .filter(|(_, relation)| {
            relation.columns.iter().any(|column| {
                if column.catalog_array.is_some() {
                    return false;
                }
                let parts = crate::decoded_parts(
                    column
                        .data_type
                        .strip_suffix("[]")
                        .unwrap_or(&column.data_type),
                );
                let matches =
                    |own: &str| own == name.name || may_name_generated_array(own, &name.name);
                match parts.as_slice() {
                    [own] => matches(own),
                    [owner, own] => {
                        matches(own) && name.schema.as_ref().is_none_or(|schema| schema == owner)
                    }
                    _ => false,
                }
            })
        })
        .map(|(key, _)| key.clone())
        .collect();
    let mut incoming = dependencies::incoming_by_target(state, &affected);
    for key in &affected {
        let target = SqlQualifiedName {
            schema: Some(key.0.clone()),
            name: key.1.clone(),
        };
        resolve::apply_opaque(
            state,
            Some(&target),
            &[
                Cat::Columns,
                Cat::Constraints,
                Cat::Indexes,
                Cat::Triggers,
                Cat::Rls,
            ],
            "column may depend on an untracked dropped type",
            at,
        );
        incoming(
            state,
            key,
            "foreign key may depend on an untracked dropped type",
            at,
        );
    }
}
