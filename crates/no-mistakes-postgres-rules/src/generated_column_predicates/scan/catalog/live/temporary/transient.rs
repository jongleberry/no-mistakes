use super::{apply_event, Arc, ColumnIndex, TemporaryCursor, Tracked};

impl TemporaryCursor<'_> {
    pub(super) fn advance_transient(&mut self, pos: (usize, usize)) {
        let mut active: Vec<_> = self
            .file
            .rolled_back_table_events
            .iter()
            .filter(|(event, rollback)| event.execution_position() < pos && pos < *rollback)
            .map(|(event, _)| event)
            .collect();
        active.sort_by_key(|event| event.source_order());
        if self.transient != active {
            self.transient = active;
            self.permanent = None;
        }
    }

    pub(in super::super::super::super) fn permanent_catalog(
        &mut self,
    ) -> Option<&Arc<(Vec<Tracked>, ColumnIndex)>> {
        self.moves.then(|| {
            &*self.permanent.get_or_insert_with(|| {
                // A statement inside a rolled-back block sees the block's DDL.
                // Keep the committed cursor intact for statements after rollback.
                let mut tables = self.tables.clone();
                for event in &self.transient {
                    apply_event(&mut tables, event, self.file);
                }
                let live = super::super::permanent::permanent_columns(tables);
                let tracked = super::super::super::tracked_columns(&live, self.opts);
                let columns =
                    super::super::super::column_index(&live).with_external_relations(&tracked);
                Arc::new((tracked, columns))
            })
        })
    }
}
