use super::super::super::views::default_qualified_name;
use super::{dependencies, natural, relation_owns_column, SchemaCatalog, SqlViewUseFact};
use no_mistakes_postgres_sql::statement_facts::{SqlBareViewRowRead, SqlQualifiedViewKey};

pub(super) fn key_proof(
    usage: &SqlViewUseFact,
    catalog: Option<&SchemaCatalog>,
    relation: &str,
    owns_id: Option<bool>,
) -> Option<bool> {
    if usage.proven_id && (!usage.correlated_bare_id || owns_id == Some(true)) {
        return Some(true);
    }
    let mut uncertain = usage.proven_id && owns_id.is_none();
    for read in &usage.column_keys {
        match owns_key_column(read, catalog, owns_id) {
            Some(true) => return Some(true),
            None => uncertain = true,
            Some(false) => {}
        }
    }
    for key in &usage.qualified_peer_keys {
        match qualified_peer_key(key, relation, catalog, owns_id) {
            Some(true) => return Some(true),
            None => uncertain = true,
            Some(false) => {}
        }
    }
    match natural::uses_id(usage, catalog, owns_id) {
        Some(false) if uncertain => None,
        proof => proof,
    }
}

fn qualified_peer_key(
    key: &SqlQualifiedViewKey,
    relation: &str,
    catalog: Option<&SchemaCatalog>,
    owns_id: Option<bool>,
) -> Option<bool> {
    let view = default_qualified_name(relation, catalog);
    for peer in &key.peer_relations {
        if default_qualified_name(peer, catalog) == view {
            return Some(false);
        }
    }
    if !dependencies::independent(&key.dependencies, catalog)? {
        return Some(false);
    }
    key.bare_id
        .as_ref()
        .map_or(Some(true), |read| owns_key_column(read, catalog, owns_id))
}

fn owns_key_column(
    read: &SqlBareViewRowRead,
    catalog: Option<&SchemaCatalog>,
    owns_id: Option<bool>,
) -> Option<bool> {
    let [scope] = read.scopes.as_slice() else {
        return None;
    };
    if owns_id == Some(false) || scope.known_peer_column {
        return Some(false);
    }
    let mut unknown = scope.opaque_peer;
    let peers = scope.peers.iter().map(|relation| {
        catalog.and_then(|catalog| relation_owns_column(catalog, relation, &read.name))
    });
    let aliased_peers = scope
        .aliased_peers
        .iter()
        .map(|peer| natural::aliased_peer_owns_column(peer, catalog, &read.name));
    for owned in peers.chain(aliased_peers) {
        match owned {
            Some(true) => return Some(false),
            Some(false) => {}
            None => unknown = true,
        }
    }
    if unknown {
        None
    } else {
        owns_id
    }
}

pub(super) fn id_alias_is_preserved(
    usage: &SqlViewUseFact,
    catalog: Option<&SchemaCatalog>,
    relation: &str,
) -> Option<bool> {
    catalog?.view_column_layout(relation).map(|layout| {
        layout.iter().enumerate().any(|(index, column)| {
            column == "id" && usage.column_aliases.get(index).unwrap_or(column) == "id"
        })
    })
}
