use super::super::super::views::catalog_name;
use super::{dependencies, relation_owns_column, SchemaCatalog, SqlViewUseFact};
use no_mistakes_postgres_sql::statement_facts::SqlAliasedViewPeer;

pub(super) fn uses_other_columns(
    usage: &SqlViewUseFact,
    catalog: Option<&SchemaCatalog>,
    relation: &str,
) -> Option<bool> {
    if usage.natural_join_peers.is_empty() {
        return Some(false);
    }
    let layout = catalog.and_then(|catalog| catalog.view_column_layout(relation));
    let mut uncertain = false;
    for group in &usage.natural_join_peers {
        let Some(layout) = layout.as_deref() else {
            uncertain |= group.opaque
                || !group.relations.is_empty()
                || !group.aliased_relations.is_empty()
                || group.known_columns.iter().any(|name| name != "id");
            continue;
        };
        for (index, name) in layout.iter().enumerate() {
            let name = usage.column_aliases.get(index).unwrap_or(name);
            if name == "id" {
                continue;
            }
            if group.known_columns.contains(name) {
                return Some(true);
            }
            uncertain |= group.opaque;
            for relation in &group.relations {
                match catalog.and_then(|catalog| relation_owns_column(catalog, relation, name)) {
                    Some(true) => return Some(true),
                    None => uncertain = true,
                    Some(false) => {}
                }
            }
            for peer in &group.aliased_relations {
                match aliased_peer_owns_column(peer, catalog, name) {
                    Some(true) => return Some(true),
                    None => uncertain = true,
                    Some(false) => {}
                }
            }
        }
    }
    (!uncertain).then_some(false)
}

pub(super) fn uses_id(
    usage: &SqlViewUseFact,
    catalog: Option<&SchemaCatalog>,
    owns_id: Option<bool>,
) -> Option<bool> {
    if owns_id == Some(false) {
        return Some(false);
    }
    let mut uncertain = false;
    for group in usage
        .natural_join_peers
        .iter()
        .filter(|group| group.constrains_id)
    {
        let independence = dependencies::independent(&group.dependencies, catalog);
        if independence == Some(false) {
            continue;
        }
        let mut shared = group.known_columns.iter().any(|column| column == "id");
        let mut unknown = group.opaque;
        for relation in &group.relations {
            match catalog.and_then(|catalog| relation_owns_column(catalog, relation, "id")) {
                Some(true) => shared = true,
                Some(false) => {}
                None => unknown = true,
            }
        }
        for peer in &group.aliased_relations {
            match aliased_peer_owns_column(peer, catalog, "id") {
                Some(true) => shared = true,
                None => unknown = true,
                Some(false) => {}
            }
        }
        if shared && owns_id == Some(true) && independence == Some(true) {
            return Some(true);
        }
        uncertain |= shared || unknown;
    }
    (!uncertain).then_some(false)
}

pub(super) fn aliased_peer_owns_column(
    peer: &SqlAliasedViewPeer,
    catalog: Option<&SchemaCatalog>,
    name: &str,
) -> Option<bool> {
    if peer.column_aliases.iter().any(|alias| alias == name) {
        return Some(true);
    }
    let catalog = catalog?;
    let relation = catalog_name(catalog, &peer.relation);
    let renamed = peer.column_aliases.len();
    if let Some(view) = catalog.view_column_layout(&relation) {
        return Some(view.iter().skip(renamed).any(|column| column == name));
    }
    let table = catalog.bounded_relation(&relation)?;
    if renamed >= table.columns.len() || !table.columns.iter().any(|column| column.name == name) {
        return Some(false);
    }
    if table
        .columns
        .iter()
        .any(|column| column.ordinal_position == 0)
    {
        return None;
    }
    Some(
        table
            .columns
            .iter()
            .skip(renamed)
            .any(|column| column.name == name),
    )
}
