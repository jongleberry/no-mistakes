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
                named::invalidate_domain_type_routines(state, &possible, true, at);
                type_references::invalidate_domain_view_removals(
                    state,
                    std::iter::empty(),
                    &possible,
                    role_domain.as_ref(),
                    at,
                );
                if ambiguous {
                    named::invalidate_possible_domain_cascade(
                        state,
                        &key,
                        &possible,
                        role_domain.as_ref(),
                        at,
                    );
                }
                possible
            } else {
                targets
            };
            for key in uncertain {
                if let Some(proven) = state.domains.get_mut(&key) {
                    *proven = false;
                    state.uncertain_domains.insert(key);
                }
            }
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
