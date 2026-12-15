use super::{LiveTables, MigrationChanges, SqlTableSchemaEvent};
use no_mistakes_postgres_sql::idents::relation_suffix_key;
use no_mistakes_postgres_sql::types::SqlCreationNamespace;
use std::collections::{BTreeMap, BTreeSet};

pub(super) struct Departures<'a>(BTreeMap<&'a str, usize>);

impl<'a> Departures<'a> {
    pub(super) fn collect(events: impl Iterator<Item = &'a SqlTableSchemaEvent>) -> Self {
        let mut last = BTreeMap::new();
        for (ordinal, event) in events.enumerate() {
            if let SqlTableSchemaEvent::SetSchema { relation_key, .. }
            | SqlTableSchemaEvent::Drop { relation_key, .. } = event
            {
                last.insert(relation_key.as_str(), ordinal);
            }
        }
        Self(last)
    }

    // An established source missing at the end must leave now if no later
    // statement could remove it. Bare departures may affect any namesake.
    pub(super) fn required(&self, key: &str, ordinal: usize, catalog: &LiveTables<'_>) -> bool {
        !catalog.contains_key(key)
            && [key, relation_suffix_key(key)]
                .iter()
                .all(|name| self.0.get(name).is_none_or(|last| *last <= ordinal))
    }
}

impl MigrationChanges<'_> {
    // A surviving peer is not evidence that the earlier path entries
    // were absent before this move. A replayed CREATE establishes the source.
    pub(super) fn ordered_candidates(
        &self,
        relation: &str,
        scope: Option<&SqlCreationNamespace>,
        visible: &BTreeSet<String>,
        must_leave: bool,
        (source, destination): &(String, String),
    ) -> Option<Vec<String>> {
        let Some(SqlCreationNamespace::Ordered(path)) = scope else {
            return None;
        };
        if relation_suffix_key(relation) != relation || !visible.contains(destination) {
            return None;
        }
        // A previous move or CREATE proves presence, but only a vacated or
        // dropped earlier binding proves that lookup reaches this source.
        let earlier: Vec<_> = path
            .iter()
            .map(|schema| format!("{schema}.{relation}"))
            .take_while(|key| key != source)
            .filter(|key| !self.absent(key))
            .collect();
        let established = self.exact.get(source).is_some_and(|history| {
            (history.recreated || history.moved_here) && !history.table_dropped
        });
        (!established || (!must_leave && !earlier.is_empty())).then_some(earlier)
    }

    pub(super) fn drop_candidate(
        &self,
        event: &SqlTableSchemaEvent,
        scope: Option<&SqlCreationNamespace>,
        key: &str,
    ) -> bool {
        let (
            SqlTableSchemaEvent::Drop { relation_key, .. },
            Some(SqlCreationNamespace::Ordered(path)),
        ) = (event, scope)
        else {
            return false;
        };
        // An earlier unresolved binding could intercept the drop.
        self.refills.contains_key(key)
            && path
                .iter()
                .map(|schema| format!("{schema}.{relation_key}"))
                .take_while(|name| name != key)
                .all(|name| self.absent(&name))
    }
}
