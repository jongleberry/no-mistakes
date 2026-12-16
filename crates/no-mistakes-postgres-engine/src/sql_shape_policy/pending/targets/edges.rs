//! Bind both endpoints at the edge statement, before comparing spellings.
use super::{relation_part_key, relation_suffix_key, SchemaCatalog};
use crate::sql_shape_policy::binding;
use no_mistakes_postgres_sql::statement_facts::{PendingChange, SqlParentEdge, SqlParentLinks};
use std::collections::BTreeMap;

#[derive(Default)]
pub(super) struct Links {
    pub local: bool,
    pub edges: BTreeMap<String, bool>,
}

// A database qualifier can be removed only with catalog evidence.
// Decode identifier parts first so a quoted dot stays in its identifier.
fn local_key(catalog: &SchemaCatalog, name: &str) -> Option<String> {
    match no_mistakes_postgres_sql::decoded_parts(name).as_slice() {
        [database, schema, table] => (catalog.current_database()? == database)
            .then(|| format!("{}.{}", relation_part_key(schema), relation_part_key(table))),
        [_] | [_, _] => Some(name.to_owned()),
        _ => None,
    }
}

fn endpoint(
    catalog: &SchemaCatalog,
    name: &str,
    edge: &SqlParentEdge,
    defaults: &[String],
    history: &[PendingChange],
) -> Option<String> {
    if relation_suffix_key(name) != name {
        return local_key(catalog, name);
    }
    let path = match edge.path.as_deref()? {
        [] => defaults,
        path => path,
    };
    // A later DROP or recreation cannot change an existing inheritance edge.
    let owner = binding::candidate_owner(
        catalog,
        &edge.presence,
        path,
        name,
        history.get(..edge.history_len)?,
        defaults,
    )?;
    Some(format!("{}.{name}", relation_part_key(owner)))
}

// Replay every table rename between attachment and recursive ALTER. A
// namesake can move first without changing the original parent's spelling.
fn parent_at(
    catalog: &SchemaCatalog,
    edge: &SqlParentEdge,
    defaults: &[String],
    history: &[PendingChange],
) -> Option<String> {
    let name = edge.original_parent.as_deref().unwrap_or(&edge.parent);
    let mut bound = endpoint(catalog, name, edge, defaults, history)?;
    for (index, change) in history.iter().enumerate().skip(edge.history_len) {
        let Some(rename) = change.rename.as_ref().filter(|_| change.column.is_none()) else {
            continue;
        };
        let source = relation_suffix_key(&rename.source);
        if source != relation_suffix_key(&bound) {
            continue;
        }
        local_key(catalog, &rename.source)?;
        let owner = binding::binding_at(catalog, change, defaults, &history[..index])?;
        let schema = relation_part_key(owner);
        if bound == format!("{schema}.{source}") {
            bound = format!("{schema}.{}", relation_part_key(&change.table));
        }
    }
    Some(bound)
}

#[derive(Default)]
pub(super) struct Ancestry {
    pub known: BTreeMap<String, Links>,
    pub uncertain: BTreeMap<String, std::collections::BTreeSet<String>>,
}

pub(super) fn resolve(
    catalog: &SchemaCatalog,
    links: &BTreeMap<String, SqlParentLinks>,
    defaults: &[String],
    history: &[PendingChange],
) -> Ancestry {
    let mut result = Ancestry::default();
    let mut actions = Vec::new();
    for (child, links) in links {
        if links.local {
            // Bare CREATE used the implicit path. Its owner is independent
            // of every subsequent INHERIT or NO INHERIT lookup.
            let key = if relation_suffix_key(child) == child {
                defaults
                    .first()
                    .filter(|schema| catalog.has_schema_inventory(schema))
                    .map(|schema| format!("{}.{child}", relation_part_key(schema)))
            } else {
                Some(child.clone())
            };
            if let Some(key) = key {
                result.known.entry(key).or_default().local = true;
            }
        }
        actions.extend(links.edges.iter().map(|edge| (child, edge)));
    }
    // A bare child and a qualified child can denote the same relation.
    actions.sort_by_key(|(_, edge)| edge.sequence);
    for (child, edge) in actions {
        let (Some(child), Some(parent)) = (
            endpoint(catalog, child, edge, defaults, history),
            parent_at(catalog, edge, defaults, history),
        ) else {
            // A role-dependent path may have attached or detached a namesake.
            // A suffix can weaken proof, never establish a link.
            result
                .uncertain
                .entry(relation_suffix_key(child).to_owned())
                .or_default()
                .insert(relation_suffix_key(&edge.parent).to_owned());
            continue;
        };
        let resolved = result.known.entry(child).or_default();
        resolved.edges.insert(parent, edge.attached);
    }
    result
}
