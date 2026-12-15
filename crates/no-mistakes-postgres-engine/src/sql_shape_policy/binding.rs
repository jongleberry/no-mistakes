use super::{relation_part_key, SchemaCatalog};
use no_mistakes_postgres_sql::statement_facts::ColumnAction;
use no_mistakes_postgres_sql::statement_facts::{PendingChange, SqlRelationPresence as Presence};
use std::collections::BTreeMap;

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
        .ok()
        .flatten()
}

// Ok(None) proves vacancy. An incomplete inventory cannot prove a guard skipped.
fn lookup<'a>(
    catalog: &SchemaCatalog,
    change: &PendingChange,
    path: &'a [String],
    name: &str,
    local: &BTreeMap<String, Presence>,
) -> Result<Option<&'a str>, ()> {
    use no_mistakes_postgres_sql::SearchPathResolution;
    for schema in path {
        let key = format!("{}.{name}", relation_part_key(schema));
        match local
            .get(&key)
            .or_else(|| local.get(name))
            .or_else(|| change.presence.get(&key))
        {
            Some(Presence::Absent) => continue,
            Some(Presence::Present | Presence::Occupied) => {}
            Some(Presence::IfPresent(from)) => {
                let source = super::relation_suffix_key(from);
                match catalog.resolve_before_temp(std::slice::from_ref(schema), source) {
                    SearchPathResolution::Temporary => continue,
                    SearchPathResolution::Unknown => return Err(()),
                    SearchPathResolution::Physical(_) => {}
                }
            }
            Some(_) => return Err(()),
            None if (catalog.declared_schema().is_some() || catalog.has_exact_relation(&key))
                && catalog.bounded_relation(&key).is_some() => {}
            None => match catalog.resolve_before_temp(std::slice::from_ref(schema), name) {
                SearchPathResolution::Temporary => continue,
                SearchPathResolution::Unknown => return Err(()),
                SearchPathResolution::Physical(_) => {}
            },
        }
        return Ok(Some(schema));
    }
    Ok(None)
}

// Bare and qualified entries can describe the same relation. Replay
// their lifetimes, resolving each DDL on its own statement-time path.
pub(super) fn source_owner<'a>(
    catalog: &SchemaCatalog,
    change: &PendingChange,
    path: &'a [String],
    source: &str,
    earlier: &[PendingChange],
    defaults: &[String],
) -> Option<&'a str> {
    let mut local = BTreeMap::new();
    if change.presence.contains_key(source) {
        // Apply each rename as one move. Its source is resolved before either
        // side is updated, so a chain can use any preceding bare creation.
        for item in earlier.iter().filter(|item| {
            (item.creates_table || item.column.is_none())
                && item.action != ColumnAction::RenameSource
        }) {
            record(catalog, item, defaults, &mut local);
        }
    }
    lookup(catalog, change, path, source, &local).ok().flatten()
}

fn record(
    catalog: &SchemaCatalog,
    item: &PendingChange,
    defaults: &[String],
    local: &mut BTreeMap<String, Presence>,
) {
    use Presence::{Absent, Possible, Present};
    let dest = relation_part_key(&item.table);
    let key = |owner: &str, name: &str| format!("{}.{name}", relation_part_key(owner));
    let source = item
        .rename
        .as_ref()
        .map_or(dest.as_str(), |r| super::relation_suffix_key(&r.source));
    let path = match (&item.schema, item.path.as_deref()) {
        (Some(owner), _) => std::slice::from_ref(owner),
        (_, Some([])) => defaults,
        (_, Some(path)) => path,
        _ => {
            // A role-dependent path may touch any namesake. A later
            // qualified statement can override this only for its own key.
            local.retain(|name, _| {
                let suffix = super::relation_suffix_key(name);
                suffix != dest && suffix != source
            });
            local.insert(source.to_owned(), Possible);
            local.insert(dest, Possible);
            return;
        }
    };
    let resolution = if item.creates_table || (item.schema.is_some() && item.rename.is_none()) {
        binding(catalog, item, defaults).map(Some).ok_or(())
    } else {
        lookup(catalog, item, path, source, local)
    };
    match resolution {
        Ok(Some(owner)) => {
            if !item.creates_table {
                local.insert(key(owner, source), Absent);
            }
            if item.creates_table || item.rename.is_some() {
                local.insert(key(owner, &dest), Present);
            }
        }
        Ok(None) => {}
        Err(()) => {
            for owner in path {
                local.insert(key(owner, source), Possible);
                local.insert(key(owner, &dest), Possible);
            }
        }
    }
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
