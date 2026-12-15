use super::resolve;
use crate::schema_state::objects::InheritanceParentCandidates;
use crate::schema_state::{
    SchemaCoverageCategory as Cat, SchemaProvenance, SchemaState, SqlQualifiedName,
};
use std::collections::BTreeSet;

pub(in crate::schema_state::replay) fn record_create(
    state: &mut SchemaState,
    table: &SqlQualifiedName,
    inherits: &[SqlQualifiedName],
    partition_of: Option<&SqlQualifiedName>,
    categories: &[Cat],
    reason: &str,
    provenance: &SchemaProvenance,
) {
    let schema = resolve::creation_schema(state, table.schema.as_deref());
    let target = SqlQualifiedName {
        schema: Some(schema.clone()),
        name: table.name.clone(),
    };
    let parents: BTreeSet<_> = inherits
        .iter()
        .chain(partition_of)
        .flat_map(|parent| bindings(state, parent))
        .collect();
    let key = (schema, table.name.clone());
    state
        .record_possible_creation_kind(key.clone(), crate::schema_state::SchemaRelationKind::Table);
    state
        .possible_tables
        .entry(key)
        .or_default()
        .extend(parents);
    resolve::apply_scoped_opaque(state, &target, categories, reason, provenance);
    if let Some(parent) = partition_of {
        for (schema, name) in bindings(state, parent) {
            let target = SqlQualifiedName {
                schema: Some(schema),
                name,
            };
            resolve::apply_scoped_opaque(state, &target, &[Cat::Partitions], reason, provenance);
        }
    }
}

pub(in crate::schema_state::replay) fn bindings(
    state: &SchemaState,
    parent: &SqlQualifiedName,
) -> Vec<(String, String)> {
    bindings_with_temporary_presence(state, parent, false)
}

pub(in crate::schema_state::replay) fn bindings_with_temporary_presence(
    state: &SchemaState,
    parent: &SqlQualifiedName,
    temporary_may_be_absent: bool,
) -> Vec<(String, String)> {
    collect_bindings(state, parent, temporary_may_be_absent).0
}

pub(in crate::schema_state::replay) fn replacement_parent_bindings(
    state: &SchemaState,
    parent: &SqlQualifiedName,
) -> InheritanceParentCandidates {
    if let Some(schema) = &parent.schema {
        return InheritanceParentCandidates::required((schema.clone(), parent.name.clone()));
    }
    let (mut keys, untracked) = collect_bindings(state, parent, false);
    if untracked.role_schema {
        let mut possible: BTreeSet<_> = keys.into_iter().collect();
        possible.extend(
            state
                .relations
                .keys()
                .filter(|(_, name)| name == &parent.name)
                .cloned(),
        );
        keys = possible.into_iter().collect();
    }
    InheritanceParentCandidates {
        keys,
        may_survive_without_known_parent: untracked.role_schema || untracked.temporary_schema,
    }
}

#[derive(Default)]
struct UntrackedBindings {
    role_schema: bool,
    temporary_schema: bool,
}

fn collect_bindings(
    state: &SchemaState,
    parent: &SqlQualifiedName,
    temporary_may_be_absent: bool,
) -> (Vec<(String, String)>, UntrackedBindings) {
    if let Some(schema) = &parent.schema {
        return (
            vec![(schema.clone(), parent.name.clone())],
            UntrackedBindings::default(),
        );
    }
    let mut candidates = Vec::new();
    let mut untracked = UntrackedBindings::default();
    for schema in resolve::effective_search_path(state) {
        if may_have_untracked_binding(state, &schema, &parent.name) {
            untracked.role_schema |= schema == "$user";
            untracked.temporary_schema |= schema == "pg_temp";
        }
        let key = (schema, parent.name.clone());
        if let Some(relation) = state.relations.get(&key) {
            let definite = !(temporary_may_be_absent && key.0 == "pg_temp")
                && !state.possibly_removed_tables.contains(&key)
                && !relation.may_be_absent()
                && relation
                    .view
                    .as_ref()
                    .is_none_or(|view| view.has_proven_presence());
            candidates.push(key);
            if definite {
                break;
            }
        } else if state.possible_tables.contains_key(&key) {
            candidates.push(key);
        }
    }
    (candidates, untracked)
}

pub(in crate::schema_state::replay) fn inheritance_parent(
    state: &mut SchemaState,
    child: &(String, String),
    parent: &SqlQualifiedName,
    record_possible_edge: bool,
) -> Option<(String, String)> {
    let resolved = resolve::relation_key(state, parent)
        .filter(|key| !state.possibly_removed_tables.contains(key));
    if resolved.is_none() && record_possible_edge {
        let candidates = bindings(state, parent);
        state
            .possible_tables
            .entry(child.clone())
            .or_default()
            .extend(candidates);
    }
    resolved
}

pub(in crate::schema_state::replay) fn may_have_untracked_binding(
    state: &SchemaState,
    schema: &str,
    name: &str,
) -> bool {
    schema == "$user"
        || (schema == "pg_temp"
            && (state.has_unmodeled_temp_tables || state.unmodeled_temp_names.contains_key(name)))
}
pub(in crate::schema_state::replay) fn earlier_untracked_binding(
    state: &SchemaState,
    schema: &str,
    name: &str,
) -> bool {
    resolve::effective_search_path(state)
        .iter()
        .take_while(|owner| owner.as_str() != schema)
        .any(|owner| super::may_have_untracked_binding(state, owner, name))
}
