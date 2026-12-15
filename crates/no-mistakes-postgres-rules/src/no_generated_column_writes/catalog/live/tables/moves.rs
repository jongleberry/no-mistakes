use super::{relation_suffix_key, LiveTables, SqlCreationNamespace};
use no_mistakes_postgres_sql::idents::relation_part_key;

use super::SqlTableSchemaEvent;
use no_mistakes_postgres_sql::schema_state::SqlSchemaEvent;

#[derive(Clone, Copy)]
pub(crate) enum Boundary<'a> {
    Move(&'a SqlTableSchemaEvent),
    Rename(&'a SqlSchemaEvent),
}
use no_mistakes_postgres_engine::generated_replay::move_destination;

#[derive(Clone)]
pub(crate) struct PendingMove<'a> {
    pub(crate) start: Option<&'a SqlTableSchemaEvent>,
    pub(crate) end: Boundary<'a>,
    pub(crate) source: String,
    pub(crate) restore: Option<Box<super::LiveTable<'a>>>,
}

impl LiveTables<'_> {
    pub(in super::super) fn advance_moves(&mut self, event: Boundary<'_>) {
        self.pending_sources.retain_mut(|pending| {
            if pending
                .start
                .is_some_and(|start| matches!(event,Boundary::Move(e) if std::ptr::eq(start,e)))
            {
                pending.start = None;
            }
            let reached = match (pending.end, event) {
                (Boundary::Move(a), Boundary::Move(b)) => std::ptr::eq(a, b),
                (Boundary::Rename(a), Boundary::Rename(b)) => std::ptr::eq(a, b),
                _ => false,
            };
            if !reached {
                return true;
            }
            if let Some(mut table) = pending.restore.take() {
                // Columns appended locally and dropped later are absent from
                // the final catalog but still writable at this statement.
                if matches!(event, Boundary::Move(_)) {
                    if let Some(replayed) = self.relations.remove(&pending.source) {
                        for column in replayed.columns {
                            if !table.columns.iter().any(|known| known.name == column.name) {
                                table.columns.push(column);
                            }
                        }
                    }
                }
                self.relations.insert(pending.source.clone(), *table);
            }
            false
        });
    }

    pub(in super::super) fn unresolved_move(
        &mut self,
        key: &str,
        schema: &str,
        scope: Option<&SqlCreationNamespace>,
    ) {
        let bare = relation_suffix_key(key);
        let destination = move_destination(key, schema);
        if self.relations.contains_key(&destination) {
            return;
        }
        // A guarded move may match a CREATE whose placement is still unknown.
        // Its old identity and its destination can both shadow later peers.
        if let Some(table) = self.relations.get(bare) {
            if let Some(path) = table.identity.ordered_path() {
                if path
                    .iter()
                    .any(|part| key == format!("{}.{bare}", relation_part_key(part)))
                {
                    let mut candidate = table.clone();
                    candidate.identity = candidate.identity.without_qualification();
                    candidate.possibly_dropped = true;
                    self.relations.insert(destination, candidate);
                    return;
                }
            }
        }
        self.unresolved_drop(key, scope);
    }
}
