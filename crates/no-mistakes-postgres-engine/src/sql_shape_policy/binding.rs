use super::{relation_part_key, SchemaCatalog};
use no_mistakes_postgres_sql::statement_facts::{PendingChange, SqlRelationPresence as Presence};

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
    lookup(catalog, change, path, &name, &Default::default())
}

fn lookup<'a>(
    catalog: &SchemaCatalog,
    change: &PendingChange,
    path: &'a [String],
    name: &str,
    local: &std::collections::BTreeMap<&str, bool>,
) -> Option<&'a str> {
    use no_mistakes_postgres_sql::SearchPathResolution;
    for schema in path {
        let key = format!("{}.{name}", relation_part_key(schema));
        if let Some(present) = local.get(schema.as_str()) {
            if *present {
                return Some(schema);
            }
            continue;
        }
        match change.presence.get(&key) {
            Some(Presence::Absent) => continue,
            Some(Presence::Present | Presence::Occupied) => {}
            Some(Presence::IfPresent(from)) => {
                let source = super::relation_suffix_key(from);
                match catalog.resolve_before_temp(std::slice::from_ref(schema), source) {
                    SearchPathResolution::Temporary => continue,
                    SearchPathResolution::Unknown => return None,
                    SearchPathResolution::Physical(_) => {}
                }
            }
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

// Bare and qualified entries can describe the same relation. Replay only
// this source's lifetime, resolving each DDL on its own statement-time path.
pub(super) fn source_owner<'a>(
    catalog: &SchemaCatalog,
    change: &PendingChange,
    path: &'a [String],
    source: &str,
    earlier: &[PendingChange],
    defaults: &[String],
) -> Option<&'a str> {
    let mut local = std::collections::BTreeMap::new();
    if change.presence.contains_key(source) {
        for item in earlier.iter().filter(|item| {
            (item.creates_table || item.column.is_none())
                && relation_part_key(&item.table) == source
        }) {
            let owner = if item.schema.is_some() || item.creates_table || item.rename.is_some() {
                let Some(owner) = binding(catalog, item, defaults) else {
                    if item.rename.is_some() {
                        continue;
                    }
                    return None;
                };
                // A qualified IF EXISTS destination still depends on the
                // source inventory. Leave it for lookup to resolve.
                if item.rename.is_some()
                    && matches!(
                        change
                            .presence
                            .get(&format!("{}.{source}", relation_part_key(owner))),
                        Some(Presence::IfPresent(_))
                    )
                {
                    local.remove(owner);
                    continue;
                }
                owner
            } else {
                let at_drop = match item.path.as_deref()? {
                    [] => defaults,
                    explicit => explicit,
                };
                // DROP IF EXISTS may find no source. It cannot erase a later CREATE.
                let Some(owner) = lookup(catalog, item, at_drop, source, &local) else {
                    continue;
                };
                owner
            };
            local.insert(owner, item.creates_table || item.rename.is_some());
        }
    }
    lookup(catalog, change, path, source, &local)
}

pub(super) fn binding_at<'a>(
    catalog: &SchemaCatalog,
    change: &'a PendingChange,
    defaults: &'a [String],
    earlier: &[PendingChange],
) -> Option<&'a str> {
    let Some(rename) = change
        .rename
        .as_ref()
        .filter(|_| change.column.is_none() && change.schema.is_none())
    else {
        return binding(catalog, change, defaults);
    };
    let path = match change.path.as_deref()? {
        [] => defaults,
        explicit => explicit,
    };
    // The paired source removal belongs to this rename, not its input.
    let prior = &earlier[..earlier.len().saturating_sub(1)];
    source_owner(catalog, change, path, &rename.source, prior, defaults)
}
