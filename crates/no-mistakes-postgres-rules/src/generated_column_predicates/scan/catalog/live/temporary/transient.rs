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

// The last DROP can empty the final index without erasing earlier uses.
pub(super) fn tracks_permanent(
    prefix: Option<&std::collections::BTreeMap<String, super::LiveEntry>>,
    file: &super::SqlSchemaFileFacts,
    opts: &super::CompiledOptions,
) -> bool {
    let mut tables = prefix.cloned().unwrap_or_default();
    let tracked = |key: &str, entry: &super::LiveEntry| {
        if key.starts_with("pg_temp.") {
            return false;
        }
        let table = super::LiveTable {
            display: entry.display.clone(),
            columns: entry.columns.clone(),
            created_unqualified: entry.identity.visible_by_bare,
        };
        let mut items = Vec::new();
        super::tracked_for_table(key, &table, opts, &mut items);
        !items.is_empty()
    };
    tables.iter().any(|(key, entry)| tracked(key, entry))
        || file.table_events.iter().any(|event| {
            apply_event(&mut tables, event, file)
                .is_some_and(|key| tables.get(&key).is_some_and(|entry| tracked(&key, entry)))
        })
        || tracks_transient(prefix, file, opts)
}

// Use the same rollback boundaries as statement replay. A move alone
// does not imply that the generated expression matches this rule.
fn tracks_transient(
    prefix: Option<&std::collections::BTreeMap<String, super::LiveEntry>>,
    file: &super::SqlSchemaFileFacts,
    opts: &super::CompiledOptions,
) -> bool {
    let mut positions: Vec<_> = file
        .rolled_back_table_events
        .iter()
        .map(|(event, _)| event.execution_position())
        .collect();
    if positions.is_empty() {
        return false;
    }
    positions.sort_unstable();
    let mut cursor =
        TemporaryCursor::with_permanent(prefix.cloned().unwrap_or_default(), file, opts);
    positions.into_iter().any(|(line, column)| {
        cursor.advance_before((line, column.saturating_add(1)));
        cursor
            .permanent_catalog()
            .is_some_and(|catalog| !catalog.0.is_empty())
    })
}
