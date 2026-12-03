use super::{resolve, with_target, RelationKey};
use crate::schema_state::SchemaState;

pub(in crate::schema_state::replay) fn clone_partition_triggers(
    state: &mut SchemaState,
    parent: &RelationKey,
    child: &RelationKey,
) {
    let inherited: Vec<_> = state.relations[parent]
        .triggers
        .iter()
        .filter(|(_, trigger)| trigger.row_level)
        .map(|(name, trigger)| {
            let mut trigger = with_target(trigger.clone(), child);
            trigger.inherited_from = Some(parent.clone());
            (name.clone(), trigger)
        })
        .collect();
    let parent_coverage = state.relations[parent].coverage.triggers.clone();
    if let Some(rel) = state.relations.get_mut(child) {
        rel.triggers.extend(inherited);
        if rel.coverage.triggers.is_proven() {
            rel.coverage.triggers = parent_coverage;
        }
    }
}

pub(in crate::schema_state::replay) fn detach_partition_triggers(
    state: &mut SchemaState,
    parent: &RelationKey,
    child: &RelationKey,
) {
    let mut names = std::collections::BTreeSet::new();
    for key in resolve::descendant_closure(state, child.clone(), false) {
        if let Some(rel) = state.relations.get_mut(&key) {
            let origin = if key == *child {
                Some(parent)
            } else {
                rel.partition_of.as_ref()
            };
            rel.triggers.retain(|name, trigger| {
                let inherited = trigger.inherited_from.as_ref() == origin && origin.is_some();
                if inherited && key == *child {
                    names.insert(name.clone());
                }
                !(inherited && names.contains(name))
            });
        }
    }
}
