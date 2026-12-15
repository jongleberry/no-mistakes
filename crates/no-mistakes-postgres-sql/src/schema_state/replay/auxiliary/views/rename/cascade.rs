use super::{resolve, RelationKey};
use crate::schema_state::view_moves::PossibleViewRename;
use crate::schema_state::{SchemaProvenance, SchemaRelationKind, SchemaState};
use std::collections::{BTreeMap, BTreeSet};

pub(super) fn record_destination(
    state: &mut SchemaState,
    source: &RelationKey,
    destination: &RelationKey,
    kind: SchemaRelationKind,
    at: &SchemaProvenance,
) {
    let source_step = state
        .relations
        .get(source)
        .filter(|rel| rel.kind == kind && !state.possible_tables.contains_key(source))
        .and_then(|rel| rel.provenance.replay_step);
    let proof = source_step.zip(at.replay_step).filter(|_| {
        !resolve::schema_name_taken(state, &destination.0, &destination.1)
            && !super::super::super::super::names::possibly_occupied(
                state,
                &destination.0,
                &destination.1,
            )
    });
    if let Some((source_step, rename_step)) = proof {
        state.possible_view_renames.insert(
            destination.clone(),
            PossibleViewRename {
                source: source.clone(),
                source_step,
                rename_step,
                kind,
            },
        );
    } else {
        state.possible_view_renames.remove(destination);
    }
}

pub(in crate::schema_state::replay::auxiliary::views) fn retire_cascade_destinations(
    state: &mut SchemaState,
    deleted: &BTreeSet<RelationKey>,
) -> BTreeSet<RelationKey> {
    if state.possible_view_renames.is_empty() {
        return BTreeSet::new();
    }
    // A later operation may introduce another occupant at the destination.
    let mut rename_only = BTreeMap::<_, bool>::new();
    for gap in &state.opaque_statements {
        if let Some(target) = &gap.target {
            if let Some(rename) = state.possible_view_renames.get(target) {
                let same_rename = gap.replay_step == Some(rename.rename_step);
                rename_only
                    .entry(target)
                    .and_modify(|only| *only &= same_rename)
                    .or_insert(same_rename);
            }
        } else if !gap.preserves_namespace && !gap.categories.is_empty() {
            return BTreeSet::new();
        }
    }
    let retired: BTreeSet<_> = state
        .possible_view_renames
        .iter()
        .filter(|(destination, rename)| {
            rename_only.get(*destination) == Some(&true)
                && !state.relations.contains_key(*destination)
                && state
                    .possible_creation_kinds
                    .get(*destination)
                    .map(Vec::as_slice)
                    == Some(&[rename.kind])
                && deleted.contains(&rename.source)
                && state
                    .relations
                    .get(&rename.source)
                    .is_some_and(|source| source.provenance.replay_step == Some(rename.source_step))
        })
        .map(|(destination, _)| destination.clone())
        .collect();
    for destination in &retired {
        state.possible_view_renames.remove(destination);
        state.possible_tables.remove(destination);
        state.possible_creation_kinds.remove(destination);
    }
    retired
}
