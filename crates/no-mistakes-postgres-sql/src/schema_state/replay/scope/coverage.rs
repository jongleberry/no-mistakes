use super::super::resolve::{apply_scoped_opaque, descendant_closure, relation_key};
use crate::schema_state::{
    SchemaCoverageCategory as Cat, SchemaProvenance, SchemaState, SqlQualifiedName,
};

pub(in crate::schema_state::replay) fn mark_table_change(
    state: &mut SchemaState,
    table: &SqlQualifiedName,
    only: bool,
    categories: &[Cat],
    reason: &str,
    provenance: &SchemaProvenance,
) {
    mark_change(
        state,
        table,
        Descendants::new(only, true),
        categories,
        reason,
        provenance,
    );
}

pub(in crate::schema_state::replay) fn mark_index_change(
    state: &mut SchemaState,
    table: &SqlQualifiedName,
    only: bool,
    reason: &str,
    provenance: &SchemaProvenance,
) {
    mark_change(
        state,
        table,
        Descendants::new(only, false),
        &[Cat::Indexes],
        reason,
        provenance,
    );
}

pub(super) fn mark_partition_change(
    state: &mut SchemaState,
    table: &SqlQualifiedName,
    categories: &[Cat],
    reason: &str,
    provenance: &SchemaProvenance,
) {
    mark_change(
        state,
        table,
        Descendants::Partitions,
        categories,
        reason,
        provenance,
    );
}

enum Descendants {
    None,
    Partitions,
    All,
}

impl Descendants {
    fn new(only: bool, include_inheritance: bool) -> Self {
        match (only, include_inheritance) {
            (true, _) => Self::None,
            (false, false) => Self::Partitions,
            (false, true) => Self::All,
        }
    }
}

fn mark_change(
    state: &mut SchemaState,
    table: &SqlQualifiedName,
    descendants: Descendants,
    categories: &[Cat],
    reason: &str,
    provenance: &SchemaProvenance,
) {
    let key = relation_key(state, table);
    apply_scoped_opaque(state, table, categories, reason, provenance);
    if let Some(target) = key.filter(|_| !matches!(descendants, Descendants::None)) {
        for child in descendant_closure(state, target, matches!(descendants, Descendants::All))
            .into_iter()
            .skip(1)
        {
            let relation = state
                .relations
                .get_mut(&child)
                .expect("existing descendant");
            for category in categories {
                relation.mark_unknown(*category, reason, provenance);
            }
        }
    }
}
