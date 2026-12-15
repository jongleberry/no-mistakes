use super::super::{columns::bind_type, resolve};
use crate::schema_state::type_identity::qualified_type_identity;
use crate::schema_state::{DomainKey, SchemaProvenance, SchemaState, SqlQualifiedName};
use std::collections::{BTreeMap, BTreeSet};
mod reuse;
use reuse::forget_reused_casts;
mod candidates;
pub(super) use candidates::{possible_bases, RoleDomain};
pub(super) mod drops;
pub(super) use drops::{drop, invalidate_possible_relation_bases_in, shadowed_type};

pub(super) fn create(
    state: &mut SchemaState,
    name: &SqlQualifiedName,
    base: Option<&SqlQualifiedName>,
    base_type: &str,
    conditional: bool,
) {
    let schema = resolve::creation_schema(state, name.schema.as_deref());
    let key = (schema, name.name.clone());
    if conditional && state.domains.contains_key(&key) && !state.uncertain_domains.contains(&key) {
        return;
    }
    if conditional {
        state.dropped_type_names.remove(&key);
        state.domains.insert(key.clone(), false);
        state.uncertain_domains.insert(key.clone());
        if let Some(base) = base {
            let candidates = possible_bases(state, base, true);
            state
                .domain_base_candidates
                .entry(key)
                .or_default()
                .extend(candidates);
        }
        return;
    }
    // A successful redeclaration proves the previous identity is gone, even
    // when the intervening ALTER TYPE was opaque. Old casts cannot bind to it.
    if state.domains.contains_key(&key) {
        forget_reused_casts(state, &key);
    }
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
    let uncertain_row = base.zip(base_key.as_ref()).is_some_and(|(base, binding)| {
        state.relations.get(binding).is_some_and(|relation| {
            !candidates::proven_row_type(relation)
                || state.possibly_removed_tables.contains(binding)
                // Earlier schemas can supply types outside the replayed SQL.
                || (base.schema.is_none()
                    && !(state.search_path_explicit
                        && state.search_path.first() == Some(&binding.0)))
        })
    });
    let base_proven = bind_type(state, base).is_proven();
    // Lookup strips array dimensions for dependencies. Storage keeps them,
    // including when a scalar declaration inherits an array from its parent.
    if base_proven {
        let storage = match &base_key {
            _ if base_type.ends_with("[]") => Some(base_type.to_owned()),
            Some(parent) => state.domain_storage.get(parent).cloned(),
            None => Some(match base {
                Some(name) if name.schema.as_deref() == Some("pg_catalog") => name.name.clone(),
                _ => base_type.to_owned(),
            }),
        };
        if let Some(storage) = storage {
            state.domain_storage.insert(key.clone(), storage);
        }
    }
    if let Some(base) = base_key
        .as_ref()
        .filter(|_| !uncertain_binding && !uncertain_row)
    {
        state.domain_bases.insert(key.clone(), base.clone());
    } else if let Some(base) = base.filter(|_| uncertain_row || !base_proven) {
        let mut candidates = possible_bases(state, base, uncertain_binding);
        if uncertain_row {
            candidates.extend(base_key);
        }
        if !candidates.is_empty() {
            state.domain_base_candidates.insert(key.clone(), candidates);
        }
    }
    state.uncertain_domains.remove(&key);
    state.domains.insert(key, base_proven);
}

pub(super) fn rename_relation_base(state: &mut SchemaState, old: &DomainKey, new: &DomainKey) {
    for base in state.domain_bases.values_mut().filter(|base| *base == old) {
        base.clone_from(new);
    }
    for bases in state.domain_base_candidates.values_mut() {
        if bases.remove(old) {
            bases.insert(new.clone());
        }
    }
}

pub(in crate::schema_state::replay) fn cascade_relation_bases(
    state: &mut SchemaState,
    deleted: &BTreeSet<DomainKey>,
    at: &SchemaProvenance,
) {
    if deleted.is_empty() {
        return;
    }
    let bases: BTreeSet<_> = state
        .domain_bases
        .values()
        .chain(state.domain_base_candidates.values().flatten())
        .filter(|base| deleted.contains(*base))
        .cloned()
        .collect();
    for base in bases {
        super::named::drop_known_type(state, base, true, at);
    }
}

pub(super) fn forget_base(state: &mut SchemaState, key: &DomainKey) {
    state.domain_storage.remove(key);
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
