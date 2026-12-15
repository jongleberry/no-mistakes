use super::{relation_part_key, SchemaCatalog};
use no_mistakes_postgres_sql::statement_facts::PendingChange;

/// Resolve against the inventories at ALTER, even if the read uses another path.
pub(super) fn binding<'a>(
    catalog: &SchemaCatalog,
    change: &'a PendingChange,
    defaults: &'a [String],
) -> Option<&'a str> {
    if let Some(owner) = &change.schema {
        return Some(owner);
    }
    let path = match change.path.as_deref()? {
        [] => defaults,
        path => path,
    };
    // CREATE targets the first existing schema, even when it has no such table.
    // An inventory for a later namesake cannot establish that destination.
    if change.creates_table {
        let first = path.first()?;
        return catalog
            .has_schema_inventory(first)
            .then_some(first.as_str());
    }
    // RENAME TO never performs a second lookup for its destination.
    let name = match (&change.rename, &change.column) {
        (Some(rename), None) => rename.source.clone(),
        _ => relation_part_key(&change.table),
    };
    lookup(catalog, change, path, &name, None)
}

pub(super) fn lookup<'a>(
    catalog: &SchemaCatalog,
    change: &PendingChange,
    path: &'a [String],
    name: &str,
    local: Option<&str>,
) -> Option<&'a str> {
    use no_mistakes_postgres_sql::{
        statement_facts::SqlRelationPresence as Presence, SearchPathResolution,
    };
    for schema in path {
        let key = format!("{}.{name}", relation_part_key(schema));
        if local == Some(schema.as_str()) {
            return Some(schema);
        }
        match change.presence.get(&key) {
            Some(Presence::Absent) => continue,
            Some(Presence::Present | Presence::Occupied) => {}
            Some(_) => return None,
            None if (catalog.declared_schema().is_some() || catalog.has_exact_relation(&key))
                && catalog.bounded_relation(&key).is_some() => {}
            None => match catalog.resolve_before_temp(std::slice::from_ref(schema), name) {
                SearchPathResolution::Temporary => continue,
                SearchPathResolution::Unknown => return None,
                SearchPathResolution::Physical(_) => {}
            },
        }
        return Some(schema);
    }
    None
}
