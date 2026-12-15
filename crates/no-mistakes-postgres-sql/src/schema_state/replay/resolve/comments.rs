use super::{poison_all_defined, record_unbound};
use crate::idents::stored_identifier;
use crate::schema_state::{
    SchemaCoverageCategory, SchemaProvenance, SchemaState, SqlSchemaEventKind as Kind,
};

mod conditional;
pub(in crate::schema_state::replay) use conditional::apply_conditional_view_comment;

pub(in crate::schema_state::replay) fn apply_view_comment(
    state: &mut SchemaState,
    name: &super::SqlQualifiedName,
    comment: &Option<String>,
    at: &SchemaProvenance,
) {
    if name.schema.is_none() {
        let bindings = super::super::possible_tables::replacement_parent_bindings(state, name);
        if bindings.may_survive_without_known_parent || bindings.keys.len() > 1 {
            for key in bindings.keys {
                if let Some(view) = state
                    .relations
                    .get_mut(&key)
                    .filter(|rel| rel.view.is_some() && rel.comment != *comment)
                {
                    view.mark_mutation_unknown(SchemaCoverageCategory::TableComments, SHADOWED, at);
                }
            }
            return;
        }
    }
    if let Some(view) = super::existing_mut(state, name).filter(|rel| rel.view.is_some()) {
        view.comment.clone_from(comment);
        view.comment_provenance = Some(at.clone());
        view.coverage.table_comments = crate::schema_state::CategoryCoverage::Proven;
        let key = (view.schema.clone(), view.name.clone());
        conditional::retire_view_comment_gaps(state, &key);
    }
}

/// A role schema or temporary table can precede the apparent binding.
/// Do not apply a definitive write or retire a gap on the fallback table.
pub(in crate::schema_state::replay) fn shadowed_comment(
    state: &mut SchemaState,
    kind: &Kind,
    provenance: &SchemaProvenance,
) -> bool {
    let (table, target) = match kind {
        Kind::CommentTable { table, .. } => (table, None),
        Kind::CommentColumn {
            table,
            column,
            comment,
            ..
        } => (table, Some((column, comment))),
        _ => return false,
    };
    let unresolved = super::relation_key(state, table).is_none();
    if unresolved && executed_comment(kind) {
        super::comment_targets::record(state, table, false, provenance);
    }
    if table.schema.is_some() {
        return false;
    }
    // Stop at the first definite binding. Only an earlier role schema can
    // extend the candidates beyond the known path.
    let bindings = super::super::possible_tables::replacement_parent_bindings(state, table);
    if !bindings.may_survive_without_known_parent {
        return false;
    }
    // A selected migration can refer to a relation created outside replay.
    // A role schema can be any schema, but a temp shadow alone cannot widen
    // the permanent search path.
    if unresolved {
        let category = if target.is_some() {
            SchemaCoverageCategory::ColumnComments
        } else {
            SchemaCoverageCategory::TableComments
        };
        if state.search_path.iter().any(|name| name == "$user") {
            record_unbound(state, &[category], SHADOWED, provenance);
        } else {
            for schema in super::effective_search_path(state) {
                if schema != "pg_temp" {
                    super::gaps::record_gap(
                        state,
                        (schema, table.name.clone()),
                        &[category],
                        SHADOWED,
                        provenance,
                        false,
                    );
                }
            }
        }
    }
    for key in bindings.keys {
        let Some(rel) = state.relations.get_mut(&key) else {
            continue;
        };
        if let Some((name, comment)) = target {
            if let Some(column) = rel
                .columns
                .iter_mut()
                .find(|col| stored_identifier(&col.name) == stored_identifier(name))
            {
                if column.comment != *comment {
                    column.comment_uncertain = Some(Box::new(provenance.clone()));
                }
            }
        } else {
            rel.mark_mutation_unknown(SchemaCoverageCategory::TableComments, SHADOWED, provenance);
        }
    }
    true
}

const SHADOWED: &str = "an earlier search_path entry may shadow the comment target";

// A conditional table comment is already an opaque event. Conditional column
// comments keep their own event for coverage, but the guard can skip the write.
fn executed_comment(kind: &Kind) -> bool {
    !matches!(
        kind,
        Kind::CommentColumn {
            conditional: true,
            ..
        }
    )
}

// Keep the uncertainty on the column until replay finishes. A later
// definitive comment can settle just that column, including after a rename.
pub(in crate::schema_state::replay) fn finish_comments(state: &mut SchemaState) {
    for rel in state.relations.values_mut() {
        if rel.coverage.column_comments.is_proven() {
            if let Some(at) = rel
                .columns
                .iter()
                .find_map(|col| col.comment_uncertain.as_deref())
            {
                rel.coverage.mark_mutation_unknown(
                    SchemaCoverageCategory::ColumnComments,
                    SHADOWED,
                    at,
                );
            }
        }
    }
}

pub(in crate::schema_state::replay) fn unknown_path_gap(
    state: &mut SchemaState,
    kind: &crate::schema_state::SqlSchemaEventKind,
    categories: &[SchemaCoverageCategory],
    reason: &str,
    provenance: &SchemaProvenance,
) {
    if conditional::handle_unknown_path_auxiliary_comment(state, kind, reason, provenance) {
        return;
    }
    let (table, target) = match kind {
        Kind::CommentTable { table, .. } => (table, None),
        Kind::CommentColumn {
            table,
            column,
            comment,
            ..
        } => (table, Some((column, comment))),
        Kind::AlterTable {
            table,
            mutation: crate::schema_state::SqlSchemaTableMutation::RenameColumn { old, .. },
            ..
        } => {
            return super::gaps::unknown_column_rename(
                state, table, old, categories, reason, provenance,
            )
        }
        _ => return poison_all_defined(state, categories, reason, provenance),
    };
    if executed_comment(kind) {
        super::comment_targets::record(state, table, true, provenance);
    }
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
            if column.comment != *comment {
                column.comment_uncertain = Some(Box::new(provenance.clone()));
            }
        }
        for category in categories {
            rel.mark_mutation_unknown(*category, reason, provenance);
        }
    }
    record_unbound(state, categories, reason, provenance);
}
