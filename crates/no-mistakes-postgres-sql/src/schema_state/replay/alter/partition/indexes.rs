use super::{RelationKey, SchemaProvenance, SchemaState};
use crate::idents::unwrap_expr;
use crate::schema_state::SchemaIndex;
use sqlparser::ast::Expr;
use std::collections::BTreeSet;

mod matching;
mod propagate;
pub(super) use propagate::attach_indexes;
pub(in crate::schema_state::replay) use propagate::propagate_index;

#[derive(Clone, Copy)]
enum CopyMode<'a> {
    Like,
    Partition,
    Attach(&'a BTreeSet<String>),
}

enum CopyIndex {
    Created(String),
    Reused,
    Unknown,
}

pub(in crate::schema_state::replay) fn copy_indexes(
    state: &mut SchemaState,
    parent: &RelationKey,
    child: &RelationKey,
    attach_partition: bool,
    provenance: &SchemaProvenance,
) {
    let mode = if attach_partition {
        CopyMode::Partition
    } else {
        CopyMode::Like
    };
    for index in indexes_in_creation_order(state, parent) {
        copy_index(state, parent, child, index, mode, provenance);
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
    provenance: &SchemaProvenance,
) -> CopyIndex {
    let name = &index.name;
    let link = (parent.0.clone(), parent.1.clone(), name.clone());
    let attach_partition = !matches!(mode, CopyMode::Like);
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
    let columns = name_columns(&index);
    let new_name = super::super::super::names::allocate_generated_name(
        &child.1,
        (!index.primary).then_some(columns.as_str()),
        label,
        |candidate| {
            super::resolve::schema_name_taken(state, &child.0, candidate)
                || super::super::super::apply_constraints::constraint_name_taken(
                    &state.relations[child],
                    candidate,
                )
        },
    );
    let relation = &state.relations[parent];
    let primary = relation
        .primary_key
        .as_ref()
        .filter(|pk| pk.name == *name)
        .cloned();
    let unique = relation.unique_constraints.get(name).cloned();
    index.creation_order = state.allocate_index_order();
    let target = state
        .relations
        .get_mut(child)
        .expect("existing index target");
    if let Some(mut primary) = primary {
        primary.name.clone_from(&new_name);
        primary.provenance = provenance.clone();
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
    use crate::schema_state::SchemaCoverageCategory as Cat;
    let reason = "partition index attachment depends on unproven index metadata";
    relation
        .coverage
        .mark_unknown(Cat::Indexes, reason, provenance);
    if constraint_backed {
        relation
            .coverage
            .mark_unknown(Cat::Constraints, reason, provenance);
    }
}

fn name_columns(index: &SchemaIndex) -> String {
    let mut taken = BTreeSet::new();
    index
        .keys
        .iter()
        .enumerate()
        .map(|(position, key)| {
            key.column
                .as_deref()
                .or_else(|| {
                    let expression = &index.ast.as_ref()?.columns.get(position)?.column.expr;
                    if let Expr::Function(function) = unwrap_expr(expression) {
                        function
                            .name
                            .0
                            .last()?
                            .as_ident()
                            .map(|ident| ident.value.as_str())
                    } else {
                        None
                    }
                })
                .unwrap_or("expr")
        })
        .chain(index.include_columns.iter().map(String::as_str))
        .map(|base| {
            let name = super::resolve::allocate_name(base, |name| taken.contains(name));
            taken.insert(name.clone());
            name
        })
        .collect::<Vec<_>>()
        .join("_")
}
