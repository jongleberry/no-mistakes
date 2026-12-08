use super::{is_pg_temp, permanent_table_key};
use crate::codebase::postgres::idents::{relation_part_key, relation_suffix_key};
use crate::codebase::postgres::{SqlSchemaFileFacts, SqlTableSchemaEvent};
use no_mistakes_postgres_sql::schema_state::SqlQualifiedName;
use no_mistakes_postgres_sql::types::SqlCreationNamespace;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Default)]
pub(super) struct TableNonViewState {
    pub(super) known: BTreeSet<String>,
    pub(super) maybe: BTreeSet<String>,
    seen: BTreeSet<String>,
}

impl TableNonViewState {
    pub(super) fn source_maybe_non_view(&self, source: &str, bare: &str) -> bool {
        self.maybe.contains(source) || self.maybe.contains(bare)
    }

    pub(super) fn clear_key(&mut self, key: &str) -> bool {
        let fresh = self.known.remove(key);
        self.maybe.remove(key);
        self.seen.remove(key);
        fresh
    }

    pub(super) fn forget_seen(&mut self, key: &str) {
        self.seen.remove(key);
    }
}

pub(super) fn take_ordered_fresh_dests(
    scope: Option<&SqlCreationNamespace>,
    target_part: &str,
    state: &mut TableNonViewState,
) -> Vec<String> {
    let Some(SqlCreationNamespace::Ordered(schemas)) = scope else {
        return Vec::new();
    };
    schemas
        .iter()
        .filter(|s| s.as_str() != "pg_temp" && state.clear_key(&format!("{s}.{target_part}")))
        .cloned()
        .collect()
}

pub(super) fn record_table_event(
    event: &SqlTableSchemaEvent,
    file: &SqlSchemaFileFacts,
    declared: Option<&str>,
    live_temp_tables: &mut BTreeMap<String, bool>,
    created_and_base: (&mut BTreeSet<String>, &mut BTreeSet<String>),
    non_view: &mut TableNonViewState,
) {
    let (created, baseline_tables) = created_and_base;
    match event {
        SqlTableSchemaEvent::Create {
            temporary: true,
            if_not_exists,
            on_commit_drop,
            relation_key,
            ..
        } => {
            let bare = relation_suffix_key(relation_key);
            if !(*if_not_exists && live_temp_tables.contains_key(bare)) {
                live_temp_tables.insert(bare.to_owned(), *on_commit_drop);
            }
        }
        SqlTableSchemaEvent::Create {
            temporary: false,
            if_not_exists,
            relation_key,
            creation_namespace,
            ..
        } => {
            let key = permanent_table_key(relation_key, Some(creation_namespace), declared);
            if !key.starts_with("pg_temp.") {
                non_view.seen.insert(key.clone());
                if !*if_not_exists {
                    non_view.known.insert(key.clone());
                    created.remove(&key);
                }
            }
        }
        SqlTableSchemaEvent::Drop {
            relation_key,
            search_path,
            on_commit_only,
            ..
        } => {
            let bare = relation_suffix_key(relation_key);
            let scope = search_path
                .as_ref()
                .or_else(|| file.search_path_before(event.position()));
            let temp_hit = relation_key.starts_with("pg_temp.")
                || (bare == relation_key
                    && SqlCreationNamespace::mutation_key(
                        scope.or(Some(&SqlCreationNamespace::Ambient)),
                        bare,
                        declared,
                        |cand| {
                            cand.strip_prefix("pg_temp.")
                                .is_some_and(|b| live_temp_tables.contains_key(b))
                        },
                    )
                    .is_some_and(|k| k.starts_with("pg_temp.")));
            if temp_hit {
                if !*on_commit_only || live_temp_tables.get(bare) == Some(&true) {
                    live_temp_tables.remove(bare);
                }
            } else if !*on_commit_only {
                let key = permanent_table_key(relation_key, scope, declared);
                if !key.starts_with("pg_temp.") {
                    record_perm_drop(&key, bare, scope, (created, baseline_tables), non_view);
                }
            }
        }
        _ => {}
    }
}

fn record_perm_drop(
    key: &str,
    bare: &str,
    scope: Option<&SqlCreationNamespace>,
    created_and_base: (&mut BTreeSet<String>, &mut BTreeSet<String>),
    non_view: &mut TableNonViewState,
) {
    let (created, baseline_tables) = created_and_base;
    if relation_suffix_key(key) != key {
        non_view.known.insert(key.to_owned());
        non_view.seen.remove(key);
        created.remove(key);
        baseline_tables.remove(key);
        return;
    }
    match scope {
        Some(SqlCreationNamespace::Ordered(schemas)) => {
            let first = schemas
                .iter()
                .find(|s| s.as_str() != "pg_temp")
                .map(|s| format!("{s}.{bare}"));
            if let Some(k) = first.filter(|k| non_view.seen.contains(k)) {
                non_view.known.insert(k.clone());
                non_view.seen.remove(&k);
                created.remove(&k);
                baseline_tables.remove(&k);
                return;
            }
            for s in schemas.iter().filter(|s| s.as_str() != "pg_temp") {
                let cand = format!("{s}.{bare}");
                non_view.maybe.insert(cand.clone());
                baseline_tables.remove(&cand);
            }
        }
        Some(SqlCreationNamespace::Unresolved) => {
            non_view.maybe.insert(bare.to_owned());
            baseline_tables.retain(|k| relation_suffix_key(k) != bare);
        }
        _ => {
            non_view.known.insert(key.to_owned());
            created.remove(key);
            baseline_tables.remove(key);
        }
    }
}

pub(super) enum TempResolution {
    DefiniteTemp,
    AmbiguousEarlier(Vec<String>),
    Permanent,
}

pub(super) fn temp_resolution(
    name: &SqlQualifiedName,
    scope: Option<&SqlCreationNamespace>,
    live_temp: &BTreeSet<String>,
    created: &BTreeSet<String>,
) -> TempResolution {
    if is_pg_temp(name.schema.as_deref()) {
        return TempResolution::DefiniteTemp;
    }
    let bare = relation_part_key(&name.name);
    if name.schema.is_some() || !live_temp.contains(&bare) {
        return TempResolution::Permanent;
    }
    if let Some(SqlCreationNamespace::Ordered(schemas)) = scope {
        if let Some(pg_pos) = schemas.iter().position(|s| s == "pg_temp") {
            let earlier: Vec<_> = schemas[..pg_pos].iter().filter(|&s| s != "pg_temp").cloned().collect();
            if earlier.iter().any(|s| created.contains(&format!("{s}.{bare}"))) {
                return TempResolution::Permanent;
            }
            return if earlier.is_empty() { TempResolution::DefiniteTemp } else { TempResolution::AmbiguousEarlier(earlier) };
        }
    }
    TempResolution::DefiniteTemp
}
