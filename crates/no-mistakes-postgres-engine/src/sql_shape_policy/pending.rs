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
        .filter(|change| change.column.as_deref().is_none_or(|name| name == column))
        .find_map(|change| {
            let owner = binding(catalog, change, defaults);
            if !matches_relation(catalog, &table.name, change, owner)
                && !change
                    .recursive
                    .as_ref()
                    .is_some_and(|links| pending_ancestor(catalog, table, change, links, owner))
            {
                return None;
            }
            Some(match (owner, change.boolean) {
                (Some(_), Some(boolean)) => ColumnType::Known(boolean),
                (None, Some(true)) => ColumnType::PossibleBoolean,
                _ => ColumnType::Unknown,
            })
        })
}

fn matches_relation(
    catalog: &SchemaCatalog,
    name: &str,
    change: &PendingChange,
    owner: Option<&str>,
) -> bool {
    let parts = no_mistakes_postgres_sql::decoded_parts(name);
    let schema = parts
        .iter()
        .rev()
        .nth(1)
        .map(String::as_str)
        .or(catalog.declared_schema());
    parts.last() == Some(&change.table) && owner.zip(schema).is_none_or(|(a, b)| a == b)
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
    owner: Option<&str>,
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
            if matches_relation(catalog, name, change, owner) {
                return true;
            }
            if let Some(parent) = catalog.bounded_relation(name) {
                work.push(parent);
            }
        }
    }
    false
}

/// Resolve against the inventories at ALTER, even if the read uses another path.
fn binding<'a>(
    catalog: &SchemaCatalog,
    change: &'a PendingChange,
    defaults: &'a [String],
) -> Option<&'a str> {
    use no_mistakes_postgres_sql::{
        statement_facts::SqlRelationPresence as Presence, SearchPathResolution,
    };
    if let Some(owner) = &change.schema {
        return Some(owner);
    }
    let path = match change.path.as_deref()? {
        [] => defaults,
        path => path,
    };
    let name = relation_part_key(&change.table);
    for schema in path {
        let key = format!("{}.{name}", relation_part_key(schema));
        match change.presence.get(&key) {
            Some(Presence::Absent) => continue,
            Some(Presence::Present) => {}
            Some(_) => return None,
            None if catalog.bounded_relation(&key).is_some() => {}
            None => match catalog.resolve_before_temp(std::slice::from_ref(schema), &name) {
                SearchPathResolution::Temporary => continue,
                SearchPathResolution::Unknown => return None,
                SearchPathResolution::Physical(_) => {}
            },
        }
        return Some(schema);
    }
    None
}
