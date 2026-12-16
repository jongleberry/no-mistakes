use super::{relation_part_key, relation_suffix_key, CatalogTable, SchemaCatalog};
use no_mistakes_postgres_sql::statement_facts::{ColumnAction, PendingChange};
use std::collections::BTreeSet;
mod edges;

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
    defaults: &[String],
    owner: Option<&str>,
    trust_catalog_edges: bool,
    history: &[PendingChange],
) -> Option<bool> {
    let links = edges::resolve(catalog, change.recursive.as_ref()?, defaults, history);
    let mut matched = None;
    let mut work = vec![(table, true)];
    let mut visited = BTreeSet::new();
    while let Some((child, proven)) = work.pop() {
        let uncertain = links.uncertain.get(relation_suffix_key(&child.name));
        let local = links
            .known
            .get(&qualified(catalog, &child.name))
            .or_else(|| links.known.get(&child.name));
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
        // A final-only edge can support a possible conversion but cannot
        // disprove a finding. Local edges reflect the ALTER snapshot.
        let existing = existing.map(|name| (name, proven && trust_catalog_edges));
        let attached = attached.map(|name| (name, proven));
        if uncertain.is_some_and(|parents| parents.contains(&relation_part_key(&change.table))) {
            matched = Some(false);
        }
        for (name, certain) in existing.chain(attached) {
            let certain = certain
                && !uncertain.is_some_and(|parents| parents.contains(relation_suffix_key(name)));
            if !visited.insert((name, certain)) {
                continue;
            }
            if let Some(definite) = matches_relation(catalog, name, change, owner) {
                if definite && certain {
                    return Some(true);
                }
                matched = Some(false);
            }
            if let Some(parent) = catalog.bounded_relation(name) {
                work.push((parent, certain));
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
    (defaults, implicit, history): (&[String], bool, &[PendingChange]),
    use_catalog_edges: bool,
) -> Option<bool> {
    // Two bare references on the unchanged implicit path bind alike.
    // A role-dependent SET cannot provide this proof.
    let same_path = implicit
        && !change.implicit_temp_target
        && change.schema.is_none()
        && change.path.as_ref().is_some_and(Vec::is_empty);
    matches_relation(catalog, name, change, owner)
        .map(|known| known || same_path)
        .or_else(|| {
            let ancestor = pending_ancestor(
                catalog,
                table,
                change,
                defaults,
                owner,
                use_catalog_edges,
                history,
            )?;
            // Local and multiply inherited columns can survive a parent DROP.
            Some(ancestor && change.action != ColumnAction::Drop)
        })
}

/// A missing path is unresolved. An explicit path overrides the defaults.
pub(super) fn replacement(
    catalog: &SchemaCatalog,
    name: &str,
    change: &PendingChange,
    defaults: &[String],
) -> Option<(String, bool)> {
    use no_mistakes_postgres_sql::statement_facts::SqlRelationPresence;
    let key = qualified(catalog, name);
    if change.presence.get(&key) != Some(&SqlRelationPresence::Absent) {
        return None;
    }
    let schema = no_mistakes_postgres_sql::decoded_parts(&key)
        .into_iter()
        .rev()
        .nth(1)?;
    let allowed = on_path(change, defaults, &schema);
    Some((schema, allowed))
}

pub(super) fn on_path(change: &PendingChange, defaults: &[String], schema: &str) -> bool {
    let path = match change.path.as_deref() {
        Some([]) => defaults,
        Some(path) => path,
        None => return true,
    };
    path.is_empty() || path.iter().any(|entry| entry == schema)
}

pub(super) fn reset_source(pending: &super::PendingDdl, position: usize, name: &str) -> bool {
    pending.temporary_resets.contains(&position) && name.starts_with("pg_temp.")
}

pub(super) fn read_identity<'a>(
    table: &'a CatalogTable,
    read_name: &'a str,
) -> (bool, std::borrow::Cow<'a, str>) {
    // A schema-less catalog can return a bare key for a qualified read.
    let bare = relation_suffix_key(read_name) == read_name;
    let name = if bare { table.name.as_str() } else { read_name };
    (bare, std::borrow::Cow::Borrowed(name))
}
