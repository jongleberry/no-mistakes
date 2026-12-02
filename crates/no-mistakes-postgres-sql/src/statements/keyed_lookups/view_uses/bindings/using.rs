use super::{key, relation_part_key, Bindings};
use crate::idents::ident_key;
use crate::statement_facts::{SqlBareViewRowRead, SqlBareViewRowScope, SqlNaturalJoinPeers};
use crate::statements::keyed_lookups::view_uses::refs::qualified::record_candidate_column;
use sqlparser::ast::{JoinConstraint, JoinOperator};
use std::{collections::BTreeMap, ops::Range};

pub(in super::super) type UsingSources = BTreeMap<String, Vec<(usize, SqlBareViewRowScope)>>;

impl Bindings<'_> {
    pub(super) fn record_using(
        &mut self,
        indices: Range<usize>,
        operand: &SqlNaturalJoinPeers,
        constraint: Option<&JoinConstraint>,
        constrains_id: bool,
    ) -> UsingSources {
        let columns: Vec<_> = key::using_columns(constraint).collect();
        let aliased = matches!(constraint, Some(JoinConstraint::UsingAlias(_, _)));
        let mut sources = UsingSources::new();
        for index in indices {
            let candidate = &mut self.candidates[index];
            let mut peers = operand.relations.clone();
            let direct = peers.iter().position(|name| *name == candidate.relation);
            if let Some(position) = direct {
                peers.remove(position);
            }
            if direct.is_none() && !operand.opaque {
                continue;
            }
            let scope = SqlBareViewRowScope {
                view_input: true,
                known_peer_column: false,
                peers,
                opaque_peer: operand.opaque,
            };
            for column in &columns {
                if operand.known_columns.contains(column) {
                    continue;
                }
                if aliased {
                    sources
                        .entry(column.clone())
                        .or_default()
                        .push((index, scope.clone()));
                }
                let sole = scope.peers.is_empty() && !scope.opaque_peer;
                if column == "id" {
                    if constrains_id {
                        if sole {
                            candidate.key_proof = key::KeyProof::Qualified;
                        } else {
                            candidate.column_keys.push(SqlBareViewRowRead {
                                name: column.clone(),
                                scopes: vec![scope.clone()],
                            });
                        }
                    }
                } else if sole {
                    candidate.other_use = true;
                } else {
                    record_candidate_column(candidate, column);
                }
            }
        }
        sources
    }

    pub(super) fn register_using_alias(
        &mut self,
        constraint: Option<&JoinConstraint>,
        join: &JoinOperator,
        mut left: UsingSources,
        right: UsingSources,
    ) {
        let Some(JoinConstraint::UsingAlias(_, alias)) = constraint else {
            return;
        };
        let qualifier = relation_part_key(&ident_key(alias));
        let mut sources = match join {
            JoinOperator::Left(_) | JoinOperator::LeftOuter(_) => left,
            JoinOperator::Right(_) | JoinOperator::RightOuter(_) => right,
            _ => {
                for (column, sources) in right {
                    left.entry(column).or_default().extend(sources);
                }
                left
            }
        };
        for column in key::using_columns(constraint) {
            sources.entry(column).or_default();
        }
        self.scope.bindings.insert(qualifier.clone(), None);
        self.scope.using_aliases.insert(qualifier, sources);
    }
}
