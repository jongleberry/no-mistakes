use super::{relation_part_key, SchemaCatalog};
mod replay;
use no_mistakes_postgres_sql::statement_facts::{PendingChange, SqlRelationPresence as Presence};
pub(super) use replay::already_present;
pub(super) use replay::{replay, resolve};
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
        return catalog.creation_schema(path);
    }
    // RENAME TO never performs a second lookup for its destination.
    let name = match (&change.rename, &change.column) {
        (Some(rename), None) => rename.source.clone(),
        _ => relation_part_key(&change.table),
    };
    lookup(catalog, &change.presence, path, &name, &Default::default())
        .ok()
        .flatten()
}

// Ok(None) proves vacancy. An incomplete inventory cannot prove a guard skipped.
pub(super) fn lookup<'a>(
    catalog: &SchemaCatalog,
    presence: &BTreeMap<String, Presence>,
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
            .or_else(|| presence.get(&key))
        {
            Some(Presence::Absent) => continue,
            Some(Presence::Present | Presence::View | Presence::Occupied) => {}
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
    let local = if change.presence.contains_key(source) {
        replay(catalog, earlier, defaults)
    } else {
        BTreeMap::new()
    };
    lookup(catalog, &change.presence, path, source, &local)
        .ok()
        .flatten()
}

pub(super) fn binding_at<'a>(
    catalog: &SchemaCatalog,
    change: &'a PendingChange,
    defaults: &'a [String],
    earlier: &[PendingChange],
) -> Option<&'a str> {
    // Temporary names win unless the configured path explicitly puts
    // a permanent table before pg_temp at the ALTER statement.
    if change.implicit_temp_target {
        let end = defaults.iter().position(|s| s == "pg_temp").unwrap_or(0);
        let name = relation_part_key(&change.table);
        return lookup(
            catalog,
            &change.presence,
            &defaults[..end],
            &name,
            &replay(catalog, earlier, defaults),
        )
        .ok()
        .map(|schema| schema.unwrap_or("pg_temp"));
    }
    // A candidate can be a vacancy when the earlier rename skipped.
    // Settle that rename on its own path before binding this column change.
    if change.schema.is_none() && change.column.is_some() && !change.creates_table {
        let path = match change.path.as_deref()? {
            [] => defaults,
            explicit => explicit,
        };
        let name = relation_part_key(&change.table);
        return candidate_owner(catalog, &change.presence, path, &name, earlier, defaults);
    }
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

/// Replay only the candidate actually reached. A later candidate cannot
/// weaken an earlier catalog binding or fill a known vacancy there.
pub(super) fn candidate_owner<'a>(
    catalog: &SchemaCatalog,
    presence: &BTreeMap<String, Presence>,
    path: &'a [String],
    name: &str,
    history: &[PendingChange],
    defaults: &[String],
) -> Option<&'a str> {
    let empty = BTreeMap::new();
    let resolved = std::cell::OnceCell::new();
    for schema in path {
        let key = format!("{}.{name}", relation_part_key(schema));
        let local = if presence.get(&key) == Some(&Presence::RenameCandidate) {
            resolved.get_or_init(|| replay(catalog, history, defaults))
        } else {
            &empty
        };
        if let Some(owner) =
            lookup(catalog, presence, std::slice::from_ref(schema), name, local).ok()?
        {
            return Some(owner);
        }
    }
    None
}
