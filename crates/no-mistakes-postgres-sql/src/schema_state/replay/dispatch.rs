use super::super::events::{SqlSchemaEvent, SqlSchemaEventKind as Kind};
use super::super::model::SchemaProvenance;
use super::super::SchemaState;
use super::{alter, apply_table, columns, indexes_sequences, resolve, scope};

pub(super) fn apply_object_event(
    state: &mut SchemaState,
    event: &SqlSchemaEvent,
    ctx: &mut super::columns::ReplayContext,
    provenance: &SchemaProvenance,
    unknown_path: bool,
) {
    let kind = &event.kind;
    match kind {
        Kind::AlterTable {
            table,
            if_exists,
            only,
            mutation,
        } => {
            alter::apply(state, table, *if_exists, *only, mutation, provenance);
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
            // An exception handler can roll back a drop inside a DO block.
            if event.source_order.len() == 1 && table.schema.as_deref() == Some("pg_temp") {
                state.unmodeled_temp_names.remove(&table.name);
            }
            apply_table::drop_table(state, table, *if_exists, *cascade, provenance);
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
            indexes_sequences::ownership::apply(state, kind, provenance)
        }
        Kind::CommentTable { .. } | Kind::CommentColumn { .. } => {
            scope::apply_comment(state, kind, provenance.clone());
        }
        Kind::Opaque {
            target,
            categories,
            reason,
            table_presence,
            opaque_query,
        } => {
            if super::guards::skip_opaque_table_creation(
                state,
                table_presence,
                event.search_path.as_ref(),
                *opaque_query,
            ) {
                return;
            }
            use crate::schema_state::OpaqueTablePresence;
            match table_presence {
                OpaqueTablePresence::All => state.routine_schema_start.clear(),
                OpaqueTablePresence::Schema(schema) => {
                    state.routine_schema_start.remove(schema);
                }
                _ => {}
            }
            apply_table::invalidate_opaque_presence(state, table_presence, false);
            if matches!(table_presence, OpaqueTablePresence::TempTable(_)) {
                if let Some(target) = target.as_ref() {
                    let temp = crate::schema_state::SqlQualifiedName {
                        schema: Some("pg_temp".to_string()),
                        name: target.name.clone(),
                    };
                    if resolve::relation_key(state, &temp).is_some() {
                        resolve::apply_opaque(state, Some(&temp), categories, reason, provenance);
                    }
                }
            } else if let crate::schema_state::OpaqueTablePresence::CreatedTable {
                table,
                inherits,
                partition_of,
                ..
            } = table_presence
            {
                let reconciled = table
                    .schema
                    .is_none()
                    .then(|| {
                        let schema = event.search_path.as_ref()?.schema(None)?;
                        Some(crate::schema_state::SqlQualifiedName {
                            schema: Some(schema.to_owned()),
                            name: table.name.clone(),
                        })
                    })
                    .flatten();
                super::possible_tables::record_create(
                    state,
                    reconciled.as_ref().unwrap_or(table),
                    inherits,
                    partition_of.as_ref(),
                    categories,
                    reason,
                    provenance,
                );
            } else if let Some(target) = target {
                if matches!(
                    table_presence,
                    crate::schema_state::OpaqueTablePresence::DroppedTable
                ) {
                    apply_table::record_conditional_drop(
                        state,
                        ctx,
                        target,
                        ctx.uncertain_temp_names.contains(&target.name),
                        categories,
                        reason,
                        provenance,
                    );
                    return;
                }
                resolve::apply_scoped_opaque(state, target, categories, reason, provenance);
            } else {
                resolve::poison_all_defined(state, categories, reason, provenance);
            }
        }
        Kind::ConditionalDropIndex { name, cascade } => {
            indexes_sequences::conditional_drop_index(state, name, *cascade, provenance)
        }
        Kind::OpaqueIndex { name, reason } => {
            indexes_sequences::opaque_index(state, name, reason, provenance)
        }
        _ => {}
    }
}
