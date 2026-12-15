use super::{replay, Identity};
use super::{Creation, LiveColumn, LiveTable, LiveTables};
use no_mistakes_postgres_engine::SqlColumnMetadata;
use no_mistakes_postgres_sql::idents::relation_suffix_key;

pub(super) fn create<'a>(
    tables: &mut LiveTables<'a>,
    key: &'a str,
    name: &'a str,
    columns: &'a [SqlColumnMetadata],
    creation: Creation<'_>,
) {
    let if_not_exists = creation.if_not_exists;
    let complete = creation.complete;
    let bare = relation_suffix_key(key);
    let plan = replay::creation(
        &mut tables.relations,
        key,
        creation.namespace,
        tables.namespace.as_deref(),
        creation.temporary,
        creation.on_commit_drop,
        if_not_exists,
    );
    let target = plan.target;
    let temporary = plan.temporary;
    if if_not_exists && !temporary && tables.view_occupies(&target, bare) {
        return;
    }
    if (matches!(plan.guard, replay::Guard::Keep) && !tables[&target].possibly_dropped)
        || (if_not_exists
            && tables
                .get(&target)
                .is_some_and(|table| table.creation_uncertain))
    {
        if let Some(existing) = tables.get_mut(&target) {
            existing.identity.visible_by_bare |= plan.identity.visible_by_bare;
        }
        return;
    }
    if if_not_exists && !temporary {
        if let Some(old) = tables.get_mut(&target).filter(|old| old.possibly_dropped) {
            // The surviving and recreated definitions agree on these writes.
            let same_order = complete && old.has_known_order()
                && old.columns.iter().map(|c| c.name).eq(columns.iter().map(|c| c.name.as_str()));
            let same_shape = same_order && old.columns.iter().zip(columns)
                .all(|(old, new)| old.generated == new.is_generated);
            if same_shape {
                old.reconcile_sources(columns);
            } else {
                old.columns.retain(|prior| prior.generated && columns.iter().any(|new| {
                    new.is_generated && prior.name == new.name
                }));
                old.creation_uncertain = true;
            }
            old.possibly_dropped = false;
            return;
        }
    }
    let creation_uncertain = !matches!(plan.guard, replay::Guard::Apply)
        || (if_not_exists && !temporary && tables.view_has_ambiguous_match(&target, bare));
    if !if_not_exists && !temporary {
        tables.retire_unresolved_add(&target, None);
    }
    tables.insert(
        target,
        LiveTable {
            name,
            columns: if creation_uncertain {
                Vec::new()
            } else {
                columns.iter().map(LiveColumn::from).collect()
            },
            complete,
            ordered: complete,
            catalog_order: None,
            unreplayed_drops: Default::default(),
            temporary,
            identity: if creation_uncertain {
                plan.identity.without_qualification()
            } else {
                plan.identity
            },
            guarded_drop: false,
            possibly_dropped: false,
            creation_uncertain,
        },
    );
}

pub(super) fn add<'a>(
    tables: &mut LiveTables<'a>,
    key: &str,
    table: &'a str,
    column: LiveColumn<'a>,
    if_not_exists: bool,
    table_if_exists: bool,
) {
    let Some(key) = replay::alter_key(&mut tables.relations, key, table_if_exists) else {
        return;
    };
    let entry = tables.entry(key.clone()).or_insert_with(|| LiveTable {
        name: table,
        columns: Vec::new(),
        complete: false,
        ordered: false,
        catalog_order: None,
        unreplayed_drops: Default::default(),
        temporary: key.starts_with("pg_temp."),
        identity: Identity::inferred(&key),
        guarded_drop: false,
        possibly_dropped: false,
        creation_uncertain: false,
    });
    if entry.creation_uncertain && if_not_exists {
        return;
    }
    let name = column.name;
    if let Some(existing) = entry.columns.iter_mut().find(|column| column.name == name) {
        if !if_not_exists {
            *existing = column;
        } else if let Some(generated) = existing.generated_after_guard.take() {
            existing.generated = generated;
        }
    } else if let Some((order, &slot)) = entry
        .catalog_order
        .as_ref()
        .and_then(|order| order.get(name).map(|slot| (order, slot)))
    {
        let at = entry
            .columns
            .iter()
            .position(|prior| order.get(prior.name).is_some_and(|&prior| prior > slot))
            .unwrap_or(entry.columns.len());
        if at < entry.columns.len()
            && entry.columns[at..]
                .iter()
                .any(|prior| !order.contains_key(prior.name))
        {
            entry.ordered = false;
        }
        entry.columns.insert(at, column);
    } else {
        if !entry.guards_applied() {
            entry.ordered = false;
        }
        entry.columns.push(column);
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
