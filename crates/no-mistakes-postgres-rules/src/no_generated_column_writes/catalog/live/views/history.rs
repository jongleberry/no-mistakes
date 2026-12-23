use super::{is_view_event, OpaqueTablePresence, SqlSchemaEvent, SqlSchemaEventKind};
use no_mistakes_postgres_sql::schema_state::SqlSchemaTableMutation;
pub(in super::super::super) fn history_event(event: &SqlSchemaEvent) -> bool {
    is_view_event(event)
        || matches!(
            event.kind,
            SqlSchemaEventKind::CreateSchema { .. }
                | SqlSchemaEventKind::Opaque {
                    table_presence: OpaqueTablePresence::All | OpaqueTablePresence::None,
                    ..
                }
                | SqlSchemaEventKind::Opaque {
                    table_presence: OpaqueTablePresence::RenameSchema(..)
                        | OpaqueTablePresence::DroppedSchemas(_),
                    ..
                }
                | SqlSchemaEventKind::AlterTable {
                    mutation: SqlSchemaTableMutation::RenameTable { .. }
                        | SqlSchemaTableMutation::RenameColumn { .. },
                    ..
                }
        )
}
