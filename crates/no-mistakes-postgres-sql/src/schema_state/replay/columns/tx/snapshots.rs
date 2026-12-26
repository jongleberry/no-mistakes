use super::{ReplayContext, SchemaState, TxState};
use crate::schema_state::{SqlSchemaEvent, SqlSchemaEventKind};

impl TxState {
    // The replay transaction ends at the file boundary. Only a retained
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

#[cfg(test)]
mod tests;
