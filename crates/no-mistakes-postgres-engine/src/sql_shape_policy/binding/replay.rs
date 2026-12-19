use super::super::relation_suffix_key;
use super::{binding, lookup, relation_part_key, BTreeMap, PendingChange, Presence, SchemaCatalog};
use no_mistakes_postgres_sql::statement_facts::ColumnAction;

pub(in super::super) fn replay(
    catalog: &SchemaCatalog,
    earlier: &[PendingChange],
    defaults: &[String],
) -> BTreeMap<String, Presence> {
    resolve(catalog, earlier, defaults, false)
}

pub(in super::super) fn resolve(
    catalog: &SchemaCatalog,
    earlier: &[PendingChange],
    defaults: &[String],
    include_views: bool,
) -> BTreeMap<String, Presence> {
    let mut local = BTreeMap::new();
    // Resolve both sides of each move before changing either name.
    for item in earlier.iter().filter(|item| {
        (item.creates_table || item.column.is_none())
            && item.action != ColumnAction::RenameSource
            && (include_views || item.action != ColumnAction::View || !item.creates_table)
            && item.schema.as_deref() != Some("pg_temp")
    }) {
        record(catalog, item, defaults, &mut local);
    }
    local
}

pub(in super::super) fn already_present(
    catalog: &SchemaCatalog,
    earlier: &[PendingChange],
    defaults: &[String],
    item: &PendingChange,
    name: &str,
) -> bool {
    let local = replay(catalog, earlier, defaults);
    let suffix = relation_suffix_key(name);
    matches!(
        local
            .get(name)
            .or_else(|| local.get(suffix))
            .or_else(|| item.presence.get(name)),
        Some(Presence::Present | Presence::Occupied)
    )
}

fn record(
    catalog: &SchemaCatalog,
    item: &PendingChange,
    defaults: &[String],
    local: &mut BTreeMap<String, Presence>,
) {
    use Presence::{Possible, Present, View};
    let dest = relation_part_key(&item.table);
    let key = |owner: &str, name: &str| format!("{}.{name}", relation_part_key(owner));
    let source = item
        .rename
        .as_ref()
        .map_or(dest.as_str(), |r| relation_suffix_key(&r.source));
    if let ColumnAction::PossibleDrop(path) = &item.action {
        let path = if path.is_empty() { defaults } else { path };
        for schema in path {
            let candidate = key(schema, source);
            if local.get(&candidate) != Some(&Presence::Absent) {
                local.insert(candidate, Possible);
            }
        }
        return;
    }
    let path = match (&item.schema, item.path.as_deref()) {
        (Some(owner), _) => std::slice::from_ref(owner),
        (_, Some([])) => defaults,
        (_, Some(path)) => path,
        _ => {
            // A role-dependent path may touch any namesake. A later
            // qualified statement can override this only for its own key.
            // CREATE cannot replace an occupied namesake. A prior bare
            // mutation overrides any stale qualified snapshot.
            let preserve = item.creates_table && !item.incomplete_history;
            if preserve && !local.contains_key(source) {
                for (key, status) in item.presence.iter() {
                    if matches!(status, Present | View | Presence::Occupied)
                        && relation_suffix_key(key) == source
                    {
                        local.entry(key.clone()).or_insert(status.clone());
                    }
                }
            }
            local.retain(|name, status| {
                let suffix = relation_suffix_key(name);
                (suffix != dest && suffix != source)
                    || (preserve && matches!(status, Present | View | Presence::Occupied))
            });
            local.insert(source.to_owned(), Possible);
            local.insert(dest, Possible);
            return;
        }
    };
    let resolution = if item.creates_table || (item.schema.is_some() && item.rename.is_none()) {
        binding(catalog, item, defaults).map(Some).ok_or(())
    } else {
        lookup(catalog, &item.presence, path, source, local)
    };
    match resolution {
        Ok(Some(owner)) => {
            record_resolved(catalog, item, local, key(owner, source), key(owner, &dest));
        }
        Ok(None) => {}
        Err(()) => {
            for owner in path {
                let candidate = lookup(
                    catalog,
                    &item.presence,
                    std::slice::from_ref(owner),
                    source,
                    local,
                );
                // An ambiguous CREATE cannot evict a live namesake. Conversely,
                // a DROP or RENAME cannot select a known vacancy.
                if (item.creates_table
                    && !item.incomplete_history
                    && matches!(candidate, Ok(Some(_))))
                    || (!item.creates_table && candidate == Ok(None))
                {
                    continue;
                }
                local.insert(key(owner, source), Possible);
                local.insert(key(owner, &dest), Possible);
            }
        }
    }
}

fn record_resolved(
    catalog: &SchemaCatalog,
    item: &PendingChange,
    local: &mut BTreeMap<String, Presence>,
    source: String,
    destination: String,
) {
    // A local DROP supersedes catalog evidence. Read the source before
    // changing its presence so a rename carries its relation kind.
    let is_view = |key: &str| match local.get(key) {
        Some(status) => *status == Presence::View,
        None => catalog.view_relation(key).is_some(),
    };
    let view = item.action == ColumnAction::View || (item.rename.is_some() && is_view(&source));
    if view && !item.creates_table && item.rename.is_none() && !is_view(&source) {
        return;
    }
    if item.guarded_create_start.is_some() && is_view(&destination) {
        return;
    }
    if !item.creates_table {
        local.insert(source, Presence::Absent);
    }
    if item.creates_table || item.rename.is_some() {
        local.insert(
            destination,
            if view {
                Presence::View
            } else {
                Presence::Present
            },
        );
    }
}
