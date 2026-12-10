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

    pub(super) fn mark_unproven_schema_creations(&self, events: &mut [SqlSchemaEvent]) {
        if self.5.is_empty() && self.6.is_empty() {
            return;
        }
        for event in events {
            if let SqlSchemaEventKind::CreateSchema { conditional, .. } = &mut event.kind {
                // A handler may catch a failed creation or undo a successful one.
                *conditional |= matches!(event.source_order.as_slice(), [outer, inner, ..]
                    if self.6.contains(outer)
                        || self.5.get(outer).is_some_and(|ranges| ranges.iter().any(|range| range.contains(inner))));
            }
        }
    }
}
