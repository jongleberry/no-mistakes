use super::{SchemaCatalog, SqlViewUseFact};
use super::super::views::{catalog_name, default_qualified_name};
use no_mistakes_postgres_sql::idents::relation_suffix_key;
use std::borrow::Cow;
mod key;
mod natural;
use key::{id_alias_is_preserved, key_proof};

pub(super) enum Verdict {
    Clear,
    Invalid,
    Uncertain(Uncertainty),
}

pub(super) enum Uncertainty {
    Kind,
    Columns,
}

impl Uncertainty {
    pub(super) fn description(&self) -> &'static str {
        match self {
            Self::Kind => "Cannot classify the view as plain or materialized",
            Self::Columns => {
                "Cannot verify unqualified column ownership or ID aliases for the view"
            }
        }
    }

    pub(super) fn error(&self, relation: &str) -> String {
        match self {
            Self::Kind => format!("cannot classify `{relation}` as plain or materialized; add it to the schema catalog or the explicit views lists"),
            Self::Columns => format!("cannot verify unqualified column ownership or ID aliases for `{relation}`; qualify the column references or provide the view definition in the schema catalog"),
        }
    }
}

use no_mistakes_postgres_sql::statement_facts::SqlBareViewRowRead;

pub(super) fn plain_view(usage: &SqlViewUseFact, catalog: Option<&SchemaCatalog>) -> Verdict {
    if !usage.whole_row_on_id {
        return Verdict::Invalid;
    }
    let relation = catalog.map_or_else(|| Cow::Borrowed(usage.relation.as_str()), |catalog| catalog_name(catalog, &usage.relation));
    let mut uncertain = usage.unresolved_column_ownership;
    let owns_column = |name: &str| {
        if usage.column_aliases.is_empty() {
            catalog?
                .view_column_names(&relation)
                .map(|columns| columns.contains(name))
        } else {
            catalog?.view_column_layout(&relation).map(|columns| {
                columns.iter().enumerate().any(|(index, column)| {
                    usage.column_aliases.get(index).unwrap_or(column) == name
                })
            })
        }
    };
    let identity = if usage.column_aliases.is_empty() {
        Some(true)
    } else {
        id_alias_is_preserved(usage, catalog, &relation)
    };
    let key = identity.and_then(|preserved| {
        if !preserved {
            return Some(false);
        }
        key_proof(usage, catalog, &relation, owns_column("id"))
    });
    match key {
        Some(false) => return Verdict::Invalid,
        None => uncertain = true,
        Some(true) => {}
    }
    match extra_reads(usage, catalog, &relation, owns_column) {
        Verdict::Invalid => return Verdict::Invalid,
        Verdict::Uncertain(_) => uncertain = true,
        Verdict::Clear => {}
    }
    let mut embedded = usage.qualified_embedding;
    let mut maybe_embedded = false;
    for argument in &usage.row_arguments {
        let own_column = owns_column(&argument.name);
        match bare_owner(argument, own_column, catalog) {
            Some(RowOwner::ViewColumn) => return Verdict::Invalid,
            Some(RowOwner::ViewRow) => embedded = true,
            Some(RowOwner::PeerColumn) => {}
            None => {
                maybe_embedded = true;
                uncertain |= own_column != Some(false);
            }
        }
    }
    if !embedded && !maybe_embedded {
        Verdict::Invalid
    } else if uncertain || !embedded {
        Verdict::Uncertain(Uncertainty::Columns)
    } else {
        Verdict::Clear
    }
}

fn extra_reads(
    usage: &SqlViewUseFact,
    catalog: Option<&SchemaCatalog>,
    relation: &str,
    owns_column: impl Fn(&str) -> Option<bool>,
) -> Verdict {
    let mut uncertain = false;
    if usage.schema_qualified_reads.iter().any(|read| {
        let bare = relation_suffix_key(&read.relation);
        (default_qualified_name(bare, catalog) == read.relation) == read.matches_default_schema
    }) {
        return Verdict::Invalid;
    }
    for name in &usage.unqualified_columns {
        match owns_column(name) {
            Some(true) => return Verdict::Invalid,
            None => uncertain = true,
            Some(false) => {}
        }
    }
    for read in &usage.correlated_columns {
        let owned = owns_column(&read.name);
        if owned == Some(false) {
            continue;
        }
        match bare_owner(read, owned, catalog) {
            Some(RowOwner::ViewColumn) => return Verdict::Invalid,
            None => uncertain = true,
            _ => {}
        }
    }
    match natural::uses_other_columns(usage, catalog, relation) {
        Some(true) => return Verdict::Invalid,
        None => uncertain = true,
        Some(false) => {}
    }
    for read in &usage.bare_row_reads {
        match bare_owner(read, owns_column(&read.name), catalog) {
            Some(RowOwner::ViewColumn | RowOwner::ViewRow) => return Verdict::Invalid,
            None => uncertain = true,
            Some(RowOwner::PeerColumn) => {}
        }
    }
    if uncertain {
        Verdict::Uncertain(Uncertainty::Columns)
    } else {
        Verdict::Clear
    }
}

enum RowOwner {
    ViewColumn,
    ViewRow,
    PeerColumn,
}

fn bare_owner(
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
        let peers = scope.peers.iter().map(|peer| catalog.and_then(|catalog| relation_owns_column(catalog, peer, &read.name)));
        let aliased_peers = scope.aliased_peers.iter().map(|peer| natural::aliased_peer_owns_column(peer, catalog, &read.name));
        for owned in peers.chain(aliased_peers) {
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

fn relation_owns_column(catalog: &SchemaCatalog, relation: &str, name: &str) -> Option<bool> {
    let relation = catalog_name(catalog, relation);
    catalog
        .bounded_relation(&relation)
        .map(|table| table.columns.iter().any(|column| column.name == name))
        .or_else(|| {
            catalog
                .view_column_names(&relation)
                .map(|columns| columns.contains(name))
        })
}
