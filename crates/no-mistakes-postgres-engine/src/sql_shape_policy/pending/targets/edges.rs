//! Bind both endpoints at the edge statement, before comparing spellings.
use super::{relation_part_key, relation_suffix_key, SchemaCatalog};
use crate::sql_shape_policy::binding;
use no_mistakes_postgres_sql::statement_facts::{
    ColumnAction, PendingChange, SqlParentEdge, SqlParentLinks,
};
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
    history: &[PendingChange],
) -> Option<String> {
    if relation_suffix_key(name) != name {
        return Some(name.to_owned());
    }
    let path = match edge.path.as_deref()? {
        [] => defaults,
        path => path,
    };
    // A later DROP or recreation cannot change an existing inheritance edge.
    let history = history.get(..edge.history_len)?;
    // A bare rename also leaves a marker. On its own it cannot displace
    // an earlier live catalog relation, even if a later CREATE is ambiguous.
    let dropped = history.iter().any(|change| {
        change.schema.is_none()
            && change.action == ColumnAction::TableDrop
            && relation_part_key(&change.table) == name
    });
    let owner = if dropped {
        let local = binding::replay(catalog, history, defaults);
        binding::lookup(catalog, &edge.presence, path, name, &local).ok()??
    } else {
        binding::candidate_owner(catalog, &edge.presence, path, name, history, defaults)?
    };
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
    history: &[PendingChange],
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
            endpoint(catalog, child, edge, defaults, history),
            endpoint(catalog, &edge.parent, edge, defaults, history),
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
