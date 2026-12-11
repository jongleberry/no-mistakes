use super::{RelationKey, SchemaProvenance, SchemaState};
use crate::schema_state::{SchemaCoverageCategory as Cat, SchemaIndex, SchemaRelationKind};
use std::collections::BTreeSet;

mod expression_names;
mod matching;
mod occupied;
mod propagate;
pub(in crate::schema_state::replay) use occupied::OccupiedIndexNames;
pub(super) use propagate::attach_indexes;
pub(in crate::schema_state::replay) use propagate::propagate_index;

#[derive(Clone, Copy)]
pub(in crate::schema_state::replay) enum CopyMode<'a> {
    Like { comments: bool },
    Partition,
    Attach(&'a BTreeSet<String>),
}

enum CopyIndex {
    Created(String),
    Reused,
    Skipped,
    Unknown,
}

pub(in crate::schema_state::replay) fn copy_indexes(
    state: &mut SchemaState,
    parent: &RelationKey,
    child: &RelationKey,
    mode: CopyMode<'_>,
    occupied: &mut OccupiedIndexNames,
    provenance: &SchemaProvenance,
) {
    if matches!(mode, CopyMode::Partition) && propagate::has_unresolved_primary_index(state, parent)
    {
        mark_attachment_unknown(
            state.relations.get_mut(child).expect("existing partition"),
            true,
            provenance,
        );
    }
    for index in indexes_in_creation_order(state, parent) {
        copy_index(state, parent, child, index, mode, occupied, provenance);
    }
}

fn indexes_in_creation_order(state: &SchemaState, parent: &RelationKey) -> Vec<SchemaIndex> {
    let mut indexes: Vec<_> = state.relations[parent].indexes.values().cloned().collect();
    indexes.sort_by_key(|index| index.creation_order);
    indexes
}

fn copy_index(
    state: &mut SchemaState,
    parent: &RelationKey,
    child: &RelationKey,
    mut index: SchemaIndex,
    mode: CopyMode<'_>,
    occupied: &mut OccupiedIndexNames,
    provenance: &SchemaProvenance,
) -> CopyIndex {
    if state.relations[child].kind == SchemaRelationKind::ForeignTable {
        return CopyIndex::Skipped;
    }
    index.needs_explicit_validation = false;
    let name = &index.name;
    let link = (parent.0.clone(), parent.1.clone(), name.clone());
    let attach_partition = !matches!(mode, CopyMode::Like { .. });
    if attach_partition {
        let excluded = match mode {
            CopyMode::Attach(excluded) => Some(excluded),
            _ => None,
        };
        let relation = state.relations.get_mut(child).expect("existing partition");
        match matching::attachment_candidate(relation, &index, &link, excluded) {
            matching::Candidate::Reusable(name) => {
                relation
                    .indexes
                    .get_mut(&name)
                    .expect("existing index")
                    .partition_of = Some(link);
                return CopyIndex::Reused;
            }
            matching::Candidate::Unknown => {
                mark_attachment_unknown(relation, index.constraint_backed, provenance);
                occupied.mark_uncertain(&child.0);
                return CopyIndex::Unknown;
            }
            matching::Candidate::Absent => {}
        }
    }
    let label = if index.primary {
        "pkey"
    } else if index.constraint_backed {
        "key"
    } else {
        "idx"
    };
    let columns = expression_names::name_columns(&index);
    let Some((new_name, name_uncertain)) = occupied.allocate(
        state,
        child,
        (!index.primary).then_some(columns.as_str()),
        label,
        index.constraint_backed,
    ) else {
        let reason = "generated index name may be occupied by a conditional view move";
        super::super::super::resolve::apply_additive_index_opaque(
            state,
            child.clone(),
            reason,
            provenance,
        );
        if index.constraint_backed {
            let coverage = &mut state
                .relations
                .get_mut(child)
                .expect("existing index target")
                .coverage;
            if index.primary {
                coverage.mark_unknown(Cat::Constraints, reason, provenance);
            } else {
                coverage.mark_non_primary_constraint_unknown(reason, provenance);
            }
        }
        return CopyIndex::Unknown;
    };
    let relation = &state.relations[parent];
    let primary = relation
        .primary_key
        .as_ref()
        .filter(|pk| pk.name == *name)
        .cloned();
    let unique = relation.unique_constraints.get(name).cloned();
    index.name_uncertain = name_uncertain;
    index.creation_order = state.allocate_index_order();
    let target = state
        .relations
        .get_mut(child)
        .expect("existing index target");
    if let Some(mut primary) = primary {
        primary.name.clone_from(&new_name);
        primary.provenance = provenance.clone();
        primary.uncertain_name_base = None;
        for column in &mut target.columns {
            if primary.columns.contains(&column.name) {
                column.nullable = false;
            }
        }
        target.primary_key = Some(primary);
    }
    if let Some(mut unique) = unique {
        unique.name.clone_from(&new_name);
        unique.provenance = provenance.clone();
        target.unique_constraints.insert(new_name.clone(), unique);
    }
    index.name.clone_from(&new_name);
    index.provenance = provenance.clone();
    if !matches!(mode, CopyMode::Like { comments: true }) {
        index.comment = None;
    }
    index.comment_provenance = index.comment.as_ref().map(|_| provenance.clone());
    index.partition_of = attach_partition.then_some(link);
    super::super::expressions::render_index(&mut index, child);
    target.indexes.insert(new_name.clone(), index);
    CopyIndex::Created(new_name)
}

fn mark_attachment_unknown(
    relation: &mut crate::schema_state::SchemaRelation,
    constraint_backed: bool,
    provenance: &SchemaProvenance,
) {
    let reason = "partition index attachment depends on unproven index metadata";
    relation.mark_unknown(Cat::Indexes, reason, provenance);
    if constraint_backed {
        relation.mark_unknown(Cat::Constraints, reason, provenance);
    }
}
