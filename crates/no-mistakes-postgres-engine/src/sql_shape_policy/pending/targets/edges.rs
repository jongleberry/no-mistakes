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

fn endpoint(
    catalog: &SchemaCatalog,
    name: &str,
    original: Option<&str>,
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
    let owner = binding::candidate_owner(
        catalog,
        &edge.presence,
        path,
        original.unwrap_or(name),
        history.get(..edge.history_len)?,
        defaults,
    )?;
    let mut bound = original.unwrap_or(name).to_owned();
    // A spelling may have moved on another schema's path. Only follow
    // the paired destination when its source is this exact parent.
    if original.is_some() {
        for end in &edge.parent_renames {
            let (change, prior) = history.get(..*end)?.split_last()?;
            let rename = change.rename.as_ref()?;
            if rename.source == bound
                && binding::binding_at(catalog, change, defaults, prior)? == owner
            {
                bound = relation_part_key(&change.table);
            }
        }
    }
    Some(format!("{}.{bound}", relation_part_key(owner)))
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
            endpoint(catalog, child, None, edge, defaults, history),
            endpoint(
                catalog,
                &edge.parent,
                edge.original_parent.as_deref(),
                edge,
                defaults,
                history,
            ),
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
