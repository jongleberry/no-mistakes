use super::super::resolve::{
    apply_scoped_opaque, descendant_closure, mark_resolved_gap, relation_key,
};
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
            mark_resolved_gap(state, child, categories, reason, provenance);
        }
    }
}

// A conditional drop or rename can leave a different column under the same
// name. A later unconditional COMMENT can establish its value again.
pub(in crate::schema_state::replay) fn invalidate_displaced_comments(
    state: &mut SchemaState,
    kind: &super::Kind,
    unknown_path: bool,
    provenance: &SchemaProvenance,
) {
    use crate::idents::stored_identifier;
    let super::Kind::OpaqueAlter {
        table,
        only,
        displaced_columns,
        ..
    } = kind
    else {
        return;
    };
    if displaced_columns.is_empty() {
        return;
    }
    let targets = if unknown_path && table.schema.is_none() {
        state
            .relations
            .keys()
            .filter(|key| key.1 == table.name)
            .cloned()
            .collect()
    } else {
        super::super::possible_tables::bindings(state, table)
    };
    for target in targets {
        let keys = if *only {
            vec![target]
        } else {
            descendant_closure(state, target, true)
        };
        for key in keys {
            let Some(relation) = state.relations.get_mut(&key) else {
                continue;
            };
            for column in &mut relation.columns {
                if displaced_columns
                    .iter()
                    .any(|name| stored_identifier(name) == stored_identifier(&column.name))
                {
                    column.comment_uncertain = Some(Box::new(provenance.clone()));
                }
            }
        }
    }
}
