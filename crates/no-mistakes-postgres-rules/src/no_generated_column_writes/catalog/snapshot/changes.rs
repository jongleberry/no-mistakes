use super::super::live::{ordered_schema, LiveTable, LiveTables, PendingMove};
use no_mistakes_postgres_engine::{SqlSchemaFileFacts, SqlTableSchemaEvent};
use no_mistakes_postgres_sql::idents::relation_suffix_key;
use std::collections::{BTreeMap, BTreeSet};

mod columns;
mod moves;
mod ordered;
mod table;
mod targets;
mod transfers;
use table::TableChanges;
use targets::{creation_key, permanent_target};

#[derive(Default)]
pub(super) struct MigrationChanges<'a> {
    placements: BTreeMap<String, Vec<ordered::Placement>>,
    exact: BTreeMap<String, TableChanges<'a>>,
    pending_sources: Vec<PendingMove<'a>>,
    refills: BTreeMap<String, &'a SqlTableSchemaEvent>,
    moves: Vec<moves::Transfer<'a>>,
    cleared: BTreeMap<String, usize>,
    vacated: BTreeSet<String>,
    pub(in super::super) temp_renames: BTreeMap<(&'a std::path::Path, &'a [usize]), bool>,
    guarded_creates: BTreeSet<String>,
    possible_drops: BTreeSet<String>,
}

impl<'a> MigrationChanges<'a> {
    pub(super) fn collect(
        schema: &[&'a SqlSchemaFileFacts],
        namespace: Option<&str>,
        catalog: &LiveTables<'_>,
    ) -> Self {
        let mut changes = Self::default();
        let mut temps = BTreeMap::new();
        let files = ordered_schema(schema);
        let transfers = transfers::Transfers::collect(&files);
        let mut queue = columns::collect(&files);
        let events = files
            .into_iter()
            .flat_map(|file| file.table_events.iter().map(move |event| (file, event)));
        let (mut visible, possible) =
            moves::initial_names(events.clone().rev(), catalog, namespace);
        for (ordinal, (file, event)) in events.enumerate() {
            changes.renames(&mut queue, ordinal, namespace, &visible, &mut temps);
            changes.record_guarded_create(event, namespace);
            let scope = event
                .search_path()
                .or_else(|| file.search_path_before(event.position()));
            if let SqlTableSchemaEvent::SetSchema {
                relation_key,
                schema,
                if_exists,
                ..
            } = event
            {
                if let Some(pair) =
                    moves::identities(relation_key, schema, scope, namespace, &visible, *if_exists)
                {
                    let uncertain = changes.ordered_candidates(
                        relation_key,
                        scope,
                        &visible,
                        transfers.required(&pair.0, ordinal, catalog),
                        &pair,
                    );
                    if let Some(uncertain) = uncertain {
                        for key in uncertain {
                            changes.pending(event, key);
                        }
                    } else {
                        let renamed = transfers.renamed(&pair.0, ordinal, &changes);
                        let proven = transfers.proven(&pair, &changes, catalog, ordinal);
                        changes.record_move(
                            (ordinal, event),
                            pair,
                            (*if_exists && !proven, renamed),
                            possible[ordinal],
                            &mut visible,
                        );
                    }
                } else {
                    let bare = relation_suffix_key(relation_key);
                    let schema = no_mistakes_postgres_sql::idents::relation_part_key(schema);
                    if visible.contains(&format!("{schema}.{bare}")) {
                        changes.pending(event, relation_key.clone());
                    }
                }
                continue;
            }
            if let Some(key) = permanent_target(
                event,
                scope,
                namespace,
                &mut temps,
                |key| visible.contains(key) || changes.drop_candidate(event, scope, key),
                |key| {
                    changes.possible_drops.contains(key)
                        || changes.vacated.contains(key)
                        || changes.was_dropped(key, namespace)
                },
            ) {
                // Bind ambient column changes at their statement, before a
                // later DROP or move changes which namesakes are visible.
                let key = if relation_suffix_key(&key) == key
                    && matches!(
                        event,
                        SqlTableSchemaEvent::AddColumn { .. }
                            | SqlTableSchemaEvent::DropColumn { .. }
                    ) {
                    let owner = namespace.unwrap_or("public");
                    let candidate = format!("{owner}.{key}");
                    if visible.contains(&candidate)
                        && !visible
                            .iter()
                            .any(|peer| peer != &candidate && relation_suffix_key(peer) == key)
                    {
                        std::borrow::Cow::Owned(candidate)
                    } else {
                        key
                    }
                } else {
                    key
                };
                // A guarded bare ADD may have skipped a table outside the
                // ambient path. Never attach it by final suffix alone.
                if matches!(
                    event,
                    SqlTableSchemaEvent::AddColumn {
                        table_if_exists: true,
                        ..
                    }
                ) && relation_suffix_key(&key) == key
                    && !visible.contains(key.as_ref())
                {
                    let owner = namespace.unwrap_or("public");
                    let qualified = format!("{owner}.{key}");
                    if !visible.contains(&qualified) {
                        continue;
                    }
                }
                if matches!(event, SqlTableSchemaEvent::Create { .. }) {
                    changes.record_placement(event, &key, &visible);
                    changes.refills.remove(key.as_ref());
                    changes.possible_drops.remove(key.as_ref());
                    changes.vacated.remove(key.as_ref());
                    visible.insert(key.to_string());
                } else if matches!(event, SqlTableSchemaEvent::Drop { .. }) {
                    changes.cleared.insert(key.to_string(), ordinal);
                    changes.retire_drop(scope, &key, event, &mut visible, namespace);
                    visible.remove(key.as_ref());
                }
                changes
                    .exact
                    .entry(key.into_owned())
                    .or_default()
                    .push(ordinal, event);
            }
        }
        changes.renames(&mut queue, usize::MAX, namespace, &visible, &mut temps);
        changes
    }

    pub(super) fn qualified_keys(&self) -> impl Iterator<Item = &str> + '_ {
        self.exact
            .keys()
            .map(String::as_str)
            .chain(self.guarded_creates.iter().map(String::as_str))
            .filter(|key| relation_suffix_key(key) != *key)
    }

    pub(super) fn has_guarded_create(&self, key: &str) -> bool {
        self.guarded_creates.contains(key)
            || self.guarded_creates.contains(relation_suffix_key(key))
    }

    pub(super) fn restore_baseline(
        &self,
        key: &str,
        table: &mut LiveTable<'a>,
        unique_suffix: bool,
    ) -> bool {
        let bare = relation_suffix_key(key);
        let exact = self.exact.get(key).filter(|_| bare != key || unique_suffix);
        // A bare table that ended in DROP cannot be the surviving catalog
        // relation, even when only one qualified name remains.
        let alias = self.exact.get(bare).filter(|history| {
            !history.table_dropped && (unique_suffix || exact.is_some()) && bare != key
        });
        // Both names can describe the same column lifetime when the suffix is unique.
        match (exact, alias) {
            (Some(exact), Some(alias)) => exact.with_alias(alias, unique_suffix).restore(table),
            (Some(changes), None) | (None, Some(changes)) => changes.restore(table),
            (None, None) => true,
        }
    }
}
