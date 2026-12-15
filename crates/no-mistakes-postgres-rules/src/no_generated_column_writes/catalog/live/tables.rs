mod moves;
use super::LiveTable;
use no_mistakes_postgres_engine::{SqlSchemaFileFacts, SqlTableSchemaEvent};
use no_mistakes_postgres_sql::idents::relation_suffix_key;
use no_mistakes_postgres_sql::types::SqlCreationNamespace;
use std::collections::{BTreeMap, BTreeSet};

pub(super) fn table_events_for_limit(
    file: &SqlSchemaFileFacts,
    limit: Option<(usize, usize)>,
) -> Vec<&SqlTableSchemaEvent> {
    let mut out: Vec<_> = file
        .table_events
        .iter()
        .filter(|event| limit.is_none_or(|(line, column)| event.precedes_write(line, column)))
        .collect();
    if let Some((line, column)) = limit {
        let extra = file
            .rolled_back_table_events
            .iter()
            .filter(|(ev, rb)| ev.precedes_write(line, column) && (line, column) < *rb)
            .map(|(ev, _)| ev);
        out.extend(extra);
        out.sort_by(|l, r| l.source_order().cmp(r.source_order()));
    }
    out
}

#[derive(Clone)]
pub(crate) struct UnresolvedAdd {
    pub(crate) bare: String,
    pub(crate) schemas: Option<Vec<String>>,
    pub(crate) retired_schemas: BTreeSet<String>,
    pub(crate) column: String,
    pub(crate) generated: bool,
    pub(crate) replayed_bare: bool,
}
#[derive(Clone, Default)]
pub(crate) struct LiveTables<'a> {
    pub(in super::super::super) namespace: Option<String>,
    pub(in super::super) relations: BTreeMap<String, LiveTable<'a>>,
    pub(in super::super::super) occupied_views: BTreeSet<String>,
    pub(in super::super) ordered_view_schemas: BTreeMap<String, Vec<String>>,
    pub(crate) pending_sources: Vec<(&'a SqlTableSchemaEvent, String)>,
    pub(crate) unresolved_adds: Vec<UnresolvedAdd>,
}

