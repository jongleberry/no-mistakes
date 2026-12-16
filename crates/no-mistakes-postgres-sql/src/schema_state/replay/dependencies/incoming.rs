use super::{SchemaCoverageCategory, SchemaProvenance, SchemaState};

pub(in crate::schema_state::replay) fn invalidate_matching_constraints(
    state: &mut SchemaState,
    matches: impl Fn(&String, &String) -> bool,
    reason: &str,
    provenance: &SchemaProvenance,
) {
    let affected: Vec<_> = state
        .relations
        .iter()
        .filter(|(_, rel)| {
            rel.foreign_keys
                .values()
                .any(|fk| matches(&fk.referenced_schema, &fk.referenced_table))
        })
        .map(|(key, _)| key.clone())
        .collect();
    invalidate_referrers(state, affected, reason, provenance);
}

fn invalidate_referrers(
    state: &mut SchemaState,
    affected: Vec<(String, String)>,
    reason: &str,
    provenance: &SchemaProvenance,
) {
    for key in affected {
        super::super::resolve::mark_resolved_gap(
            state,
            key,
            &[SchemaCoverageCategory::Constraints],
            reason,
            provenance,
        );
    }
}

type Key = (String, String);

// Preserve target order and one gap per (target, referrer), even for a
// referrer with multiple keys to one target or keys to several targets.
pub(in crate::schema_state::replay) fn incoming_by_target<'a>(
    state: &SchemaState,
    targets: impl IntoIterator<Item = &'a Key>,
) -> impl FnMut(&mut SchemaState, &Key, &str, &SchemaProvenance) {
    let mut incoming: std::collections::BTreeMap<Key, Vec<Key>> = targets
        .into_iter()
        .cloned()
        .map(|key| (key, Vec::new()))
        .collect();
    if !incoming.is_empty() {
        for (key, relation) in &state.relations {
            #[cfg(any(test, feature = "test-instrumentation"))]
            crate::statements::work::referrer_relation();
            for fk in relation.foreign_keys.values() {
                let target = (fk.referenced_schema.clone(), fk.referenced_table.clone());
                let Some(keys) = incoming.get_mut(&target) else {
                    continue;
                };
                if keys.last() != Some(key) {
                    keys.push(key.clone());
                }
            }
        }
    }
    move |state, target, reason, at| {
        invalidate_referrers(
            state,
            incoming.remove(target).unwrap_or_default(),
            reason,
            at,
        );
    }
}

#[cfg(test)]
mod tests;
