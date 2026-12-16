use super::{
    relation_part_key, CatalogTable, PendingDdl, SchemaCatalog, SearchPathResolution, BOOLEAN,
    UNCERTAIN,
};
use no_mistakes_postgres_sql::statement_facts::SqlRelationPresence as Presence;

use std::borrow::Cow;

pub(super) fn default_input<'a>(
    catalog: &'a SchemaCatalog,
    table: &str,
    path: &[String],
    pending: &PendingDdl,
) -> Option<(Cow<'a, CatalogTable>, &'static str)> {
    // Bare drops and chained guards need the inventory that was unavailable
    // when parsing. Only a resolved mutation can supersede the overlay.
    let resolved = std::cell::OnceCell::new();
    for schema in path {
        let name = format!("{}.{table}", relation_part_key(schema));
        let bare_drop = pending.presence.get(table) == Some(&Presence::Absent);
        let guarded = matches!(pending.presence.get(&name), Some(Presence::IfPresent(_)));
        let local = (bare_drop || guarded)
            .then(|| {
                resolved.get_or_init(|| super::binding::replay(catalog, &pending.changes, path))
            })
            .and_then(|map| map.get(&name));
        if pending.presence.get(&name) == Some(&Presence::Absent)
            || (local == Some(&Presence::Absent)
                && matches!(
                    pending.presence.get(&name),
                    None | Some(Presence::RenameCandidate)
                ))
        {
            // A view can fill a vacancy, but an attempted CREATE cannot evict
            // a table. Consult only surviving permanent views, then settle
            // unqualified drops on their own statement-time paths.
            match replacement_view(catalog, pending, path, &name) {
                Some(true) => return None,
                Some(false) => continue,
                None => break,
            }
        }
        if let Some(input) = catalog.bounded_relation(&name) {
            return Some((Cow::Borrowed(input), BOOLEAN));
        }
        // A declaration or rename can predate the final view. A guarded
        // creation alone only proves that the name was occupied.
        if catalog.view_relation(&name).is_some()
            && pending.presence.get(&name) != Some(&Presence::Present)
        {
            return None;
        }
        // A guard cannot remove an existing shadow. Check the destination
        // before considering whether the guarded statement could create it.
        let inventory = catalog.resolve_before_temp(std::slice::from_ref(schema), table);
        if catalog.has_exact_relation(&name)
            || matches!(inventory, SearchPathResolution::Physical(_))
        {
            return Some(shadow(name));
        }
        let renamed = rename_at(catalog, pending, path, table, schema, &name);
        if renamed == Some(true) || local == Some(&Presence::Present) {
            return Some(shadow(name));
        }
        match pending.presence.get(&name) {
            Some(Presence::RenameCandidate) if renamed == Some(false) => continue,
            Some(Presence::Present | Presence::Occupied) => return Some(shadow(name)),
            Some(Presence::Possible | Presence::RenameCandidate) => break,
            Some(Presence::IfPresent(source)) => {
                match catalog.resolve_before_temp(std::slice::from_ref(schema), source) {
                    SearchPathResolution::Physical(_) => return Some(shadow(name)),
                    SearchPathResolution::Unknown => break,
                    SearchPathResolution::Temporary => {}
                }
            }
            _ if matches!(inventory, SearchPathResolution::Unknown) => break,
            _ => {}
        }
    }
    let Some(fallback) = catalog.bounded_relation(table) else {
        // A non-unique bare catalog key cannot disprove a local replacement.
        // Retain its identity for the statement-time type walk.
        return path.iter().find_map(|schema| {
            let name = format!("{}.{table}", relation_part_key(schema));
            (pending.presence.get(&name) == Some(&Presence::RenameCandidate)
                && rename_at(catalog, pending, path, table, schema, &name) != Some(false))
            .then(|| (shadow(name).0, UNCERTAIN))
        });
    };
    if catalog.declared_schema().is_some_and(|owner| {
        pending
            .presence
            .get(&format!("{}.{table}", relation_part_key(owner)))
            == Some(&Presence::Absent)
    }) {
        return None;
    }
    Some((Cow::Borrowed(fallback), UNCERTAIN))
}

// Keep the selected identity for pending ALTER and CREATE evidence. Borrowing
// a later namesake here would also borrow its columns and inheritance edges.
fn shadow(name: String) -> (Cow<'static, CatalogTable>, &'static str) {
    let table = CatalogTable {
        name,
        relation_kind: crate::RelationKind::Table,
        partition_of: None,
        omitted_partition_leaves: None,
        inherited_from: Vec::new(),
        comment: None,
        columns: Vec::new(),
        primary_key: None,
        foreign_keys: Vec::new(),
        check_constraints: Vec::new(),
        unique_constraints: Vec::new(),
        indexes: Vec::new(),
        triggers: Vec::new(),
        partition_key: None,
    };
    (Cow::Owned(table), BOOLEAN)
}

// Resolve each destination independently. A later rename to a namesake
// under SET LOCAL cannot invalidate an earlier rename on the default path.
fn rename_at(
    catalog: &SchemaCatalog,
    pending: &PendingDdl,
    path: &[String],
    table: &str,
    schema: &str,
    name: &str,
) -> Option<bool> {
    for (index, change) in pending
        .changes
        .iter()
        .enumerate()
        .rev()
        .filter(|(_, change)| {
            change.column.is_none()
                && change.schema.is_none()
                && relation_part_key(&change.table) == table
        })
    {
        if change.rename.is_none() {
            break;
        }
        match super::binding::binding_at(catalog, change, path, &pending.changes[..index]) {
            Some(owner) if owner == schema => return Some(true),
            Some(_) if change.presence.get(name) == Some(&Presence::Absent) => return Some(false),
            None if change.presence.contains_key(name) => return None,
            _ => {}
        }
    }
    None
}

pub(super) fn replacement_view(
    catalog: &SchemaCatalog,
    pending: &PendingDdl,
    path: &[String],
    name: &str,
) -> Option<bool> {
    let parts = no_mistakes_postgres_sql::decoded_parts(name);
    if !pending.views.contains(&parts) && !pending.views.contains(&parts[1..]) {
        return Some(false);
    }
    let local = super::binding::resolve(catalog, &pending.changes, path, true);
    match local.get(name) {
        None => Some(pending.views.contains(&parts)),
        Some(Presence::Possible) => None,
        Some(Presence::Absent) => Some(false),
        _ => Some(true),
    }
}
