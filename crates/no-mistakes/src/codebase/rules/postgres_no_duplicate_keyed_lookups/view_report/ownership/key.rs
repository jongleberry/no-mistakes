use super::{natural, relation_owns_column, SchemaCatalog, SqlViewUseFact};
use no_mistakes_postgres_sql::statement_facts::{SqlBareViewRowRead, SqlQualifiedViewKey};

pub(super) fn key_proof(
    usage: &SqlViewUseFact,
    catalog: Option<&SchemaCatalog>,
    relation: &str,
    owns_id: Option<bool>,
) -> Option<bool> {
    if usage.proven_id {
        return if usage.correlated_bare_id { owns_id } else { Some(true) };
    }
    let mut uncertain = false;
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
    let catalog = catalog?;
    let view = catalog.view_relation(relation)?;
    for peer in &key.peer_relations {
        if let Some(relation) = catalog.view_relation(peer) {
            if std::ptr::eq(view, relation) {
                return Some(false);
            }
        } else {
            catalog.bounded_relation(peer)?;
        }
    }
    key.bare_id.as_ref().map_or(Some(true), |read| {
        owns_key_column(read, Some(catalog), owns_id)
    })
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
    for relation in &scope.peers {
        match catalog.and_then(|catalog| relation_owns_column(catalog, relation, &read.name)) {
            Some(true) => return Some(false),
            Some(false) => {}
            None => unknown = true,
        }
    }
    if unknown { None } else { owns_id }
}

pub(super) fn id_alias_is_preserved(usage: &SqlViewUseFact, catalog: Option<&SchemaCatalog>, relation: &str) -> Option<bool> {
    catalog?.view_column_layout(relation).map(|layout| {
        layout.iter().enumerate().any(|(index, column)| {
            column == "id" && usage.column_aliases.get(index).unwrap_or(column) == "id"
        })
    })
}
