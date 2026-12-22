use super::{
    apply_event, Arc, ColumnIndex, ReplayEvent, ReplayEventKind, TemporaryCursor, Tracked,
};

pub(in super::super) fn active_events(
    file: &super::SqlSchemaFileFacts,
    pos: (usize, usize),
) -> Vec<ReplayEvent<'_>> {
    let mut active: Vec<_> = file
        .rolled_back_table_events
        .iter()
        .filter(|(e, end)| e.execution_position() < pos && pos < *end)
        .map(|(e, _)| ReplayEvent {
            pos: e.execution_position(),
            source_order: e.source_order(),
            kind: ReplayEventKind::Table(e),
        })
        .chain(
            file.rolled_back_renames
                .iter()
                .filter(|(e, end)| e.execution_position() < pos && pos < *end)
                .filter_map(|(e, _)| super::super::permanent::rename_event(e)),
        )
        .collect();
    active.sort_by_key(|e| e.source_order);
    active
}
impl TemporaryCursor<'_> {
    pub(in super::super::super::super) fn at_position(mut self) -> Self {
        // An early report may create scratch tables before the deployed
        // schema appears in path order. Keep its completed permanent index.
        if !self.tables.is_empty() || super::super::permanent::starts_history(self.file) {
            self.history = true;
            self.columns.live_permanent = None;
        }
        self
    }

    pub(super) fn advance_transient(&mut self, pos: (usize, usize)) {
        let active = active_events(self.file, pos);
        if self
            .transient
            .iter()
            .map(|e| e.source_order)
            .eq(active.iter().map(|e| e.source_order))
        {
            return;
        }
        // Restore committed tables when a rollback ends the overlay. Rebuild
        // temporary aliases too, including names shadowed by a transient CREATE.
        if let Some(tables) = self.committed.take() {
            self.tables = tables;
            let keys = std::mem::take(&mut self.temp_keys);
            self.temp_keys = self
                .tables
                .keys()
                .filter(|k| k.starts_with("pg_temp."))
                .cloned()
                .collect();
            #[expect(
                clippy::needless_collect,
                reason = "must release immutable borrow of self.temp_keys before refreshing keys"
            )]
            for key in keys.union(&self.temp_keys).cloned().collect::<Vec<_>>() {
                self.refresh_key(&key);
            }
        }
        self.permanent = None;
        self.transient = active;
    }
    pub(super) fn apply_transient(&mut self) {
        if self.committed.is_none() && !self.transient.is_empty() {
            self.committed = Some(self.tables.clone());
            for i in 0..self.transient.len() {
                self.step(self.transient[i]);
            }
        }
    }
    pub(in super::super::super::super) fn permanent_catalog(
        &mut self,
    ) -> Option<&Arc<(Vec<Tracked>, ColumnIndex)>> {
        // An unguarded ADD can establish a partial permanent table without
        // a CREATE. Use it only while its transaction overlay is live.
        let overlay = !self.transient.is_empty()
            && self.tables.keys().any(|key| !key.starts_with("pg_temp."));
        (self.history || overlay).then(|| {
            &*self.permanent.get_or_insert_with(|| {
                let live = super::super::permanent::permanent_columns(self.tables.clone());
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
        .chain(
            file.rolled_back_renames
                .iter()
                .map(|(e, _)| e.execution_position()),
        )
        .collect();
    if positions.is_empty() {
        return false;
    }
    positions.sort_unstable();
    let mut cursor =
        TemporaryCursor::with_permanent(prefix.cloned().unwrap_or_default(), file, opts);
    positions.into_iter().any(|(line, column)| {
        cursor.advance_before((line, column.saturating_add(1)));
        !cursor.tracked_by_table.is_empty()
            || cursor
                .permanent_catalog()
                .is_some_and(|catalog| !catalog.0.is_empty())
    })
}
