use crate::schema_state::{SchemaIndex, SchemaRelation};
use std::collections::BTreeSet;

pub(super) enum Candidate {
    Reusable(String),
    Unknown,
    Absent,
}

pub(super) fn attachment_candidate(
    relation: &SchemaRelation,
    parent: &SchemaIndex,
    link: &(String, String, String),
    excluded: Option<&BTreeSet<String>>,
) -> Candidate {
    let candidate = relation
        .indexes
        .values()
        .filter(|index| {
            index.partition_of.as_ref() == Some(link)
                || (index.partition_of.is_none()
                    && excluded.is_none_or(|names| !names.contains(&index.name))
                    && same_index_shape(index, parent))
        })
        .min_by_key(|index| (index.partition_of.is_none(), index.creation_order));
    match candidate {
        Some(index) if index.partition_of.is_some() => Candidate::Reusable(index.name.clone()),
        Some(index)
            if parent
                .keys
                .iter()
                .chain(&index.keys)
                .any(|key| key.opclass.is_some()) =>
        {
            Candidate::Unknown
        }
        _ if !relation.coverage.indexes.is_proven() => Candidate::Unknown,
        Some(index) => Candidate::Reusable(index.name.clone()),
        None => Candidate::Absent,
    }
}

fn same_index_shape(left: &SchemaIndex, right: &SchemaIndex) -> bool {
    left.unique == right.unique
        && left.primary == right.primary
        && left.constraint_backed == right.constraint_backed
        && left.immediate == right.immediate
        && left.access_method == right.access_method
        && left.include_columns == right.include_columns
        && left.predicate == right.predicate
        && nulls_distinct(left) == nulls_distinct(right)
        && left.keys.len() == right.keys.len()
        && left.keys.iter().zip(&right.keys).all(|(left, right)| {
            left.column == right.column
                && (left.column.is_some() || left.expression == right.expression)
        })
}

fn nulls_distinct(index: &SchemaIndex) -> bool {
    index
        .ast
        .as_ref()
        .and_then(|ast| ast.nulls_distinct)
        .unwrap_or(true)
}
