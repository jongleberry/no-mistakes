mod transient;
use super::super::tracked::{tracked_extras_for_temp, tracked_for_table};
use super::super::{ColumnIndex, LiveTable, Tracked};
use super::permanent::{replay_file_events, ReplayEvent, ReplayEventKind};
use super::{apply_event, create, LiveEntry};
use crate::generated_column_predicates::CompiledOptions;
use no_mistakes_postgres_engine::{generated_replay, SqlSchemaFileFacts};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

pub(in super::super::super) fn has_temporary_tables(file: &SqlSchemaFileFacts) -> bool {
    file.table_events
        .iter()
        .any(generated_replay::creates_temporary)
}

pub(in super::super::super) fn has_tracked_temporary_tables(
    permanent: Option<&BTreeMap<String, LiveEntry>>,
    file: &SqlSchemaFileFacts,
    opts: &CompiledOptions,
) -> bool {
    if permanent.is_some() && transient::tracks_permanent(permanent, file, opts) {
        return true;
    }
    if !has_temporary_tables(file) {
        return false;
    }
    let mut cursor =
        TemporaryCursor::with_permanent(permanent.cloned().unwrap_or_default(), file, opts);
    while let Some(event) = cursor.events.get(cursor.next_event).copied() {
        cursor.next_event += 1;
        cursor.step(event);
        if !cursor.tracked_by_table.is_empty() {
            return true;
        }
    }
    false
}

pub(in super::super::super) struct TemporaryCursor<'a> {
    file: &'a SqlSchemaFileFacts,
    opts: &'a CompiledOptions,
    events: Vec<ReplayEvent<'a>>,
    next_event: usize,
    tables: BTreeMap<String, LiveEntry>,
    temp_keys: BTreeSet<String>,
    columns: ColumnIndex,
    tracked_by_table: BTreeMap<String, Vec<Tracked>>,
    tracked: Vec<Tracked>,
    tracked_dirty: bool,
    moves: bool,
    transient: Vec<&'a super::SqlTableSchemaEvent>,
    permanent: Option<Arc<(Vec<Tracked>, ColumnIndex)>>,
}

impl<'a> TemporaryCursor<'a> {
    pub(in super::super::super) fn with_permanent(
        tables: BTreeMap<String, LiveEntry>,
        file: &'a SqlSchemaFileFacts,
        opts: &'a CompiledOptions,
    ) -> Self {
        let live_permanent = tables.keys().cloned().collect();
        Self {
            file,
            opts,
            events: replay_file_events(file),
            moves: super::permanent::has_moves(file),
            permanent: None,
            transient: Vec::new(),
            next_event: 0,
            tables,
            temp_keys: BTreeSet::new(),
            columns: ColumnIndex {
                live_permanent: (!super::permanent::has_moves(file)).then_some(live_permanent),
                ..ColumnIndex::default()
            },
            tracked_by_table: BTreeMap::new(),
            tracked: Vec::new(),
            tracked_dirty: false,
        }
    }

    pub(in super::super::super) fn at_position(mut self) -> Self {
        // An early report may create scratch tables before the deployed
        // schema appears in path order. Keep its completed permanent index.
        if !self.tables.is_empty() || super::permanent::starts_history(self.file) {
            self.moves = true;
            self.columns.live_permanent = None;
        }
        self
    }

    pub(in super::super::super) fn advance_before(&mut self, pos: (usize, usize)) {
        if self.moves && !self.file.rolled_back_table_events.is_empty() {
            self.advance_transient(pos);
        }
        while let Some(event) = self.events.get(self.next_event).copied() {
            if event.pos >= pos {
                break;
            }
            self.next_event += 1;
            self.step(event);
            self.permanent = None;
        }
    }

    pub(in super::super::super) fn active_catalog(&mut self) -> Option<(&[Tracked], &ColumnIndex)> {
        if self.temp_keys.is_empty() {
            return None;
        }
        if self.tracked_dirty {
            self.tracked.clear();
            for items in self.tracked_by_table.values() {
                self.tracked.extend(items.iter().cloned());
            }
            self.tracked_dirty = false;
        }
        Some((&self.tracked, &self.columns))
    }

    fn step(&mut self, event: ReplayEvent<'_>) {
        let mut changed = Vec::new();
        match event.kind {
            ReplayEventKind::Table(table_event) => {
                if let Some(key) = apply_event(&mut self.tables, table_event, self.file) {
                    if matches!(table_event, super::SqlTableSchemaEvent::SetSchema { .. }) {
                        if let Some(permanent) = &mut self.columns.live_permanent {
                            permanent.retain(|name| self.tables.contains_key(name));
                        }
                    }
                    changed.push(key);
                }
            }
            ReplayEventKind::Rename {
                table,
                new,
                search_path,
            } => {
                let scope = search_path.or_else(|| self.file.search_path_before(event.pos));
                if let Some((src, dst)) = create::apply_rename(&mut self.tables, scope, table, new)
                {
                    changed.push(src);
                    changed.push(dst);
                }
            }
        }
        for key in changed {
            if !key.starts_with("pg_temp.") {
                if let Some(live_perm) = &mut self.columns.live_permanent {
                    if self.tables.contains_key(&key) {
                        live_perm.insert(key);
                    } else {
                        live_perm.remove(&key);
                    }
                }
                continue;
            }
            if self.tables.contains_key(&key) {
                self.temp_keys.insert(key.clone());
            } else {
                self.temp_keys.remove(&key);
            }
            self.refresh_key(&key);
        }
    }

    fn refresh_key(&mut self, key: &str) {
        self.tracked_dirty = true;
        if let Some(entry) = self.tables.get(key) {
            self.columns
                .columns
                .insert(key.to_owned(), entry.columns.keys().cloned().collect());
            if let Some(suffix) = key.strip_prefix("pg_temp.") {
                self.columns
                    .bare_aliases
                    .insert(suffix.to_owned(), key.to_owned());
            }
            let table = LiveTable {
                display: entry.display.clone(),
                columns: entry.columns.clone(),
                created_unqualified: true,
            };
            let mut items = Vec::new();
            tracked_for_table(key, &table, self.opts, &mut items);
            tracked_extras_for_temp(key, self.opts, &mut items);
            if items.is_empty() {
                self.tracked_by_table.remove(key);
            } else {
                self.tracked_by_table.insert(key.to_owned(), items);
            }
        } else {
            self.columns.columns.remove(key);
            if let Some(suffix) = key.strip_prefix("pg_temp.") {
                self.columns.bare_aliases.remove(suffix);
            }
            self.tracked_by_table.remove(key);
        }
    }
}
