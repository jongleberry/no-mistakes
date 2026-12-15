use super::{natural, relation_owns_column, SchemaCatalog};
use no_mistakes_postgres_sql::statement_facts::{SqlBareViewRowRead, SqlUsingViewRowRead};

pub(super) enum RowOwner {
    ViewColumn,
    ViewRow,
    PeerColumn,
}

pub(super) fn reads_using_row(
    read: &SqlUsingViewRowRead,
    owns_column: &impl Fn(&str) -> Option<bool>,
    catalog: Option<&SchemaCatalog>,
) -> Option<bool> {
    match bare_owner(&read.binding, owns_column(&read.binding.name), catalog)? {
        RowOwner::ViewColumn => Some(true),
        RowOwner::PeerColumn => Some(false),
        RowOwner::ViewRow => supplies_using_column(read.column.as_ref(), owns_column, catalog),
    }
}

pub(super) fn supplies_using_column(
    column: Option<&SqlBareViewRowRead>,
    owns_column: &impl Fn(&str) -> Option<bool>,
    catalog: Option<&SchemaCatalog>,
) -> Option<bool> {
    column.map_or(Some(true), |column| {
        bare_owner(column, owns_column(&column.name), catalog)
            .map(|owner| matches!(owner, RowOwner::ViewColumn))
    })
}

pub(super) fn bare_owner(
    read: &SqlBareViewRowRead,
    own_column: Option<bool>,
    catalog: Option<&SchemaCatalog>,
) -> Option<RowOwner> {
    let mut unknown = false;
    for scope in &read.scopes {
        if scope.view_input && own_column == Some(true) {
            return (!unknown).then_some(RowOwner::ViewColumn);
        }
        let unknown_view = scope.view_input && own_column.is_none();
        let mut peer_owns_column = scope.known_peer_column;
        let mut opaque_peer = scope.opaque_peer;
        let peers = scope.peers.iter().map(|peer| {
            catalog.and_then(|catalog| relation_owns_column(catalog, peer, &read.name))
        });
        let aliased_peers = scope
            .aliased_peers
            .iter()
            .map(|peer| natural::aliased_peer_owns_column(peer, catalog, &read.name));
        let system_columns = scope.system_column_peers.iter().map(|peer| {
            catalog.map(|catalog| {
                let peer = super::catalog_name(catalog, peer);
                catalog.bounded_relation(&peer).is_some()
                    || catalog
                        .bounded_view_relation(&peer)
                        .is_some_and(|view| view.materialized)
            })
        });
        for owned in peers.chain(aliased_peers).chain(system_columns) {
            match owned {
                Some(true) => peer_owns_column = true,
                Some(false) => {}
                None => opaque_peer = true,
            }
        }
        if peer_owns_column {
            return (!unknown).then_some(RowOwner::PeerColumn);
        }
        unknown |= unknown_view || opaque_peer;
    }
    (!unknown).then_some(RowOwner::ViewRow)
}
