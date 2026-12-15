use super::{MigrationChanges, SqlTableSchemaEvent};
use no_mistakes_postgres_sql::idents::relation_suffix_key;
use no_mistakes_postgres_sql::types::SqlCreationNamespace;
use std::collections::BTreeSet;

#[derive(Default)]
pub(super) struct Placement {
    pub(super) path: Vec<String>,
    pub(super) later_schemas: BTreeSet<String>,
    pub(super) possible_survivors: BTreeSet<String>,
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

    pub(super) fn retire_drop(
        &mut self,
        scope: Option<&SqlCreationNamespace>,
        key: &str,
        event: &SqlTableSchemaEvent,
        visible: &mut BTreeSet<String>,
        namespace: Option<&str>,
    ) {
        let bare = relation_suffix_key(key);
        let owner = namespace.unwrap_or("public");
        let qualified = if key == bare {
            format!("{owner}.{key}")
        } else {
            key.to_owned()
        };
        if let Some(paths) = self.placements.get_mut(bare) {
            let reached = |schema: &String| qualified == format!("{schema}.{bare}");
            for placement in paths.iter_mut() {
                let path = &mut placement.path;
                placement.possible_survivors.retain(|s| !reached(s));
                if matches!(
                    event,
                    SqlTableSchemaEvent::Drop {
                        if_exists: false,
                        ..
                    }
                ) {
                    if let Some(index) = path.iter().position(reached) {
                        // A guarded schema creation can supply a new binding.
                        // Require destination evidence before letting a possible
                        // survivor take precedence over a temporary namesake.
                        if placement.later_schemas.contains(&path[index])
                            && self.guarded_creates.contains(&qualified)
                        {
                            placement
                                .possible_survivors
                                .extend(path[index + 1..].iter().cloned());
                        }
                        path.truncate(index);
                    }
                } else {
                    path.retain(|schema| !reached(schema));
                }
            }
            // Keep an empty entry to override stale live lookup.
            paths.retain(|p| !p.path.is_empty() || !p.possible_survivors.is_empty());
            if paths.is_empty() {
                visible.remove(bare);
            }
        }
        self.possible_drops.remove(key);
        if self.refills.remove(key).is_none() {
            return;
        }
        let (
            SqlTableSchemaEvent::Drop { relation_key, .. },
            Some(SqlCreationNamespace::Ordered(path)),
        ) = (event, scope)
        else {
            return;
        };
        if relation_suffix_key(relation_key) != relation_key {
            return;
        }
        // When the refill skipped, the same DROP can reach the first survivor.
        // Its guarded replacement cannot supply metadata for pre-drop writes.
        if let Some(fallback) = path
            .iter()
            .map(|schema| format!("{schema}.{relation_key}"))
            .skip_while(|candidate| candidate != key)
            .skip(1)
            .find(|candidate| visible.contains(candidate))
        {
            self.possible_drops.insert(fallback);
        }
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
