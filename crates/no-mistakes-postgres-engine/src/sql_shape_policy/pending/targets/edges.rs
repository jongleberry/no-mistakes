//! Bind both endpoints at the edge statement, before comparing spellings.
use super::{relation_part_key, relation_suffix_key, SchemaCatalog};
use crate::sql_shape_policy::binding;
use no_mistakes_postgres_sql::statement_facts::{SqlParentEdge, SqlParentLinks};
use std::collections::BTreeMap;

#[derive(Default)]
pub(super) struct Links {
    pub local: bool,
    pub edges: BTreeMap<String, bool>,
}

fn endpoint(
    catalog: &SchemaCatalog,
    name: &str,
    edge: &SqlParentEdge,
    defaults: &[String],
) -> Option<String> {
    if relation_suffix_key(name) != name {
        return Some(name.to_owned());
    }
    let path = match edge.path.as_deref()? {
        [] => defaults,
        path => path,
    };
    let owner = binding::lookup(catalog, &edge.presence, path, name, &BTreeMap::new()).ok()??;
    Some(format!("{}.{name}", relation_part_key(owner)))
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
) -> Ancestry {
    let mut result = Ancestry::default();
    let mut actions = Vec::new();
    for (child, links) in links {
        if links.local {
            result.known.entry(child.clone()).or_default().local = true;
        }
        actions.extend(links.edges.iter().map(|edge| (child, edge)));
    }
    // A bare child and a qualified child can denote the same relation.
    actions.sort_by_key(|(_, edge)| edge.sequence);
    for (child, edge) in actions {
        let (Some(child), Some(parent)) = (
            endpoint(catalog, child, edge, defaults),
            endpoint(catalog, &edge.parent, edge, defaults),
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
        result
            .known
            .entry(child)
            .or_default()
            .edges
            .insert(parent, edge.attached);
    }
    result
}
