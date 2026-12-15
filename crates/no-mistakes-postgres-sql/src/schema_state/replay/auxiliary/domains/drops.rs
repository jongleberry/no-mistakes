use super::candidates::{possible_drop_targets, RoleDomain};
use super::{cascading_domains, invalidate_drop, qualified_type_identity, resolve};
use crate::schema_state::replay::auxiliary::{named, type_references};
use crate::schema_state::{
    DomainKey, SchemaCoverageCategory, SchemaProvenance, SchemaState, SqlQualifiedName,
};
use std::collections::BTreeSet;

pub(in crate::schema_state::replay::auxiliary) fn drop(
    state: &mut SchemaState,
    name: &SqlQualifiedName,
    cascade: bool,
    conditional: bool,
    at: &SchemaProvenance,
) {
    if let Some(key) = qualified_type_identity(
        state,
        name.schema.as_deref(),
        &name.name,
        &state.search_path,
    )
    .filter(|key| state.domains.contains_key(key))
    {
        let ambiguous = name.schema.is_none() && state.uncertain_domains.contains(&key);
        if conditional || ambiguous {
            let (targets, role_fallback) = if ambiguous {
                possible_drop_targets(state, name)
            } else {
                (BTreeSet::from([key.clone()]), false)
            };
            let uncertain = if cascade {
                let possible = possible_cascade_targets(state, &targets);
                let role_domain = role_fallback.then(|| RoleDomain::new(state, &name.name));
                let mut visited = named::CascadeVisited::default();
                named::invalidate_domain_type_routines_in(state, &possible, true, at, &mut visited);
                type_references::invalidate_domain_view_removals_in(
                    state,
                    std::iter::empty(),
                    &possible,
                    role_domain.as_ref(),
                    at,
                    &mut visited,
                );
                if ambiguous {
                    named::invalidate_possible_domain_cascade(
                        state,
                        &key,
                        &possible,
                        role_domain.as_ref(),
                        at,
                        &mut visited,
                    );
                }
                possible
            } else {
                targets
            };
            mark_uncertain_domains(state, uncertain);
            if ambiguous {
                return;
            }
        } else {
            named::drop_known_type(state, key, cascade, at);
            return;
        }
    }
    if cascade {
        resolve::poison_all_defined(
            state,
            &SchemaCoverageCategory::ALL,
            "cascading domain drop has schema-wide effects",
            at,
        );
        invalidate_drop(state, name, cascade);
    }
}

pub(in crate::schema_state::replay::auxiliary) fn invalidate_possible_relation_bases_in(
    state: &mut SchemaState,
    roots: &BTreeSet<DomainKey>,
    at: &SchemaProvenance,
    visited: &mut named::CascadeVisited,
) {
    let direct: BTreeSet<_> = state
        .domain_bases
        .iter()
        .filter(|(_, base)| roots.contains(*base))
        .map(|(domain, _)| domain)
        .chain(
            state
                .domain_base_candidates
                .iter()
                .filter(|(_, bases)| !bases.is_disjoint(roots))
                .map(|(domain, _)| domain),
        )
        .filter(|domain| visited.domains.insert((*domain).clone()))
        .cloned()
        .collect();
    invalidate_candidates(state, &direct, at, visited);
}

pub(in crate::schema_state::replay::auxiliary) fn shadowed_type(
    state: &mut SchemaState,
    key: DomainKey,
    event: &crate::schema_state::SqlSchemaAuxiliaryEvent,
    cascade: bool,
    at: &SchemaProvenance,
) {
    super::super::uncertain::invalidate_named_mutation(state, event, true, at);
    let roots = BTreeSet::from([key]);
    if cascade {
        invalidate_candidates(state, &roots, at, &mut named::CascadeVisited::default());
    } else {
        mark_uncertain_domains(state, roots);
    }
}

fn invalidate_candidates(
    state: &mut SchemaState,
    direct: &BTreeSet<DomainKey>,
    at: &SchemaProvenance,
    visited: &mut named::CascadeVisited,
) {
    let Some(first) = direct.first() else {
        return;
    };
    let possible = possible_cascade_targets(state, direct);
    visited.domains.extend(possible.iter().cloned());
    named::invalidate_domain_type_routines_in(state, &possible, true, at, visited);
    type_references::invalidate_domain_view_removals_in(
        state,
        std::iter::empty(),
        &possible,
        None,
        at,
        visited,
    );
    named::invalidate_possible_domain_cascade(state, first, &possible, None, at, visited);
    mark_uncertain_domains(state, possible);
}

fn mark_uncertain_domains(state: &mut SchemaState, domains: BTreeSet<DomainKey>) {
    for key in domains {
        if let Some(proven) = state.domains.get_mut(&key) {
            *proven = false;
            state.uncertain_domains.insert(key);
        }
    }
}

fn possible_cascade_targets(
    state: &SchemaState,
    targets: &BTreeSet<DomainKey>,
) -> BTreeSet<DomainKey> {
    targets
        .iter()
        .flat_map(|key| {
            let cascade = cascading_domains(state, key);
            cascade.dropped.into_iter().chain(cascade.possible)
        })
        .chain(targets.iter().cloned())
        .collect()
}

// DROP TYPE also accepts domains. Resolve the name before invalidating it,
// so an earlier enum or row type shields later domains on the path.
fn possible_type_drop(
    state: &mut SchemaState,
    name: &SqlQualifiedName,
    known_path: bool,
    cascade: bool,
) -> BTreeSet<DomainKey> {
    let targets = if let Some(schema) = &name.schema {
        BTreeSet::from([(schema.clone(), name.name.clone())])
    } else {
        let path = super::candidates::reachable_schemas(state, &name.name);
        if known_path && !path.iter().any(|schema| schema == "$user") {
            path.into_iter()
                .map(|schema| (schema, name.name.clone()))
                .collect()
        } else {
            state
                .domains
                .keys()
                .chain(state.enums.keys())
                .filter(|key| key.1 == name.name)
                .cloned()
                .collect()
        }
    };
    let affected = if cascade {
        possible_cascade_targets(state, &targets)
    } else {
        targets.clone()
    };
    mark_uncertain_domains(state, affected);
    targets
}

pub(in crate::schema_state::replay::auxiliary) fn mutation_targets(
    state: &mut SchemaState,
    name: &SqlQualifiedName,
    known_path: bool,
    drop_cascade: Option<bool>,
) -> Option<BTreeSet<DomainKey>> {
    match drop_cascade {
        Some(cascade) => Some(possible_type_drop(state, name, known_path, cascade)),
        None => known_path
            .then(|| named::enum_key(state, name))
            .flatten()
            .map(|key| [key].into()),
    }
}
