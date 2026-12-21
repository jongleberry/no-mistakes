use super::CatalogConflict;
use crate::catalog::from_state::format_relation_key;
use crate::catalog::snapshot::{Snapshot, SnapshotTable};
use no_mistakes_postgres_sql::{idents::pg_quote_ident, SchemaState};

pub(super) fn reconcile(
    state: &SchemaState,
    sql: &Snapshot,
    source: &mut Snapshot,
    conflicts: &mut Vec<CatalogConflict>,
) -> impl Iterator<Item = (String, Option<SnapshotTable>)> {
    let mut stale_entries = Vec::new();
    for ((schema, name), migration) in &state.dropped_tables {
        if source
            .schema
            .as_deref()
            .is_some_and(|scope| schema != scope)
        {
            continue;
        }
        let observed_key = format_relation_key(schema, name, source.schema.as_deref());
        let Some(candidate) = source.tables.remove(&observed_key) else {
            continue;
        };
        let relation = format!("{}.{}", pg_quote_ident(schema), pg_quote_ident(name));
        conflicts.push(CatalogConflict {
            object: format!("table:{relation}"),
            relation,
            category: None,
            migration: migration.clone(),
            field: "presence",
            migration_value: serde_json::json!(false),
            catalog_value: serde_json::json!(true),
        });
        stale_entries.push((
            format_relation_key(schema, name, sql.schema.as_deref()),
            Some(candidate),
        ));
    }
    stale_entries.into_iter()
}

#[cfg(test)]
mod tests;
