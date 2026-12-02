use super::Bindings;
use crate::idents::ident_key;
use crate::statement_facts::SqlNaturalJoinPeers;
use crate::statements::keyed_lookups::query::outputs::wildcard_owners::local_relation_key;
use crate::statements::keyed_lookups::table::derived_columns;
use sqlparser::ast::TableFactor;

impl Bindings<'_> {
    pub(super) fn join_columns(&self, factor: &TableFactor) -> SqlNaturalJoinPeers {
        let mut peers = SqlNaturalJoinPeers::default();
        match factor {
            TableFactor::Table {
                name,
                args: None,
                alias,
                ..
            } if alias.as_ref().is_none_or(|alias| alias.columns.is_empty())
                && !(name.0.len() == 1
                    && name.0[0]
                        .as_ident()
                        .is_some_and(|ident| (self.is_cte)(&ident_key(ident)))) =>
            {
                peers.relations.push(local_relation_key(name));
            }
            TableFactor::NestedJoin {
                table_with_joins,
                alias,
            } if alias.as_ref().is_none_or(|alias| alias.columns.is_empty()) => {
                peers = self.join_columns(&table_with_joins.relation);
                for join in &table_with_joins.joins {
                    append(&mut peers, self.join_columns(&join.relation));
                }
            }
            _ => {
                if let Some(columns) = derived_columns(factor) {
                    peers.known_columns.extend(columns);
                    peers.known_columns.sort_unstable();
                } else {
                    peers.opaque = true;
                }
            }
        }
        peers
    }
}

pub(super) fn append(left: &mut SqlNaturalJoinPeers, right: SqlNaturalJoinPeers) {
    left.known_columns.extend(right.known_columns);
    left.relations.extend(right.relations);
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
    limits: bool,
) -> SqlNaturalJoinPeers {
    if renamed {
        SqlNaturalJoinPeers {
            opaque: true,
            ..SqlNaturalJoinPeers::default()
        }
    } else {
        SqlNaturalJoinPeers {
            constrains_id: limits,
            ..peer.clone()
        }
    }
}
