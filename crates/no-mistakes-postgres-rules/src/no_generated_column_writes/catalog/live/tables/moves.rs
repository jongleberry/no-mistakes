use super::{relation_suffix_key, LiveTables, SqlCreationNamespace};
use no_mistakes_postgres_sql::idents::relation_part_key;

use super::SqlTableSchemaEvent;
use no_mistakes_postgres_sql::schema_state::SqlSchemaEvent;

#[derive(Clone, Copy)]
pub(crate) enum Boundary<'a> {
    Move(&'a SqlTableSchemaEvent),
    Rename(&'a SqlSchemaEvent),
}

#[derive(Clone)]
pub(crate) struct PendingMove<'a> {
    pub(crate) start: Option<&'a SqlTableSchemaEvent>,
    pub(crate) end: Boundary<'a>,
    pub(crate) source: String,
    pub(crate) restore: Option<Box<super::LiveTable<'a>>>,
}

impl LiveTables<'_> {
    pub(in super::super) fn has_rename(&self, event: &SqlSchemaEvent) -> bool {
        self.pending_sources
            .iter()
            .any(|pending| matches!(pending.end,Boundary::Rename(e) if std::ptr::eq(e,event)))
    }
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
            if let Some(table) = pending.restore.take() {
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
        let destination = format!("{}.{bare}", relation_part_key(schema));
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
