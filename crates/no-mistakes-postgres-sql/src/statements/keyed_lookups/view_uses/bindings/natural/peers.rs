use super::Bindings;
use crate::idents::ident_key;
use crate::statement_facts::{SqlAliasedViewPeer, SqlNaturalJoinPeers, SqlViewKeyDependencies};
use crate::statements::keyed_lookups::query::outputs::wildcard_owners::local_relation_key;
use crate::statements::keyed_lookups::table::{derived_columns, factor_alias};
use sqlparser::ast::{JoinOperator, Spanned, TableFactor};

mod key_type;

#[derive(Default)]
pub(in super::super) struct JoinColumns {
    pub(in super::super) peers: SqlNaturalJoinPeers,
    pub(in super::super) relation_sites: Vec<(usize, usize)>,
    pub(in super::super) aliased_sites: Vec<(usize, usize)>,
    pub(in super::super) exact_numeric_id: bool,
}

impl JoinColumns {
    pub(in super::super) fn preserves_peer_id_equality(&self, natural: bool) -> bool {
        self.exact_numeric_id
            || (natural
                && !self.peers.opaque
                && self.peers.relations.is_empty()
                && self.peers.aliased_relations.is_empty()
                && !self.peers.known_columns.iter().any(|column| column == "id"))
    }
}

impl Bindings<'_> {
    pub(super) fn join_columns(&self, factor: &TableFactor) -> JoinColumns {
        let mut columns = JoinColumns::default();
        let peers = &mut columns.peers;
        match factor {
            TableFactor::Table {
                name,
                args: None,
                alias,
                ..
            } => {
                if let Some(entry) = name
                    .0
                    .first()
                    .filter(|_| name.0.len() == 1)
                    .and_then(|part| part.as_ident())
                    .and_then(|ident| self.ctes.resolve(&ident_key(ident)))
                {
                    if let Some(known) = entry.resolved_columns(alias.as_ref()) {
                        peers.known_columns.extend(known);
                    } else {
                        peers.opaque = true;
                        peers
                            .known_columns
                            .extend(entry.alias_columns(alias.as_ref()));
                    }
                    peers.known_columns.sort_unstable();
                    return columns;
                }
                let relation = local_relation_key(name);
                let at = name.span().start;
                let site = (at.line as usize, at.column as usize);
                if let Some(alias) = alias.as_ref().filter(|alias| !alias.columns.is_empty()) {
                    peers.aliased_relations.push(SqlAliasedViewPeer {
                        relation,
                        column_aliases: alias
                            .columns
                            .iter()
                            .map(|column| ident_key(&column.name))
                            .collect(),
                    });
                    columns.aliased_sites.push(site);
                } else {
                    peers.relations.push(relation);
                    columns.relation_sites.push(site);
                }
            }
            TableFactor::NestedJoin {
                table_with_joins,
                alias,
            } if alias.as_ref().is_none_or(|alias| alias.columns.is_empty()) => {
                columns = self.join_columns(&table_with_joins.relation);
                for join in &table_with_joins.joins {
                    append(&mut columns, self.join_columns(&join.relation));
                }
            }
            _ => {
                if let Some(names) = derived_columns(factor) {
                    columns.exact_numeric_id = key_type::exact_numeric_id(factor, &names);
                    peers.known_columns.extend(names);
                    peers.known_columns.sort_unstable();
                } else {
                    peers.opaque = true;
                    if let Some(alias) = factor_alias(factor) {
                        peers
                            .known_columns
                            .extend(alias.columns.iter().map(|column| ident_key(&column.name)));
                    }
                }
            }
        }
        columns
    }
}

pub(super) fn append(left: &mut JoinColumns, right: JoinColumns) {
    left.exact_numeric_id = false;
    left.relation_sites.extend(right.relation_sites);
    left.aliased_sites.extend(right.aliased_sites);
    let (left, right) = (&mut left.peers, right.peers);
    left.known_columns.extend(right.known_columns);
    left.relations.extend(right.relations);
    left.aliased_relations.extend(right.aliased_relations);
    left.opaque |= right.opaque;
}

pub(super) fn renamed_join_output(factor: &TableFactor) -> bool {
    let TableFactor::NestedJoin {
        table_with_joins,
        alias,
    } = factor
    else {
        return false;
    };
    alias
        .as_ref()
        .is_some_and(|alias| !alias.columns.is_empty())
        || renamed_join_output(&table_with_joins.relation)
        || table_with_joins
            .joins
            .iter()
            .any(|join| renamed_join_output(&join.relation))
}

pub(super) fn evidence(
    renamed: bool,
    peer: &SqlNaturalJoinPeers,
    independence: Option<SqlViewKeyDependencies>,
) -> SqlNaturalJoinPeers {
    if renamed {
        SqlNaturalJoinPeers {
            opaque: true,
            ..SqlNaturalJoinPeers::default()
        }
    } else {
        SqlNaturalJoinPeers {
            constrains_id: independence.is_some(),
            dependencies: independence.unwrap_or_default(),
            ..peer.clone()
        }
    }
}

pub(super) fn limited_sides(join: &JoinOperator) -> (bool, bool) {
    match join {
        JoinOperator::Join(_) | JoinOperator::Inner(_) => (true, true),
        JoinOperator::Left(_) | JoinOperator::LeftOuter(_) => (false, true),
        JoinOperator::Right(_) | JoinOperator::RightOuter(_) => (true, false),
        _ => (false, false),
    }
}
