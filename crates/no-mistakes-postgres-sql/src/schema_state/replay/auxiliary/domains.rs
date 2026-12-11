use super::super::{columns::bind_type, resolve};
use crate::schema_state::type_identity::qualified_type_identity;
use crate::schema_state::{DomainKey, SchemaState, SqlQualifiedName};
use std::collections::{BTreeMap, BTreeSet};

mod candidates;
pub(super) use candidates::{possible_bases, RoleDomain};
mod drops;
pub(super) use drops::drop;

pub(super) fn create(
    state: &mut SchemaState,
    name: &SqlQualifiedName,
    base: Option<&SqlQualifiedName>,
) {
    let schema = resolve::creation_schema(state, name.schema.as_deref());
    let base_proven = bind_type(state, base).is_proven();
    let key = (schema, name.name.clone());
    state.dropped_type_names.remove(&key);
    let base_key = base.and_then(|base| {
        qualified_type_identity(
            state,
            base.schema.as_deref(),
            &base.name,
            &state.search_path,
        )
    });
    forget_base(state, &key);
    let uncertain_binding = base.zip(base_key.as_ref()).is_some_and(|(base, binding)| {
        base.schema.is_none() && state.uncertain_domains.contains(binding)
    });
    // Track edges only for base types handled by the named-type cascade.
    if let Some(base) = base_key.filter(|base| {
        !uncertain_binding && (state.enums.contains_key(base) || state.domains.contains_key(base))
    }) {
        state.domain_bases.insert(key.clone(), base);
    } else if let Some(base) = base.filter(|_| !base_proven) {
        let candidates = possible_bases(state, base, uncertain_binding);
        if !candidates.is_empty() {
            state.domain_base_candidates.insert(key.clone(), candidates);
        }
    }
    state.uncertain_domains.remove(&key);
    state.domains.insert(key, base_proven);
}

pub(super) fn forget_base(state: &mut SchemaState, key: &DomainKey) {
    state.domain_bases.remove(key);
    state.domain_base_candidates.remove(key);
}

pub(super) fn invalidate_drop(state: &mut SchemaState, name: &SqlQualifiedName, cascade: bool) {
    for (key, proven) in &mut state.domains {
        if cascade || key.1 == name.name {
            *proven = false;
            state.uncertain_domains.insert(key.clone());
        }
    }
}

pub(super) struct DomainCascade {
    pub(super) dropped: BTreeSet<DomainKey>,
    pub(super) possible: BTreeSet<DomainKey>,
}

pub(super) fn remove_cascading_domains(state: &mut SchemaState, root: &DomainKey) -> DomainCascade {
    let cascade = cascading_domains(state, root);
    for key in &cascade.dropped {
        state.domains.remove(key);
        forget_base(state, key);
        state.uncertain_domains.remove(key);
    }
    for key in &cascade.possible {
        state.domains.insert(key.clone(), false);
        state.uncertain_domains.insert(key.clone());
    }
    cascade
}

fn cascading_domains(state: &SchemaState, root: &DomainKey) -> DomainCascade {
    let mut dependents = BTreeMap::<_, Vec<_>>::new();
    for (domain, base) in &state.domain_bases {
        dependents.entry(base).or_default().push((domain, false));
    }
    for (domain, candidates) in &state.domain_base_candidates {
        for candidate in candidates {
            dependents
                .entry(candidate)
                .or_default()
                .push((domain, true));
        }
    }
    let mut dropped = BTreeSet::new();
    let mut possible = BTreeSet::new();
    let mut pending = vec![(root, false)];
    while let Some((base, uncertain)) = pending.pop() {
        let seen = if uncertain {
            &mut possible
        } else {
            &mut dropped
        };
        if seen.insert(base.clone()) {
            pending.extend(
                dependents
                    .get(base)
                    .into_iter()
                    .flatten()
                    .map(|&(domain, candidate)| (domain, uncertain || candidate)),
            );
        }
    }
    possible.retain(|key| !dropped.contains(key));
    dropped.retain(|key| state.domains.contains_key(key));
    DomainCascade { dropped, possible }
}
