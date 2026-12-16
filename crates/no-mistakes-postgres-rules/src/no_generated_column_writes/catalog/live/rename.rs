use super::{replay, LiveTables};
use no_mistakes_postgres_engine::SqlSchemaFileFacts;
use no_mistakes_postgres_sql::schema_state::{
    SqlSchemaEvent, SqlSchemaEventKind, SqlSchemaTableMutation,
};
use std::sync::Arc;

pub(in super::super) fn column<'a>(
    tables: &mut LiveTables<'a>,
    file: &SqlSchemaFileFacts,
    event: &'a SqlSchemaEvent,
) {
    let SqlSchemaEventKind::AlterTable {
        table, mutation, ..
    } = &event.kind
    else {
        return;
    };
    let scope = event
        .search_path
        .as_ref()
        .or_else(|| file.search_path_before(event.execution_position()));
    let name = super::views::view_identity(table, None, None);
    let target = no_mistakes_postgres_sql::types::SqlCreationNamespace::mutation_key(
        scope,
        &name,
        tables.namespace.as_deref(),
        |candidate| tables.contains_key(candidate) || tables.occupied_views.contains(candidate),
    );
    if target.is_some_and(|key| tables.occupied_views.contains(key.as_ref())) {
        return;
    }
    let Some(key) =
        replay::mutation_key(&tables.relations, scope, tables.namespace.as_deref(), &name)
    else {
        return;
    };
    if let SqlSchemaTableMutation::RenameTable { new } = mutation {
        if let Some(schema) = table
            .schema
            .as_deref()
            .filter(|_| !key.starts_with("pg_temp."))
        {
            tables.rename_untracked(&key, schema, new);
        }
        if key.starts_with("pg_temp.") {
            // Reuse the snapshot decision when a DROP left a surviving
            // namesake that a single live bare key cannot represent.
            let temporary = tables
                .temp_renames
                .get(&(file.path.as_path(), event.source_order.as_slice()))
                .copied()
                .unwrap_or_else(|| {
                    table.schema.is_some()
                        || !tables.get(&name).is_some_and(|entry| {
                            entry.identity.ordered_path().is_some_and(|path| {
                                earlier_permanent(scope, |schema| path.iter().any(|s| s == schema))
                            })
                        })
                });
            if !temporary {
                return;
            }
            let dest = format!(
                "pg_temp.{}",
                no_mistakes_postgres_sql::idents::relation_part_key(new)
            );
            if let Some(mut entry) = tables.relations.remove(key.as_ref()) {
                entry.name = new;
                tables.relations.insert(dest, entry);
            }
        }
        return;
    }
    let SqlSchemaTableMutation::RenameColumn { old, new } = mutation else {
        return;
    };
    if let Some(entry) = tables.get_mut(key.as_ref()) {
        rename(entry, old, new);
    }
    tables.copy_earlier(scope, &name, &key, None, Some((old, new)));
    tables.transfer_adds(&key, &key, Some((old, new)));
}

pub(in super::super) fn rename<'a>(entry: &mut super::LiveTable<'a>, from: &str, to: &'a str) {
    if !entry.columns.iter().any(|column| column.name == from) {
        return;
    }
    for column in &mut entry.columns {
        if column.name == from {
            column.name = to;
        }
        if column.generated_sources.iter().any(|name| name == from) {
            for source in column.generated_sources.to_mut() {
                if source == from {
                    to.clone_into(source);
                }
            }
            column.generated_sources.to_mut().sort_unstable();
        }
    }
    if let Some(order) = &mut entry.catalog_order {
        let order = Arc::make_mut(order);
        if let Some(index) = order.remove(from) {
            order.insert(to, index);
        }
    }
}

pub(in super::super) fn earlier_permanent(
    scope: Option<&no_mistakes_postgres_sql::types::SqlCreationNamespace>,
    possible: impl Fn(&str) -> bool,
) -> bool {
    let Some(no_mistakes_postgres_sql::types::SqlCreationNamespace::Ordered(path)) = scope else {
        return false;
    };
    path.iter()
        .position(|s| s == "pg_temp")
        .is_some_and(|i| path[..i].iter().any(|s| possible(s)))
}

pub(super) fn schema(tables: &mut LiveTables<'_>, old: &str, new: &str) {
    use no_mistakes_postgres_sql::idents::{relation_part_key, relation_suffix_key};
    let old = relation_part_key(old);
    let new = relation_part_key(new);
    tables.fresh_schemas.remove(&new);
    if let Some(incoming) = tables.fresh_schemas.remove(&old) {
        tables.fresh_schemas.insert(new.clone(), incoming);
    }
    // Compare whole schema keys, including quoted identifiers containing dots.
    let renamed = |key: &str| {
        let bare = relation_suffix_key(key);
        (key == format!("{old}.{bare}")).then(|| format!("{new}.{bare}"))
    };
    for (key, entry) in std::mem::take(&mut tables.relations) {
        let destination = renamed(&key).unwrap_or(key);
        tables.relations.insert(destination, entry);
    }
    for keys in [&mut tables.occupied_views, &mut tables.absent] {
        *keys = std::mem::take(keys)
            .into_iter()
            .map(|key| renamed(&key).unwrap_or(key))
            .collect();
    }
    for add in &mut tables.unresolved_adds {
        for schema in add.schemas.iter_mut().flatten() {
            if *schema == old {
                schema.clone_from(&new);
            }
        }
        if add.retired_schemas.remove(&old) {
            add.retired_schemas.insert(new.clone());
        }
    }
}
