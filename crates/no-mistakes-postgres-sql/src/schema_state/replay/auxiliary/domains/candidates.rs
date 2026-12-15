use super::resolve;
use crate::schema_state::{
    is_catalog_builtin_type_name, may_name_generated_array, DomainKey, SchemaRelation, SchemaState,
    SchemaView, SqlQualifiedName,
};
use std::collections::{BTreeMap, BTreeSet};

pub(in crate::schema_state::replay::auxiliary) struct RoleDomain {
    name: String,
    excluded_types: BTreeMap<String, BTreeSet<String>>,
}

impl RoleDomain {
    pub(super) fn new(state: &SchemaState, name: &str) -> Self {
        let mut excluded_types = BTreeMap::<_, BTreeSet<_>>::new();
        let enums = state
            .enums
            .iter()
            .filter(|(_, entry)| !entry.possibly_dropped)
            .map(|(key, _)| key);
        let rows = state
            .relations
            .iter()
            .filter(|(_, relation)| proven_row_type(relation))
            .map(|(key, _)| key);
        let independent = state
            .domains
            .keys()
            .filter(|key| key.1 != name && !state.uncertain_domains.contains(*key));
        for (owner, existing) in enums.chain(rows).chain(independent) {
            if existing == name || may_name_generated_array(existing, name) {
                excluded_types
                    .entry(owner.clone())
                    .or_default()
                    .insert(existing.clone());
            }
        }
        Self {
            name: name.to_owned(),
            excluded_types,
        }
    }

    pub(in crate::schema_state::replay::auxiliary) fn matches(
        &self,
        owner: Option<&str>,
        candidate: &str,
    ) -> bool {
        (candidate == self.name || may_name_generated_array(candidate, &self.name))
            && owner.is_none_or(|owner| !self.excludes(owner, candidate))
    }

    pub(in crate::schema_state::replay::auxiliary) fn excludes(
        &self,
        owner: &str,
        candidate: &str,
    ) -> bool {
        owner == "pg_catalog"
            || self
                .excluded_types
                .get(owner)
                .is_some_and(|names| names.contains(candidate) || names.contains(&self.name))
    }
}

pub(in crate::schema_state::replay::auxiliary) fn possible_bases(
    state: &SchemaState,
    base: &SqlQualifiedName,
    uncertain_binding: bool,
) -> BTreeSet<DomainKey> {
    if !uncertain_binding && !base.name.starts_with('_') {
        return BTreeSet::new();
    }
    let path = if uncertain_binding {
        reachable_schemas(state, &base.name)
    } else {
        resolve::effective_search_path(state)
    };
    let role_schema = path.iter().any(|schema| schema == "$user");
    state
        .domains
        .keys()
        .chain(state.enums.keys())
        .chain(state.relations.keys())
        .filter(|(schema, element)| {
            base.schema.as_ref().map_or_else(
                || role_schema || path.contains(schema),
                |owner| owner == schema,
            ) && ((uncertain_binding && base.name == *element)
                || may_name_generated_array(&base.name, element))
        })
        .cloned()
        .collect()
}

pub(super) fn possible_drop_targets(
    state: &SchemaState,
    name: &SqlQualifiedName,
) -> (BTreeSet<DomainKey>, bool) {
    let path = reachable_schemas(state, &name.name);
    let role_fallback = path.iter().any(|schema| schema == "$user");
    let mut targets: BTreeSet<_> = path
        .into_iter()
        .filter(|schema| !matches!(schema.as_str(), "$user" | "pg_temp"))
        .map(|schema| (schema, name.name.clone()))
        .filter(|key| {
            !state
                .enums
                .get(key)
                .is_some_and(|entry| !entry.possibly_dropped)
                && !state.relations.get(key).is_some_and(proven_row_type)
                && !(key.0 == "pg_catalog" && is_catalog_builtin_type_name(&key.1))
        })
        .collect();
    if role_fallback {
        targets.extend(
            state
                .domains
                .keys()
                .filter(|key| key.1 == name.name)
                .cloned(),
        );
    }
    (targets, role_fallback)
}

pub(super) fn reachable_schemas(state: &SchemaState, name: &str) -> Vec<String> {
    let mut path = resolve::effective_search_path(state);
    // A proven binding prevents every later schema from supplying this name.
    if let Some(position) = path
        .iter()
        .position(|schema| proven_type(state, schema, name))
    {
        path.truncate(position + 1);
    }
    path
}

fn proven_type(state: &SchemaState, schema: &str, name: &str) -> bool {
    let key = (schema.to_owned(), name.to_owned());
    (schema == "pg_catalog" && is_catalog_builtin_type_name(name))
        || state
            .enums
            .get(&key)
            .is_some_and(|entry| !entry.possibly_dropped)
        || (state.domains.contains_key(&key) && !state.uncertain_domains.contains(&key))
        || state.relations.get(&key).is_some_and(proven_row_type)
}

pub(super) fn proven_row_type(relation: &SchemaRelation) -> bool {
    !relation.possibly_absent
        && relation
            .view
            .as_ref()
            .is_none_or(SchemaView::has_proven_identity)
}
