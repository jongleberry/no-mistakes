use super::{resolve, with_target, RelationKey};
use crate::schema_state::{SchemaState, SchemaTrigger, SchemaTriggerMode};
use std::collections::BTreeSet;

pub(in crate::schema_state::replay) fn clone_partition_triggers(
    state: &mut SchemaState,
    parent: &RelationKey,
    child: &RelationKey,
) {
    let inherited: Vec<_> = state.relations[parent]
        .triggers
        .iter()
        .filter(|(_, trigger)| trigger.row_level)
        .map(|(name, trigger)| (name.clone(), inherited_trigger(trigger, parent, child)))
        .collect();
    let parent_coverage = state.relations[parent].coverage.triggers.clone();
    if let Some(rel) = state.relations.get_mut(child) {
        for (name, trigger) in inherited {
            rel.triggers.entry(name).or_insert(trigger);
        }
        if rel.coverage.triggers.is_proven() {
            rel.coverage.triggers = parent_coverage;
        }
    }
}

pub(super) fn clone_partition_trigger(
    state: &mut SchemaState,
    parent: &RelationKey,
    child: &RelationKey,
    name: &str,
) {
    let trigger = inherited_trigger(&state.relations[parent].triggers[name], parent, child);
    let relation = state.relations.get_mut(child).expect("known partition");
    relation.triggers.insert(name.to_string(), trigger);
}

fn inherited_trigger(
    trigger: &SchemaTrigger,
    parent: &RelationKey,
    child: &RelationKey,
) -> SchemaTrigger {
    let mut trigger = with_target(trigger.clone(), child);
    trigger.inherited_from = Some(parent.clone());
    trigger.comment = None;
    trigger
}

pub(in crate::schema_state::replay) fn detach_partition_triggers(
    state: &mut SchemaState,
    parent: &RelationKey,
    child: &RelationKey,
) {
    let mut names = BTreeSet::new();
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

pub(super) fn set_trigger_mode(
    state: &mut SchemaState,
    key: &RelationKey,
    selected: Option<&str>,
    mode: SchemaTriggerMode,
    only: bool,
) {
    let mut row_triggers = BTreeSet::new();
    if let Some(relation) = state.relations.get_mut(key) {
        for (name, trigger) in &mut relation.triggers {
            if selected.is_none_or(|selected| selected == name) {
                trigger.mode = mode;
                if trigger.row_level {
                    row_triggers.insert(name.clone());
                }
            }
        }
    }
    if only || row_triggers.is_empty() {
        return;
    }
    for key in resolve::descendant_closure(state, key.clone(), false)
        .into_iter()
        .skip(1)
    {
        if let Some(relation) = state.relations.get_mut(&key) {
            for (name, trigger) in &mut relation.triggers {
                if trigger.inherited_from.is_some() && row_triggers.contains(name) {
                    trigger.mode = mode;
                }
            }
        }
    }
}
