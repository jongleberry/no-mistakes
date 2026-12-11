use super::super::transactions;
use super::Positions;
use crate::schema_state::{SqlSchemaEvent, SqlSchemaEventKind};

impl Positions {
    pub(super) fn record_do_marker(
        &mut self,
        marker: transactions::Marker,
        unmodeled_jump: bool,
        possible_commit: &mut bool,
    ) {
        use transactions::Command::{Rollback, RollbackAndChain};
        if matches!(marker.command, Rollback | RollbackAndChain)
            && (unmodeled_jump || *possible_commit)
        {
            // The rollback can be bypassed or can roll back a different transaction.
            self.1.insert(marker.order, false);
        } else {
            *possible_commit = false;
            self.2.push(marker);
        }
    }

    pub(super) fn mark_do_rollback(&self, events: &mut [SqlSchemaEvent]) {
        if self.5.is_empty() && self.6.is_empty() {
            return;
        }
        for event in events {
            let [outer, inner, ..] = event.source_order.as_slice() else {
                continue;
            };
            let protected = self
                .5
                .get(outer)
                .is_some_and(|blocks| blocks.contains(*inner));
            if let SqlSchemaEventKind::CreateSchema { conditional, .. } = &mut event.kind {
                // A handler may catch a failed creation or undo a successful one.
                *conditional |= protected || self.6.contains(outer);
            } else if protected {
                crate::migration::dynamic_merge::conditional::record_possible_partition_rollback(
                    event,
                );
            }
        }
    }
}
