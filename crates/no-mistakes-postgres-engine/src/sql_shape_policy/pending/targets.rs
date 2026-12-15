use super::{relation_part_key, relation_suffix_key, CatalogTable, SchemaCatalog};
use no_mistakes_postgres_sql::statement_facts::{ColumnAction, PendingChange, SqlParentLinks};
use std::collections::{BTreeMap, BTreeSet};

fn matches_relation(
    catalog: &SchemaCatalog,
    name: &str,
    change: &PendingChange,
    owner: Option<&str>,
) -> Option<bool> {
    let parts = no_mistakes_postgres_sql::decoded_parts(name);
    let schema = parts
        .iter()
        .rev()
        .nth(1)
        .map(String::as_str)
        .or(catalog.declared_schema());
    if parts.last() != Some(&change.table) {
        return None;
    }
    match owner.zip(schema) {
        Some((a, b)) => (a == b).then_some(true),
        None => Some(false),
    }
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
    use_catalog_edges: bool,
) -> Option<bool> {
    let mut matched = None;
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
                use_catalog_edges
                    && local.is_none_or(|links| {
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
            if let Some(definite) = matches_relation(catalog, name, change, owner) {
                if definite {
                    return Some(true);
                }
                matched = Some(false);
            }
            if let Some(parent) = catalog.bounded_relation(name) {
                work.push(parent);
            }
        }
    }
    matched
}

pub(super) fn target(
    catalog: &SchemaCatalog,
    table: &CatalogTable,
    name: &str,
    change: &PendingChange,
    owner: Option<&str>,
    implicit: bool,
    use_catalog_edges: bool,
) -> Option<bool> {
    // Two bare references on the unchanged implicit path bind alike.
    // A role-dependent SET cannot provide this proof.
    let same_path =
        implicit && change.schema.is_none() && change.path.as_ref().is_some_and(Vec::is_empty);
    matches_relation(catalog, name, change, owner)
        .map(|known| known || same_path)
        .or_else(|| {
            let ancestor = pending_ancestor(
                catalog,
                table,
                change,
                change.recursive.as_ref()?,
                owner,
                use_catalog_edges,
            )?;
            // Local and multiply inherited columns can survive a parent DROP.
            Some(ancestor && change.action != ColumnAction::Drop)
        })
}
