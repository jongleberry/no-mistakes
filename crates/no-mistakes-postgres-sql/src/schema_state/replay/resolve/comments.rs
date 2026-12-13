use super::{poison_all_defined, record_unbound, relation_key};
use crate::idents::stored_identifier;
use crate::schema_state::{
    SchemaCoverageCategory, SchemaProvenance, SchemaState, SqlSchemaEventKind as Kind,
};

/// A role schema or temporary table can precede the apparent binding.
/// Do not apply a definitive write or retire a gap on the fallback table.
pub(in crate::schema_state::replay) fn shadowed_comment(
    state: &mut SchemaState,
    kind: &Kind,
    provenance: &SchemaProvenance,
) -> bool {
    use super::super::{possible_tables::earlier_untracked_binding, steps};
    let table = match kind {
        Kind::CommentTable { table, .. } | Kind::CommentColumn { table, .. } => table,
        _ => return false,
    };
    if table.schema.is_some() {
        return false;
    }
    let key = relation_key(state, table);
    let schema = key.as_ref().map_or("", |key| key.0.as_str());
    if !earlier_untracked_binding(state, schema, &table.name) {
        return false;
    }
    unknown_path_gap(
        state,
        kind,
        &steps::affected_categories(kind),
        "an earlier search_path entry may shadow the comment target",
        provenance,
    );
    true
}

pub(in crate::schema_state::replay) fn unknown_path_gap(
    state: &mut SchemaState,
    kind: &crate::schema_state::SqlSchemaEventKind,
    categories: &[SchemaCoverageCategory],
    reason: &str,
    provenance: &SchemaProvenance,
) {
    let (table, target) = match kind {
        Kind::CommentTable { table, .. } => (table, None),
        Kind::CommentColumn {
            table,
            column,
            comment,
            ..
        } => (table, Some((column, comment))),
        _ => return poison_all_defined(state, categories, reason, provenance),
    };
    // The search path hides the schema, but the table and column names
    // still delimit which comments could have changed.
    for rel in state
        .relations
        .values_mut()
        .filter(|rel| stored_identifier(&rel.name) == stored_identifier(&table.name))
    {
        if let Some((name, comment)) = target {
            let Some(column) = rel
                .columns
                .iter_mut()
                .find(|col| stored_identifier(&col.name) == stored_identifier(name))
            else {
                continue;
            };
            column.comment_uncertain |= column.comment != *comment;
        }
        for category in categories {
            rel.mark_mutation_unknown(*category, reason, provenance);
        }
    }
    record_unbound(state, categories, reason, provenance);
}
