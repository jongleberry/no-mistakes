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
            if let Some(table) = pending.restore.take() {
                self.relations.insert(pending.source.clone(), *table);
            }
            false
        });
    }

    // A move and a rename both vacate a qualified name and may populate
    // the destination. Neither operation proves an excluded table existed.
    fn record_incoming(&mut self, key: &str, schema: &str, new: &str, destination: &str) -> bool {
        let bare = relation_suffix_key(key);
        if key == destination
            || self.relations.contains_key(destination)
            || self.occupied_views.contains(destination)
        {
            return false;
        }
        if key != bare && !self.relations.contains_key(bare) && self.excludes_baseline(key) {
            return false;
        }
        self.absent.remove(destination);
        if let Some(incoming) = self.fresh_schemas.get_mut(&relation_part_key(schema)) {
            incoming.insert(new.to_owned());
        }
        true
    }

    pub(in super::super) fn rename_untracked(&mut self, key: &str, schema: &str, new: &str) {
        let new = relation_part_key(new);
        let dest = format!("{}.{new}", relation_part_key(schema));
        if !self.relations.contains_key(key) && self.record_incoming(key, schema, &new, &dest) {
            self.transfer_adds(key, &dest, None);
            self.absent.insert(key.to_owned());
        }
    }

    fn can_refill(
        &self,
        key: &str,
        destination: &str,
        scope: Option<&SqlCreationNamespace>,
    ) -> bool {
        let candidates = match scope {
            Some(SqlCreationNamespace::Ordered(path)) => path.as_slice(),
            Some(SqlCreationNamespace::Single(schema)) => std::slice::from_ref(schema),
            _ => return true,
        };
        // A temporary source cannot move into a permanent schema. Include
        // pg_catalog even when PostgreSQL searches it implicitly.
        candidates
            .iter()
            .map(String::as_str)
            .chain(["pg_catalog"])
            .any(|schema| {
                let source = format!("{schema}.{key}");
                schema != "pg_temp" && source != destination && !self.absent.contains(&source)
            })
    }

    pub(in super::super) fn unresolved_move(
        &mut self,
        key: &str,
        schema: &str,
        scope: Option<&SqlCreationNamespace>,
    ) {
        let bare = relation_suffix_key(key);
        let destination = move_destination(key, schema);
        if (key == bare && !self.can_refill(key, &destination, scope))
            || !self.record_incoming(key, schema, bare, &destination)
        {
            return;
        }
        if key != bare {
            self.transfer_adds(key, &destination, None);
            // The move either succeeded or skipped an already vacant source.
            // A bare search path cannot identify a single vacated relation.
            self.absent.insert(key.to_owned());
        } else if let Some(SqlCreationNamespace::Single(source)) = scope {
            self.transfer_adds(&format!("{source}.{bare}"), &destination, None);
        } else {
            // A bare lookup can skip a candidate or select a shadowing peer.
            let moved = self.copy_adds(bare, &destination, None, |add| match scope {
                Some(SqlCreationNamespace::Ordered(path)) => {
                    path.iter().any(|schema| add.matches_schema(schema))
                }
                _ => true,
            });
            // Implicit pg_temp and pg_catalog precede the listed schemas.
            // Only the first effective candidate wins whenever it exists.
            if let Some(SqlCreationNamespace::Ordered(path)) = scope {
                if let Some(first) = path.first().filter(|first| {
                    format!("{first}.{bare}") != destination
                        && path.iter().any(|s| s == "pg_temp")
                        && path.iter().any(|s| s == "pg_catalog")
                }) {
                    self.dropped(format!("{first}.{bare}"));
                }
            }
            self.unresolved_adds.extend(moved);
            // Repeated moves can reach the same destination through multiple
            // paths. Keep one copy of each distinct possibility.
            self.unresolved_adds.sort_unstable();
            self.unresolved_adds.dedup();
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

impl LiveTables<'_> {
    pub(in super::super) fn move_relation(
        &mut self,
        event: &SqlTableSchemaEvent,
        scope: Option<&SqlCreationNamespace>,
        relation_key: &str,
        schema: &str,
        if_exists: bool,
    ) {
        use super::super::replay;
        self.advance_moves(super::Boundary::Move(event));
        let source = replay::mutation_key(
            &self.relations,
            scope,
            self.namespace.as_deref(),
            relation_key,
        );
        if let Some((destination, moved)) = replay::move_table(
            &mut self.relations,
            scope,
            self.namespace.as_deref(),
            relation_key,
            schema,
            if_exists,
        ) {
            if moved {
                if let Some(source) = source {
                    self.copy_earlier(scope, relation_key, &source, Some(&destination), None);
                }
                self.get_mut(&destination)
                    .expect("moved relation")
                    .moved_from(relation_key);
            }
        } else {
            self.unresolved_move(relation_key, schema, scope);
        }
    }
}
