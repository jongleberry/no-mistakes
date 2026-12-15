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
    if let Some(key) = replay::mutation_key(
        &tables.relations,
        scope,
        tables.namespace.as_deref(),
        relation_key,
    )
    // A bare DROP may have skipped the only known off-path peer.
    .filter(|key| {
        on_commit_only
            || relation_suffix_key(key) != key
            || tables.contains_key(key.as_ref())
            || tables.contains_key(&format!(
                "{}.{key}",
                tables.namespace.as_deref().unwrap_or("public")
            ))
    })
    .and_then(|key| {
        tables.note_guarded_drop(&key, guarded, true);
        replay::drop_table(&mut tables.relations, &key, on_commit_only, guarded)
    }) {
        tables.retire_unresolved_add(&key, None);
    } else if !on_commit_only {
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
        return;
    };
    if let Some(entry) = tables.get_mut(&key) {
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
