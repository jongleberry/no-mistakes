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
    // A catalog-only source can precede every locally tracked candidate.
    // A proven bare rename fills only the schema that owned its source.
    let renamed = pending
        .changes
        .iter()
        .rev()
        .find(|change| {
            change.column.is_none()
                && change.schema.is_none()
                && relation_part_key(&change.table) == table
        })
        .filter(|change| change.rename.is_some())
        .and_then(|change| super::binding::binding(catalog, change, path));
    for schema in path {
        let name = format!("{}.{table}", relation_part_key(schema));
        if pending.presence.get(&name) == Some(&Presence::Absent) {
            continue;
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
        if renamed == Some(schema.as_str()) {
            return Some(shadow(name));
        }
        match pending.presence.get(&name) {
            Some(Presence::RenameCandidate) if renamed.is_some() => continue,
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
        return path
            .iter()
            .filter(|schema| renamed.is_none_or(|owner| owner == schema.as_str()))
            .find_map(|schema| {
                let name = format!("{}.{table}", relation_part_key(schema));
                (pending.presence.get(&name) == Some(&Presence::RenameCandidate))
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
