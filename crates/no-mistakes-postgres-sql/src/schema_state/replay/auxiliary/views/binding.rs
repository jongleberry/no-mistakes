use super::super::super::possible_tables::may_have_untracked_binding;
use super::{resolve, BTreeMap, BTreeSet, RelationKey, SchemaState, SchemaView, SqlQualifiedName};
use crate::schema_state::{SchemaProvenance, SqlSchemaCreateView};

type SourceBindings<'a> = Vec<(&'a SqlQualifiedName, RelationKey)>;

pub(super) fn creation_step(
    state: &SchemaState,
    key: &RelationKey,
    create: &SqlSchemaCreateView,
    at: &SchemaProvenance,
) -> Option<usize> {
    if create.replace {
        if !state.relations.contains_key(key) && !state.possible_tables.contains_key(key) {
            return at.replay_step;
        }
        return state
            .relations
            .get(key)?
            .view
            .as_ref()
            .filter(|view| view.has_proven_presence())
            .and_then(|view| view.creation_step);
    }
    // A skipped guard preserves the earlier occupant and its incoming dependencies.
    if create.if_not_exists
        && (state.possible_tables.contains_key(key) || state.relations.contains_key(key))
    {
        return None;
    }
    at.replay_step
}

pub(super) fn conditional_creation_schema<'a>(
    state: &'a SchemaState,
    view: &'a SqlSchemaCreateView,
) -> Option<&'a str> {
    if view.temporary {
        return Some("pg_temp");
    }
    if let Some(schema) = view.name.schema.as_deref() {
        return Some(schema);
    }
    let [schema] = state.search_path.as_slice() else {
        return None;
    };
    if !state.search_path_explicit || matches!(schema.as_str(), "$user" | "pg_catalog" | "pg_temp")
    {
        return None;
    }
    if !view.materialized {
        if view
            .relations
            .iter()
            .any(|source| source.schema.as_deref() == Some("pg_temp"))
        {
            return Some("pg_temp");
        }
        if view
            .relations
            .iter()
            .filter(|source| source.schema.is_none())
            .any(|source| {
                let key = ("pg_temp".to_owned(), source.name.clone());
                may_have_untracked_binding(state, "pg_temp", &source.name)
                    || state.relations.contains_key(&key)
                    || state.possible_tables.contains_key(&key)
            })
        {
            return None;
        }
    }
    Some(schema)
}

pub(super) fn resolve_sources<'a>(
    state: &SchemaState,
    relations: &'a [SqlQualifiedName],
) -> (SourceBindings<'a>, BTreeSet<SqlQualifiedName>) {
    let mut bound = Vec::new();
    let mut unresolved = BTreeSet::new();
    let path = view_search_path(state);
    for name in relations {
        if let Some(key) = view_source_key(state, name, &path) {
            bound.push((name, key));
        } else {
            unresolved.insert(name.clone());
        }
    }
    (bound, unresolved)
}

pub(super) fn unresolved_source_path(
    state: &SchemaState,
    unresolved: &BTreeSet<SqlQualifiedName>,
    known_path: bool,
) -> Option<Vec<String>> {
    if !known_path
        || !unresolved.iter().any(|source| source.schema.is_none())
        || state.search_path.iter().any(|schema| schema == "$user")
    {
        return None;
    }
    Some(view_search_path(state))
}

pub(super) fn unresolved_source_path_limits(
    state: &SchemaState,
    unresolved: &BTreeSet<SqlQualifiedName>,
    path: &[String],
) -> BTreeMap<String, usize> {
    unresolved
        .iter()
        .filter(|source| source.schema.is_none())
        .filter_map(|source| {
            let index = path.iter().position(|schema| {
                state
                    .relations
                    .get(&(schema.clone(), source.name.clone()))
                    .is_some_and(|relation| {
                        !relation.may_be_absent()
                            && relation
                                .view
                                .as_ref()
                                .is_none_or(SchemaView::has_proven_presence)
                    })
            })?;
            (index + 1 < path.len()).then(|| (source.name.clone(), index + 1))
        })
        .collect()
}

pub(super) fn view_search_path(state: &SchemaState) -> Vec<String> {
    // An implicit pg_catalog follows an implicit or first-position pg_temp.
    let mut path = resolve::effective_search_path(state);
    if !path.iter().any(|schema| schema == "pg_catalog") {
        let after_temp = usize::from(path.first().is_some_and(|schema| schema == "pg_temp"));
        path.insert(after_temp, "pg_catalog".into());
    }
    path
}

fn view_source_key(
    state: &SchemaState,
    name: &SqlQualifiedName,
    path: &[String],
) -> Option<RelationKey> {
    if name.schema.is_some() {
        return resolve::relation_key(state, name);
    }
    for schema in path {
        let key = (schema.clone(), name.name.clone());
        if state.relations.contains_key(&key) {
            return Some(key);
        }
        if state.possible_tables.contains_key(&key) {
            return None;
        }
        // Replay does not inventory built-in relations. A pg_-prefixed name
        // can bind in pg_catalog ahead of a later application relation.
        if schema == "pg_catalog" && name.name.starts_with("pg_") {
            return None;
        }
    }
    None
}
pub(super) fn record_possible_destination(
    state: &mut crate::schema_state::SchemaState,
    source: &(String, String),
    destination: (String, String),
    kind: crate::schema_state::SchemaRelationKind,
) {
    if let Some(view) = state
        .relations
        .get_mut(source)
        .and_then(|relation| relation.view.as_mut())
    {
        view.possibly_removed = true;
    }
    super::super::super::apply_table::invalidate_dropped_name(
        state,
        Some(&destination.0),
        &destination.1,
    );
    state.record_possible_creation_kind(destination.clone(), kind);
    state.possible_tables.entry(destination).or_default();
}

pub(super) fn vacated_name(state: &SchemaState, name: &SqlQualifiedName) -> bool {
    name.schema.as_ref().is_some_and(|schema| {
        !state
            .possible_tables
            .contains_key(&(schema.clone(), name.name.clone()))
            && super::super::super::apply_table::is_proven_absent(state, name)
    })
}
