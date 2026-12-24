use super::super::events::{SqlSchemaEvent, SqlSchemaEventKind as Kind};
use super::super::model::SchemaProvenance;
use super::super::SchemaState;
use super::{alter, apply_table, columns, indexes_sequences, resolve, scope};
use crate::schema_state::removals::Before;
use crate::schema_state::SqlSchemaTableMutation;

mod opaque;

pub(super) fn apply_object_event(
    state: &mut SchemaState,
    event: &SqlSchemaEvent,
    ctx: &mut columns::ReplayContext,
    tx: &mut columns::TxState,
    provenance: &SchemaProvenance,
) {
    let unknown_path = tx.unknown_path;
    let kind = &event.kind;
    match kind {
        Kind::AlterTable {
            table,
            if_exists,
            only,
            mutation,
        } => {
            let rename_old = matches!(mutation, SqlSchemaTableMutation::RenameTable { .. })
                .then(|| resolve::relation_key(state, table))
                .flatten();
            alter::apply(state, table, *if_exists, *only, mutation, provenance);
            if let (Some(old), SqlSchemaTableMutation::RenameTable { new }) = (rename_old, mutation)
            {
                let new_key = (old.0.clone(), new.clone());
                if !state.relations.contains_key(&old) && state.relations.contains_key(&new_key) {
                    tx.relocate_commit_drop(&old, new_key);
                }
            }
        }
        Kind::SetColumnDefault {
            table,
            column,
            only,
            default_expression,
        } => {
            let domain_casts =
                columns::domain_casts(state, default_expression.as_deref(), unknown_path);
            columns::mutate_columns(state, table, column, *only, |column| {
                column.default_expression = default_expression.as_ref().map(ToString::to_string);
                column.default_ast.clone_from(default_expression);
                column.default_domain_casts.clone_from(&domain_casts);
                column.default_provenance = default_expression.as_ref().map(|_| provenance.clone());
                column.default_sequence = None;
            });
        }
        Kind::SetColumnNotNull {
            table,
            column,
            only,
            not_null,
        } => {
            columns::set_not_null(state, table, column, *only, *not_null, provenance);
        }
        Kind::AddColumnIdentity {
            table,
            column,
            identity,
        } => {
            columns::add_identity(state, table, column, *identity);
        }
        Kind::DropTable {
            table,
            if_exists,
            cascade,
            foreign,
            conditional: true,
        } => {
            super::foreign_servers::mark_possible_table_drop(
                state, ctx, table, *if_exists, *cascade, *foreign, provenance,
            );
        }
        Kind::DropTable {
            table,
            if_exists,
            cascade,
            ..
        } => {
            // Rollback-capable and skipped drops have already been made conditional.
            if table.schema.as_deref() == Some("pg_temp") {
                state.unmodeled_temp_names.remove(&table.name);
            }
            let before =
                resolve::relation_key(state, table).map(|key| Before::of(state, &key, provenance));
            apply_table::drop_table(state, table, *if_exists, *cascade, provenance);
            if let Some(before) = before {
                before.record(state);
            }
            tx.retain_live_commit_drops(state);
        }
        Kind::ForeignServer {
            change,
            conditional,
        } => super::foreign_servers::apply(state, change, *conditional, provenance),
        Kind::CreateIndex(i) => indexes_sequences::create_index(state, i, provenance, unknown_path),
        Kind::RenameIndex(index) => alter::rename_index(state, index, provenance),
        Kind::AttachIndex(index) => alter::partition::attach_index(state, index, provenance),
        Kind::DropIndex {
            name,
            if_exists,
            cascade,
        } => indexes_sequences::drop_index(state, name, *if_exists, *cascade, provenance),
        Kind::CreateSequence {
            name,
            if_not_exists,
            temporary,
            owned_by,
        } => indexes_sequences::create_sequence(
            state,
            name,
            *if_not_exists,
            *temporary,
            owned_by.as_ref().map(|opt| opt.as_deref()),
            provenance,
        ),
        Kind::AlterSequenceOwner { .. } | Kind::DropSequence { .. } => {
            indexes_sequences::ownership::apply(state, kind, provenance);
        }
        Kind::CommentTable { .. } | Kind::CommentColumn { .. } => {
            scope::apply_comment(state, kind, provenance.clone());
        }
        Kind::Opaque { .. } => opaque::apply_opaque(state, event, ctx, provenance),
        Kind::ConditionalDropIndex { name, cascade } => {
            indexes_sequences::conditional_drop_index(state, name, *cascade, provenance);
        }
        Kind::OpaqueIndex { name, reason } => {
            indexes_sequences::opaque_index(state, name, reason, provenance);
        }
        _ => {}
    }
}
