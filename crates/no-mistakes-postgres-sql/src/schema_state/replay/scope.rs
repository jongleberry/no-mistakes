use crate::schema_state::events::{
    SqlQualifiedName, SqlSchemaConstraintDef, SqlSchemaEventKind as Kind,
};

mod coverage;
mod incoming_keys;
pub(super) use incoming_keys::invalidate_incoming_keys;
mod displacement;
mod foreign_keys;
mod partition;
pub(super) mod partition_rename;
mod search_path;
pub(super) use coverage::{mark_index_change, mark_table_change};
pub(super) use displacement::invalidate_displaced_comments;
pub(super) use foreign_keys::{skip_existing_column, PendingAlterTable};
pub(super) use partition::{
    allow_detached_replacement, mark_opaque_partition, scope_conditional_attachment,
};
pub(super) use search_path::{
    depends_on_search_path, invalidate_unknown_path_presence, unqualified,
};

pub(super) fn qualified_alter_target(kind: &Kind) -> Option<(&SqlQualifiedName, bool)> {
    match kind {
        Kind::AddColumn { table, only, .. } | Kind::AddConstraint { table, only, .. }
            if table.schema.is_some() =>
        {
            Some((table, *only))
        }
        _ => None,
    }
}

pub(super) fn opaque_alter(
    state: &mut crate::schema_state::SchemaState,
    kind: &Kind,
    provenance: &crate::schema_state::SchemaProvenance,
) {
    use super::resolve::relation_key;
    let Kind::OpaqueAlter {
        table,
        if_exists,
        only,
        categories,
        reason,
        invalidate_incoming_foreign_keys,
        rename_target,
        ..
    } = kind
    else {
        unreachable!("only opaque ALTER events");
    };
    let key = relation_key(state, table);
    if *if_exists
        && key.is_none()
        && super::possible_tables::bindings(state, table)
            .iter()
            .all(|candidate| !state.possible_tables.contains_key(candidate))
    {
        return;
    }
    mark_table_change(state, table, *only, categories, reason, provenance);
    if *invalidate_incoming_foreign_keys {
        let targets = key.map_or_else(
            || super::possible_tables::bindings(state, table),
            |known| vec![known],
        );
        invalidate_incoming_keys(
            state,
            targets,
            rename_target.is_none(),
            "ALTER TABLE may change dependent foreign keys",
            provenance,
        );
    }
    mark_opaque_partition(state, kind, provenance);
}

pub(super) fn apply_comment(
    state: &mut crate::schema_state::SchemaState,
    kind: &Kind,
    provenance: crate::schema_state::SchemaProvenance,
) {
    use super::resolve;
    if resolve::shadowed_comment(state, kind, &provenance) {
        return;
    }
    match kind {
        Kind::CommentTable { table, comment } => {
            use crate::schema_state::{CategoryCoverage, SchemaCoverageCategory::TableComments};
            let Some(key) = resolve::relation_key(state, table) else {
                return;
            };
            let rel = state
                .relations
                .get_mut(&key)
                .expect("resolved comment target");
            rel.comment = comment.clone();
            if comment.is_some() {
                rel.comment_provenance = Some(provenance);
                rel.table_comment_removed_at = None;
            } else {
                rel.comment_provenance = None;
                rel.table_comment_removed_at = Some(provenance);
            }
            // A definitive write (including IS NULL) supersedes only earlier
            // comment-only gaps for this binding. Keep identity uncertainty.
            if !rel.coverage.table_comments.is_proven() && !rel.may_be_absent() {
                rel.coverage.table_comments = CategoryCoverage::Proven;
                state.retain_opaque_statements(|gap| {
                    gap.target.as_ref() != Some(&key) || gap.categories != [TableComments]
                });
            }
        }
        Kind::CommentColumn {
            conditional,
            table,
            column,
            comment,
        } => {
            if *conditional {
                resolve::apply_scoped_opaque(
                    state,
                    table,
                    &[crate::schema_state::SchemaCoverageCategory::ColumnComments],
                    "conditional schema statement may execute",
                    &provenance,
                );
            }
            if let Some(col) = resolve::column_mut(state, table, column) {
                if *conditional {
                    if col.comment != *comment {
                        col.comment_uncertain = Some(Box::new(provenance));
                    }
                    return;
                }
                col.comment_uncertain = None;
                col.possibly_displaced = false;
                col.comment = comment.clone();
                if comment.is_some() {
                    col.comment_provenance = Some(provenance);
                    col.comment_removed_at = None;
                } else {
                    col.comment_provenance = None;
                    col.comment_removed_at = Some(provenance);
                }
            }
        }
        _ => unreachable!("comment events only"),
    }
}
