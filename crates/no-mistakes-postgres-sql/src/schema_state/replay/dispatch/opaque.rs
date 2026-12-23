use super::super::{apply_table, columns, guards, possible_tables, resolve};
use crate::schema_state::events::{SqlSchemaEvent, SqlSchemaEventKind as Kind};
use crate::schema_state::model::SchemaProvenance;
use crate::schema_state::SchemaState;

pub(super) fn apply_opaque(
    state: &mut SchemaState,
    event: &SqlSchemaEvent,
    ctx: &mut columns::ReplayContext,
    provenance: &SchemaProvenance,
) {
    let Kind::Opaque {
        target,
        categories,
        reason,
        table_presence,
        opaque_query,
    } = &event.kind
    else {
        return;
    };
    if guards::update_fresh_schemas_and_check_skip(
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
        OpaqueTablePresence::RenameSchema(_, schema) => {
            state.routine_schema_start.remove(schema);
        }
        _ => {}
    }
    apply_table::invalidate_opaque_presence(state, table_presence, false);
    if matches!(table_presence, OpaqueTablePresence::TempTable(..)) {
        if let Some(target) = target.as_ref() {
            let temp = crate::schema_state::SqlQualifiedName {
                schema: Some("pg_temp".to_string()),
                name: target.name.clone(),
            };
            if resolve::relation_key(state, &temp).is_some() {
                resolve::apply_opaque(state, Some(&temp), categories, reason, provenance);
            }
        }
    } else if let OpaqueTablePresence::CreatedTable {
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
        possible_tables::record_create(
            state,
            reconciled.as_ref().unwrap_or(table),
            inherits,
            partition_of.as_ref(),
            categories,
            reason,
            provenance,
        );
    } else if let Some(target) = target {
        if matches!(table_presence, OpaqueTablePresence::CreatedSequence) {
            let schema = resolve::creation_schema(state, target.schema.as_deref());
            state
                .uncertain_sequence_names
                .insert((schema, target.name.clone()));
        }
        if matches!(table_presence, OpaqueTablePresence::DroppedTable) {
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
        let changed = resolve::changed_by_opaque(state, table_presence);
        resolve::poison_relations(state, categories, reason, provenance, changed.as_ref());
    }
}
