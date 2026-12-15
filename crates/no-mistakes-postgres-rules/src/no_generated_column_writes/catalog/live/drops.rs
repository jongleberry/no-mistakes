use super::{replay, LiveTables};
use no_mistakes_postgres_sql::idents::relation_suffix_key;
use no_mistakes_postgres_sql::types::SqlCreationNamespace;

pub(super) fn drop_table(
    tables: &mut LiveTables<'_>,
    scope: Option<&SqlCreationNamespace>,
    relation_key: &str,
    on_commit_only: bool,
    guarded: bool,
) {
    // The transaction projector can still name the pre-rename relation.
    // At commit all ON COMMIT DROP identities expire together.
    if on_commit_only {
        tables
            .relations
            .retain(|_, table| !table.identity.on_commit_drop);
        return;
    }
    if let Some(key) = replay::mutation_key(
        &tables.relations,
        scope,
        tables.namespace.as_deref(),
        relation_key,
    )
    // A bare DROP may have skipped the only known off-path peer.
    .filter(|key| {
        relation_suffix_key(key) != key
            || tables.contains_key(key.as_ref())
            || tables.contains_key(&format!(
                "{}.{key}",
                tables.namespace.as_deref().unwrap_or("public")
            ))
    })
    .and_then(|key| {
        tables.note_guarded_drop(&key, guarded, true);
        replay::drop_table(&mut tables.relations, &key, false, guarded)
    }) {
        tables.dropped(key);
    } else if !on_commit_only && relation_suffix_key(relation_key) != relation_key {
        tables.dropped(relation_key.to_owned());
    } else {
        tables.unresolved_drop(relation_key, scope);
    }
}

pub(super) fn drop_columns(
    tables: &mut LiveTables<'_>,
    key: &str,
    columns: &[String],
    cascade: bool,
    guarded: bool,
) {
    let Some(key) = replay::alter_key(&mut tables.relations, key, guarded) else {
        if let Some(entry) = tables.get_mut(relation_suffix_key(key)) {
            entry.drop_at_placement(key, columns, cascade);
        }
        return;
    };
    if let Some(entry) = tables.get_mut(&key) {
        entry.select_placement(&key);
        entry.drop_at_placement(&key, columns, cascade);
        let removed = replay::removed_columns(
            columns,
            cascade,
            entry
                .columns
                .iter()
                .map(|col| (col.name, col.generated_sources.as_ref())),
        );
        if cascade && entry.divergent_cascade(&removed, columns) {
            entry.creation_uncertain = true;
        }
        if cascade
            && (!entry.complete
                || entry
                    .columns
                    .iter()
                    .any(|column| removed.contains(column.name)))
        {
            entry.complete = false;
            entry.ordered = false;
        }
        entry
            .columns
            .retain(|column| !removed.contains(column.name));
        entry.reconcile_move();
        for name in &removed {
            entry.unreplayed_drops.remove(name.as_str());
            if let Some(order) = entry.catalog_order.as_mut() {
                std::sync::Arc::make_mut(order).remove(name.as_str());
            }
        }
        for name in removed {
            tables.retire_unresolved_add(&key, Some(&name));
        }
    } else {
        for name in columns {
            tables.retire_unresolved_add(&key, Some(name));
        }
    }
}

impl LiveTables<'_> {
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
                table.complete &= !whole_table;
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
}

pub(super) fn apply_columns(
    tables: &mut LiveTables<'_>,
    scope: Option<&SqlCreationNamespace>,
    relation_key: &str,
    columns: &[String],
    cascade: bool,
    if_exists: bool,
) {
    if let Some(key) = tables.column_target(scope, relation_key, None, false, false) {
        tables.note_guarded_drop(&key, if_exists, false);
        drop_columns(tables, &key, columns, cascade, if_exists);
        if relation_suffix_key(relation_key) != relation_key {
            for col in columns {
                tables.retire_unresolved_add(relation_key, Some(col));
            }
        }
    } else {
        for col in columns {
            tables.retire_unresolved_add(relation_key, Some(col));
        }
    }
}
