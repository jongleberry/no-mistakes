use super::Positions;
use crate::schema_state::{SqlSchemaEvent, SqlSchemaEventKind};

mod guards;
pub(in crate::migration) use guards::CatalogGuard;

impl Positions {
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
