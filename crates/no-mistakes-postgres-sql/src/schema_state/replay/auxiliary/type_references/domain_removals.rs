use crate::schema_state::replay::auxiliary::domains::RoleDomain;
use crate::schema_state::{DomainKey, SchemaProvenance, SchemaState, SchemaView, SqlQualifiedName};
use std::collections::BTreeSet;

pub(in crate::schema_state::replay::auxiliary) fn invalidate_domain_view_removals<'a>(
    state: &mut SchemaState,
    dropped: impl Iterator<Item = &'a DomainKey> + Clone,
    possible: &'a BTreeSet<DomainKey>,
    role_domain: Option<&RoleDomain>,
    at: &SchemaProvenance,
) {
    let targets: Vec<_> = state
        .relations
        .iter()
        .filter_map(|(key, relation)| {
            let view = relation.view.as_ref()?;
            (!view.type_dependencies.is_disjoint(possible)
                || view.type_candidates.iter().any(|candidate| {
                    dropped
                        .clone()
                        .chain(possible)
                        .any(|domain| matches_candidate(view, candidate, domain))
                        || role_domain.is_some_and(|domain| {
                            domain.matches(candidate.schema.as_deref(), &candidate.name)
                        })
                }))
            .then(|| key.clone())
        })
        .collect();
    super::super::views::invalidate_possible_removals(
        state,
        &targets,
        true,
        "view may be removed by a named type cascade",
        at,
    );
}

fn matches_candidate(view: &SchemaView, candidate: &SqlQualifiedName, domain: &DomainKey) -> bool {
    let visible = candidate.schema.is_some()
        || view.type_candidate_search_path.as_ref().is_none_or(|path| {
            domain.0 == "pg_temp"
                || path
                    .iter()
                    .any(|schema| schema == &domain.0 || schema == "$user")
        });
    visible && super::super::named::matches_type_or_array(candidate, domain)
}
