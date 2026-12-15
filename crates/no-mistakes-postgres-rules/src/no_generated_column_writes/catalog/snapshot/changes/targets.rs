use no_mistakes_postgres_engine::SqlTableSchemaEvent;
use no_mistakes_postgres_sql::idents::relation_suffix_key;
use no_mistakes_postgres_sql::types::SqlCreationNamespace;
use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};

pub(super) fn creation_key<'a>(
    key: &'a str,
    scope: &SqlCreationNamespace,
    declared: Option<&str>,
) -> Cow<'a, str> {
    if let Some(schema) = scope
        .schema(declared)
        .filter(|_| relation_suffix_key(key) == key)
    {
        Cow::Owned(format!("{schema}.{key}"))
    } else {
        Cow::Borrowed(key)
    }
}

pub(super) fn permanent_target<'a>(
    event: &'a SqlTableSchemaEvent,
    scope: Option<&SqlCreationNamespace>,
    declared: Option<&str>,
    temporary: &mut BTreeMap<String, bool>,
    permanent_exists: impl Fn(&str) -> bool,
    was_dropped: impl Fn(&str) -> bool,
) -> Option<Cow<'a, str>> {
    match event {
        SqlTableSchemaEvent::SetSchema { .. } => None,
        SqlTableSchemaEvent::Drop {
            on_commit_only: true,
            ..
        } => {
            temporary.retain(|_, drop| !*drop);
            None
        }
        SqlTableSchemaEvent::Create {
            relation_key,
            temporary: true,
            on_commit_drop,
            ..
        } => {
            temporary
                .entry(relation_suffix_key(relation_key).to_owned())
                .or_insert(*on_commit_drop);
            None
        }
        SqlTableSchemaEvent::Create {
            if_not_exists: true,
            relation_key,
            creation_namespace,
            ..
        } => {
            let key = creation_key(relation_key, creation_namespace, declared);
            was_dropped(&key).then_some(key)
        }
        SqlTableSchemaEvent::Create {
            relation_key,
            creation_namespace,
            ..
        } => Some(creation_key(relation_key, creation_namespace, declared)),
        SqlTableSchemaEvent::AddColumn { relation_key, .. }
        | SqlTableSchemaEvent::DropColumn { relation_key, .. }
        | SqlTableSchemaEvent::Drop { relation_key, .. } => {
            let bare = relation_suffix_key(relation_key);
            if matches!(scope, Some(SqlCreationNamespace::Ordered(_))) {
                let key =
                    SqlCreationNamespace::mutation_key(scope, relation_key, declared, |key| {
                        key.strip_prefix("pg_temp.").map_or_else(
                            || permanent_exists(key),
                            |bare| temporary.contains_key(bare),
                        )
                    })?;
                if !key.starts_with("pg_temp.") {
                    return Some(key);
                }
                if matches!(event, SqlTableSchemaEvent::Drop { .. }) {
                    temporary.remove(bare);
                }
                return None;
            }
            let targets_temporary = relation_key.starts_with("pg_temp.")
                || (bare == relation_key && temporary.contains_key(bare));
            if !targets_temporary {
                return SqlCreationNamespace::mutation_key(scope, relation_key, declared, |_| {
                    false
                })
                .filter(|key| !key.starts_with("pg_temp."));
            }
            if matches!(event, SqlTableSchemaEvent::Drop { .. }) {
                temporary.remove(bare);
            }
            None
        }
    }
}

impl super::MigrationChanges<'_> {
    // Keep the same placement evidence as live creation. A successful
    // qualified CREATE excludes that schema even after a subsequent DROP.
    pub(super) fn record_placement(
        &mut self,
        event: &SqlTableSchemaEvent,
        key: &str,
        visible: &BTreeSet<String>,
    ) {
        let SqlTableSchemaEvent::Create {
            creation_namespace,
            if_not_exists,
            ..
        } = event
        else {
            return;
        };
        let bare = relation_suffix_key(key);
        if key == bare {
            if !if_not_exists {
                self.placements.remove(bare);
            }
            if let SqlCreationNamespace::Ordered(path) = creation_namespace {
                let mut possible = Vec::new();
                for schema in path {
                    let occupied = visible.contains(&format!("{schema}.{bare}"));
                    if *if_not_exists || !occupied {
                        possible.push(schema.clone());
                    }
                    // A guarded CREATE can stop at an existing relation.
                    // Its schema must exist, so later entries cannot win.
                    if *if_not_exists && occupied {
                        break;
                    }
                }
                self.placements.entry(key.to_owned()).or_default().push(
                    super::ordered::Placement {
                        path: possible,
                        ..Default::default()
                    },
                );
            }
        } else if !if_not_exists {
            let Some(paths) = self.placements.get_mut(bare) else {
                return;
            };
            for placement in paths {
                placement
                    .possible_survivors
                    .retain(|schema| key != format!("{schema}.{bare}"));
                placement
                    .path
                    .retain(|schema| key != format!("{schema}.{bare}"));
            }
        }
    }

    pub(super) fn record_guarded_create(
        &mut self,
        event: &SqlTableSchemaEvent,
        namespace: Option<&str>,
    ) {
        if let SqlTableSchemaEvent::Create {
            relation_key,
            creation_namespace,
            temporary: false,
            if_not_exists: true,
            ..
        } = event
        {
            if !relation_key.starts_with("pg_temp.") {
                self.guarded_creates
                    .insert(creation_key(relation_key, creation_namespace, namespace).into_owned());
            }
        }
    }
}
