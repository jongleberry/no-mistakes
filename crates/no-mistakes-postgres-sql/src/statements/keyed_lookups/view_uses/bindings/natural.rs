use super::{derived, ident_key, key, key_proofs, object_name_identity, using, Bindings};
use crate::statement_facts::SqlNaturalJoinPeers;
use crate::statements::keyed_lookups::join::join_constraint;
use sqlparser::ast::{JoinConstraint, JoinOperator, TableFactor, TableWithJoins};

impl<'a> Bindings<'a> {
    pub(super) fn join_chain(&mut self, table: &'a TableWithJoins, candidate: bool) {
        let first_candidate = self.candidates.len();
        let mut left = table
            .joins
            .iter()
            .any(|join| {
                matches!(
                    join_constraint(&join.join_operator),
                    Some(
                        JoinConstraint::Natural
                            | JoinConstraint::Using(_)
                            | JoinConstraint::UsingAlias(_, _)
                    )
                )
            })
            .then(|| self.join_columns(&table.relation));
        let mut renamed_left = left.is_some() && renamed_join_output(&table.relation);
        self.register_root(&table.relation, candidate || !table.joins.is_empty());
        for join in &table.joins {
            let constraint = join_constraint(&join.join_operator);
            let right_start = self.candidates.len();
            let mut right_using = self.register(&join.relation, true);
            let right_end = self.candidates.len();
            let (limits_left, limits_right) = limited_sides(&join.join_operator);
            if let Some(JoinConstraint::On(predicate)) = constraint {
                let mut prefix = self.scope.snapshot();
                prefix.merged_using.extend(right_using.clone());
                let start = if limits_left {
                    first_candidate
                } else {
                    right_start
                };
                let end = if limits_right { right_end } else { right_start };
                key_proofs::record_predicate(
                    &prefix,
                    self.outer,
                    predicate,
                    first_candidate..right_end,
                    start..end,
                    self.candidates,
                    self.id_refs,
                );
                self.scope
                    .predicates
                    .insert(std::ptr::from_ref(predicate), prefix);
            }
            let mut left_using = std::mem::take(&mut self.scope.merged_using);
            let mut output = using::UsingSources::new();
            if let Some(left) = left.as_mut() {
                let right = self.join_columns(&join.relation);
                let renamed_right = renamed_join_output(&join.relation);
                match constraint {
                    Some(JoinConstraint::Natural) => {
                        let (earlier, later) = self.candidates.split_at_mut(right_start);
                        for candidate in &mut earlier[first_candidate..] {
                            candidate.natural_join_peers.push(evidence(
                                renamed_left,
                                &right,
                                limits_left,
                            ));
                        }
                        for candidate in later {
                            candidate.natural_join_peers.push(evidence(
                                renamed_right,
                                left,
                                limits_right,
                            ));
                        }
                    }
                    Some(
                        constraint @ (JoinConstraint::Using(_) | JoinConstraint::UsingAlias(_, _)),
                    ) => {
                        let columns: Vec<_> = key::using_columns(Some(constraint)).collect();
                        let left_sources = self.record_using(
                            first_candidate..right_start,
                            left,
                            &columns,
                            limits_left,
                            &left_using,
                        );
                        let right_sources = self.record_using(
                            right_start..right_end,
                            &right,
                            &columns,
                            limits_right,
                            &right_using,
                        );
                        output =
                            using::merged_sources(&join.join_operator, left_sources, right_sources);
                        self.register_using_alias(constraint, &output);
                    }
                    _ => {}
                }
                append(left, right);
                renamed_left |= renamed_right;
            }
            left_using.append(&mut right_using);
            left_using.extend(output);
            self.scope.merged_using = left_using;
        }
    }

    fn join_columns(&self, factor: &TableFactor) -> SqlNaturalJoinPeers {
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
                peers.relations.push(object_name_identity(name));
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
                if let Some(columns) = derived::columns(factor) {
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

fn append(left: &mut SqlNaturalJoinPeers, right: SqlNaturalJoinPeers) {
    left.known_columns.extend(right.known_columns);
    left.relations.extend(right.relations);
    left.opaque |= right.opaque;
}

fn renamed_join_output(factor: &TableFactor) -> bool {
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

fn limited_sides(join: &JoinOperator) -> (bool, bool) {
    match join {
        JoinOperator::Join(_) | JoinOperator::Inner(_) => (true, true),
        JoinOperator::Left(_) | JoinOperator::LeftOuter(_) => (false, true),
        JoinOperator::Right(_) | JoinOperator::RightOuter(_) => (true, false),
        _ => (false, false),
    }
}

fn evidence(renamed: bool, peer: &SqlNaturalJoinPeers, limits: bool) -> SqlNaturalJoinPeers {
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
