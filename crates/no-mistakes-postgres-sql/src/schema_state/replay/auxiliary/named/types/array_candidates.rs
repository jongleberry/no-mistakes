use super::super::routine_dependencies::CascadeVisited;
use super::{resolve, Cat, SchemaProvenance, SchemaState, SqlQualifiedName};
use crate::schema_state::replay::auxiliary::domains::RoleDomain;
use crate::schema_state::replay::{alter::expressions, dependencies};
use crate::schema_state::type_identity::canonical_type_name;
use crate::schema_state::{may_name_generated_array, DomainKey, PossibleTypeSchemas};
use std::collections::{BTreeMap, BTreeSet};

const REASON: &str = "column may use a dropped named type or its generated array type";

pub(in crate::schema_state::replay::auxiliary) fn invalidate_possible_domain_cascade(
    state: &mut SchemaState,
    root: &DomainKey,
    possible: &BTreeSet<DomainKey>,
    role_domain: Option<&RoleDomain>,
    at: &SchemaProvenance,
    visited: &mut CascadeVisited,
) {
    let definite = BTreeSet::new();
    invalidate(state, root, &definite, possible, role_domain, at, visited);
    super::super::expression_dependents::drop_named_types(
        state,
        None,
        &definite,
        possible,
        role_domain,
        at,
    );
    if let Some(domain) = role_domain {
        super::super::routine_dependencies::invalidate_role_domain_routines(
            state, domain, at, visited,
        );
    }
}

pub(super) fn invalidate(
    state: &mut SchemaState,
    root: &DomainKey,
    domains: &BTreeSet<DomainKey>,
    possible: &BTreeSet<DomainKey>,
    role_domain: Option<&RoleDomain>,
    at: &SchemaProvenance,
    visited: &mut CascadeVisited,
) {
    let possible_names: BTreeSet<_> = possible
        .iter()
        .map(|key| canonical_type_name(key, ""))
        .collect();
    let mut affected = BTreeMap::new();
    let mut partition_roots = Vec::new();
    for (key, relation) in &state.relations {
        let columns: Vec<_> = relation
            .columns
            .iter()
            .filter(|column| {
                if column
                    .enum_type
                    .as_ref()
                    .is_some_and(|key| possible.contains(key))
                {
                    true
                } else if let Some(domain) = column.domain_type.as_deref() {
                    possible_names.contains(domain.trim_end_matches("[]"))
                } else {
                    column.type_uncertainty.as_ref().is_some_and(|uncertainty| {
                        matches_candidate(
                            &column.data_type,
                            &uncertainty.possible_schemas,
                            root,
                            domains,
                            possible,
                            role_domain,
                        )
                    })
                }
            })
            .collect();
        if relation
            .partition_key_ast
            .as_ref()
            .is_some_and(|expression| {
                columns
                    .iter()
                    .any(|column| expressions::references(expression, &column.name))
            })
        {
            partition_roots.push(key.clone());
        }
        if !columns.is_empty() {
            affected.insert(
                key.clone(),
                columns
                    .into_iter()
                    .map(|column| column.name.clone())
                    .collect(),
            );
        }
    }
    let mut incoming = dependencies::incoming_by_target(state, affected.keys());
    for key in affected.keys() {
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
            REASON,
            at,
        );
        incoming(state, key, REASON, at);
    }
    if !partition_roots.is_empty() {
        withhold_partition_trees(state, partition_roots, at, visited);
    }
    super::super::super::views::columns::column_dependents_in(state, &affected, false, at, visited);
}

fn withhold_partition_trees(
    state: &mut SchemaState,
    roots: Vec<(String, String)>,
    at: &SchemaProvenance,
    visited: &mut CascadeVisited,
) {
    let partitions: BTreeSet<_> = roots
        .into_iter()
        .flat_map(|root| resolve::descendant_closure(state, root, false))
        .collect();
    for key in &partitions {
        let relation = state.relations.get_mut(key).expect("existing partition");
        relation.possibly_absent = true;
        for category in Cat::ALL {
            relation.coverage.mark_unknown(category, REASON, at);
        }
        state.sync_relation_namespace(key);
    }
    dependencies::invalidate_possible_relation_dependencies(state, &partitions, at);
    super::super::super::views::invalidate_possible_removals_in(
        state,
        &partitions.into_iter().collect::<Vec<_>>(),
        true,
        REASON,
        at,
        visited,
    );
}

fn matches_candidate(
    data_type: &str,
    possible_schemas: &PossibleTypeSchemas,
    root: &DomainKey,
    domains: &BTreeSet<DomainKey>,
    possible: &BTreeSet<DomainKey>,
    role_domain: Option<&RoleDomain>,
) -> bool {
    let base_type = data_type.strip_suffix("[]").unwrap_or(data_type);
    let parts = crate::decoded_parts(base_type);
    let (schema, name) = match parts.as_slice() {
        [name] => (None, name),
        [schema, name] => (Some(schema), name),
        _ => return false,
    };
    let path = match possible_schemas {
        PossibleTypeSchemas::ShadowedEnum(schemas) => {
            return schema.is_none()
                && std::iter::once(root)
                    .chain(domains)
                    .chain(possible)
                    .any(|(owner, element)| {
                        name == element
                            && schemas
                                .iter()
                                .any(|schema| schema == owner || schema == "$user")
                    });
        }
        PossibleTypeSchemas::UnknownKey => None,
        PossibleTypeSchemas::Unresolved(path) => path.as_deref(),
    };
    let owner_visible = |owner: &str| match schema {
        Some(schema) => schema == owner,
        None => path.is_none_or(|path| {
            owner == "pg_temp"
                || path
                    .iter()
                    .any(|schema| schema == owner || schema == "$user")
        }),
    };
    role_domain.is_some_and(|domain| domain.matches(schema.map(String::as_str), name))
        || (owner_visible(&root.0) && may_name_generated_array(name, &root.1))
        || domains.iter().chain(possible).any(|(owner, element)| {
            owner_visible(owner) && (name == element || may_name_generated_array(name, element))
        })
}