impl LiveTables<'_> {
    // Keep named and positional writes on the relation used for ambient DDL.
    pub(crate) fn preferred_by_bare(&self, key: &str) -> bool {
        let bare = relation_suffix_key(key);
        if self.get(bare).is_some_and(|table| table.identity.ambient()) {
            return key == bare;
        }
        self.get(key)
            .is_some_and(|table| table.identity.visible_by_bare)
    }

    pub(super) fn view_occupies(&self, target: &str, bare: &str) -> bool {
        target != bare && self.occupied_views.contains(target)
    }

    pub(super) fn view_has_ambiguous_match(&self, target: &str, bare: &str) -> bool {
        if target == bare {
            self.occupied_views.iter().any(|existing| {
                !existing.starts_with("pg_temp.") && relation_suffix_key(existing) == bare
            })
        } else if let Some(schemas) = self.ordered_view_schemas.get(bare) {
            schemas.iter().any(|s| target == format!("{s}.{bare}"))
        } else {
            self.occupied_views.contains(bare)
        }
    }

    pub(super) fn column_target<'a>(
        &mut self,
        scope: Option<&SqlCreationNamespace>,
        key: &'a str,
        add: Option<(&str, bool)>,
        guarded: bool,
        table_guarded: bool,
    ) -> Option<std::borrow::Cow<'a, str>> {
        let target =
            super::replay::mutation_key(&self.relations, scope, self.namespace.as_deref(), key);
        // Only a surviving peer could be the ambient role schema.
        let target = target.filter(|name| {
            !table_guarded || name != key || relation_suffix_key(key) != key
                || self.contains_key(key)
                || !self.relations.keys().any(|peer| relation_suffix_key(peer) == key)
                || self.contains_key(&format!("{}.{key}", self.namespace.as_deref().unwrap_or("public")))
        });
        if target.is_some() || relation_suffix_key(key) != key {
            return target;
        }
        // A column guard may skip the ADD on another candidate. Otherwise
        // the same ambient lookup observes its own ALTER, but a qualified
        // write still needs the unresolved mutation evidence.
        let replayed_bare = !guarded
            && matches!(scope, None | Some(SqlCreationNamespace::Ambient))
            && self.contains_key(key);
        self.record_unresolved_mutation(scope, key, add, replayed_bare, (guarded, table_guarded));
        replayed_bare.then_some(std::borrow::Cow::Borrowed(key))
    }

    fn record_unresolved_mutation(
        &mut self,
        scope: Option<&SqlCreationNamespace>,
        bare: &str,
        add: Option<(&str, bool)>,
        replayed_bare: bool,
        (guarded, table_guarded): (bool, bool),
    ) {
        let schemas = match scope {
            Some(SqlCreationNamespace::Ordered(schemas)) => Some(schemas.clone()),
            _ => None,
        };
        let mut retired_schemas = BTreeSet::new();
        for (key, table) in &mut self.relations {
            if key.starts_with("pg_temp.") || relation_suffix_key(key) != bare {
                continue;
            }
            let matches_schema = schemas.as_ref().is_none_or(|candidates| {
                candidates
                    .iter()
                    .any(|schema| key == &format!("{schema}.{bare}"))
            });
            if matches_schema {
                if guarded && key != bare && table.is_complete() && add.is_some_and(|(name, _)| {
                    table.columns.iter().any(|col| col.name == name && col.generated_after_guard.is_none())
                }) {
                    retired_schemas.insert(key[..key.len() - bare.len() - 1].to_owned());
                    continue;
                }
                // ADD can only append. DROP may shift the existing prefix.
                table.ordered &= table_guarded && add.is_some();
                table.complete = false;
            }
        }
        if let Some((column, generated)) = add {
            self.unresolved_adds.push(UnresolvedAdd {
                bare: bare.to_owned(),
                schemas,
                retired_schemas,
                column: column.to_owned(),
                generated,
                replayed_bare,
            });
        }
    }
    pub(super) fn note_guarded_drop(&mut self, key: &str, guarded: bool, whole_table: bool) {
        if !guarded || self.relations.contains_key(key) {
            return;
        }
        let bare = relation_suffix_key(key);
        if let Some(table) = self.relations.get_mut(bare) {
            if table
                .identity
                .ordered_path()
                .is_some_and(|path| path.iter().any(|schema| key == format!("{schema}.{bare}")))
            {
                table.possibly_dropped |= whole_table;
                table.ordered &= whole_table;
                table.complete = false;
                table.guarded_drop = true;
            }
        }
    }

    pub(super) fn unresolved_drop(&mut self, key: &str, scope: Option<&SqlCreationNamespace>) {
        if relation_suffix_key(key) != key {
            self.retire_unresolved_add(key, None);
            return;
        }
        if matches!(scope, Some(SqlCreationNamespace::Ordered(_))) {
            // An ordered lookup already checked every candidate.
            return;
        }
        for (name, table) in &mut self.relations {
            if !name.starts_with("pg_temp.") && relation_suffix_key(name) == key {
                // A qualified write can only succeed on a surviving table.
                // Keep its definition until a guarded CREATE can replace it.
                table.possibly_dropped = true;
            }
        }
    }

    pub(super) fn retire_unresolved_add(&mut self, resolved_key: &str, column: Option<&str>) {
        let bare = relation_suffix_key(resolved_key);
        if bare == resolved_key || resolved_key.starts_with("pg_temp.") {
            return;
        }
        let schema = &resolved_key[..resolved_key.len() - bare.len() - 1];
        self.unresolved_adds.retain_mut(|add| {
            if add.bare == bare && column.is_none_or(|col| add.column == col) {
                add.retired_schemas.insert(schema.to_owned());
            }
            add.schemas.as_ref().is_none_or(|candidates| {
                candidates
                    .iter()
                    .any(|candidate| !add.retired_schemas.contains(candidate))
            })
        });
    }
}

impl<'a> std::ops::Deref for LiveTables<'a> {
    type Target = BTreeMap<String, LiveTable<'a>>;

    fn deref(&self) -> &Self::Target {
        &self.relations
    }
}

impl std::ops::DerefMut for LiveTables<'_> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.relations
    }
}
