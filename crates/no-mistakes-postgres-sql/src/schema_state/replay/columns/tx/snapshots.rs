use super::{ReplayContext, SchemaState, TxState};
use crate::schema_state::{SqlSchemaEvent, SqlSchemaEventKind};

impl TxState {
    // General schema replay ends transactions at the file boundary. Only a retained
    // RollbackTransaction event can consume its snapshot, even inside a DO.
    // Keep the original snapshot policy for the whole file if any can occur.
    pub(in crate::schema_state::replay) fn for_file(events: &[SqlSchemaEvent]) -> Self {
        Self {
            can_rollback: events
                .iter()
                .any(|event| matches!(event.kind, SqlSchemaEventKind::RollbackTransaction { .. })),
            ..Self::default()
        }
    }

    // An explicit transaction on a shared connection may roll back in
    // another file. Closing a private connection also rolls back open work.
    pub(in crate::schema_state::replay) fn prepare_index_file(
        &mut self,
        events: &[SqlSchemaEvent],
        shared_rollback: bool,
        closes_connection: bool,
    ) {
        self.can_rollback = shared_rollback
            || events.iter().any(|event| {
                matches!(event.kind, SqlSchemaEventKind::RollbackTransaction { .. })
                    || (closes_connection
                        && matches!(event.kind, SqlSchemaEventKind::BeginTransaction))
            });
    }

    pub(super) fn capture_snapshot(
        &mut self,
        state: &SchemaState,
        ctx: &ReplayContext,
        starting: bool,
    ) {
        self.rollback_snapshot = (starting && self.can_rollback)
            .then(|| (state.clone(), ctx.clone(), self.unknown_path));
    }
}
