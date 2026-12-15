use super::{relation_part_key, relation_suffix_key, CatalogTable, PendingDdl, SchemaCatalog};
use no_mistakes_postgres_sql::statement_facts::{PendingChange, SqlParentLinks};
use std::collections::{BTreeMap, BTreeSet};

pub(super) enum ColumnType {
    Known(bool),
    PossibleBoolean,
    Unknown,
}

pub(super) fn last_change(
    catalog: &SchemaCatalog,
    table: &CatalogTable,
    column: &str,
    pending: &PendingDdl,
    defaults: &[String],
) -> Option<ColumnType> {
    pending
        .changes
        .iter()
        .rev()
        .filter(|change| {
            change.column.as_deref().is_none_or(|name| name == column)
                && (matches_relation(catalog, &table.name, change)
                    || change
                        .recursive
                        .as_ref()
                        .is_some_and(|links| pending_ancestor(catalog, table, change, links)))
        })
        .find_map(|change| match binding(catalog, change, defaults) {
            Binding::Other => None,
            Binding::Unknown if change.boolean == Some(true) => Some(ColumnType::PossibleBoolean),
            Binding::Unknown => Some(ColumnType::Unknown),
            Binding::Selected => Some(
                change
                    .boolean
                    .map_or(ColumnType::Unknown, ColumnType::Known),
            ),
        })
}

fn matches_relation(catalog: &SchemaCatalog, name: &str, change: &PendingChange) -> bool {
    let parts = no_mistakes_postgres_sql::decoded_parts(name);
    let schema = parts
        .iter()
        .rev()
        .nth(1)
        .map(String::as_str)
        .or(catalog.declared_schema());
    parts.last() == Some(&change.table)
        && change
            .schema
            .as_deref()
            .zip(schema)
            .is_none_or(|(a, b)| a == b)
}

fn qualified(catalog: &SchemaCatalog, name: &str) -> String {
    if let Some(schema) = catalog
        .declared_schema()
        .filter(|_| relation_suffix_key(name) == name)
    {
        format!("{}.{name}", relation_part_key(schema))
    } else {
        name.to_owned()
    }
}

/// Merge catalog ancestry only for children without a local CREATE.
/// A detached edge masks just that parent, including in diamond inheritance.
fn pending_ancestor(
    catalog: &SchemaCatalog,
    table: &CatalogTable,
    change: &PendingChange,
    links: &BTreeMap<String, SqlParentLinks>,
) -> bool {
    let mut work = vec![table];
    let mut visited = BTreeSet::new();
    while let Some(child) = work.pop() {
        let local = links
            .get(&qualified(catalog, &child.name))
            .or_else(|| links.get(&child.name));
        let existing = child
            .partition_of
            .iter()
            .chain(&child.inherited_from)
            .filter(|name| {
                local.is_none_or(|links| {
                    !links.local
                        && !links.edges.contains_key(*name)
                        && !links.edges.contains_key(&qualified(catalog, name))
                })
            });
        let attached = local
            .into_iter()
            .flat_map(|links| &links.edges)
            .filter_map(|(parent, attached)| attached.then_some(parent));
        for name in existing.chain(attached) {
            if !visited.insert(name) {
                continue;
            }
            if matches_relation(catalog, name, change) {
                return true;
            }
            if let Some(parent) = catalog.bounded_relation(name) {
                work.push(parent);
            }
        }
    }
    false
}

enum Binding {
    Selected,
    Other,
    Unknown,
}

/// Resolve against the inventories at ALTER, even if the read uses another path.
fn binding(catalog: &SchemaCatalog, change: &PendingChange, defaults: &[String]) -> Binding {
    use no_mistakes_postgres_sql::{
        statement_facts::SqlRelationPresence as Presence, SearchPathResolution,
    };
    if change.schema.is_some() {
        return Binding::Selected;
    }
    let path = if change.path.is_empty() {
        defaults
    } else {
        &change.path
    };
    let name = relation_part_key(&change.table);
    for schema in path {
        let key = format!("{}.{name}", relation_part_key(schema));
        match change.presence.get(&key) {
            Some(Presence::Absent) => continue,
            Some(Presence::Present) => {}
            Some(_) => return Binding::Unknown,
            None if catalog.bounded_relation(&key).is_some() => {}
            None => match catalog.resolve_before_temp(std::slice::from_ref(schema), &name) {
                SearchPathResolution::Temporary => continue,
                SearchPathResolution::Unknown => return Binding::Unknown,
                SearchPathResolution::Physical(_) => {}
            },
        }
        return if catalog.declared_schema() == Some(schema.as_str()) {
            Binding::Selected
        } else {
            Binding::Other
        };
    }
    Binding::Unknown
}
