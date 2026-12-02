mod lateral_columns;
mod on;
mod peers;

use super::{key, lateral::RowDependencies, null_extension::NullExtension, using, Bindings};
use crate::statements::keyed_lookups::join::join_constraint;
pub(super) use peers::JoinColumns;
use peers::{append, evidence, renamed_join_output};
use sqlparser::ast::{JoinConstraint, JoinOperator, TableWithJoins};

impl<'a> Bindings<'a> {
    pub(super) fn join_chain(
        &mut self,
        table: &'a TableWithJoins,
        candidate: bool,
    ) -> RowDependencies {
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
        let mut dependencies =
            self.register_root(&table.relation, candidate || !table.joins.is_empty());
        for join in &table.joins {
            let null_extension = NullExtension::before_join(&self.scope, &join.join_operator);
            self.scope.row_selecting_join |= !matches!(
                join.join_operator,
                JoinOperator::CrossJoin(JoinConstraint::None)
            );
            let constraint = join_constraint(&join.join_operator);
            self.scope.merged_column_layout |= matches!(
                constraint,
                Some(
                    JoinConstraint::Natural
                        | JoinConstraint::Using(_)
                        | JoinConstraint::UsingAlias(_, _)
                )
            );
            let right = left.as_ref().map(|_| self.join_columns(&join.relation));
            let columns = match (&left, &right, constraint) {
                (Some(left), Some(right), Some(JoinConstraint::Natural)) => {
                    lateral_columns::shared_names(left, right, &join.join_operator)
                }
                _ => key::using_columns(constraint).collect(),
            };
            let left_dependencies = lateral_columns::left_dependencies(&self.scope, &columns);
            let right_start = self.candidates.len();
            let mut right_operand = self.register(&join.relation, true);
            let right_end = self.candidates.len();
            let (limits_left, limits_right) = limited_sides(&join.join_operator);
            let match_dependencies = match constraint {
                Some(JoinConstraint::On(predicate)) => {
                    let start = if limits_left {
                        first_candidate
                    } else {
                        right_start
                    };
                    let end = if limits_right { right_end } else { right_start };
                    self.record_join_on(
                        predicate,
                        &right_operand,
                        first_candidate..right_end,
                        start..end,
                        null_extension.is_some(),
                    )
                }
                _ if null_extension.is_some() => lateral_columns::match_dependencies(
                    &left_dependencies,
                    &right_operand,
                    right
                        .as_ref()
                        .filter(|_| matches!(constraint, Some(JoinConstraint::Natural))),
                ),
                _ => RowDependencies::default(),
            };
            if let Some(extension) = null_extension {
                extension.apply(&mut self.scope, &mut right_operand, &match_dependencies);
            }
            let left_id = |index| {
                if !limits_left {
                    return None;
                }
                right_operand.dependencies.as_ref().map_or_else(
                    || Some(Vec::new()),
                    |output| output.independence("id", index),
                )
            };
            let value_dependencies = lateral_columns::merge(
                join,
                left_dependencies,
                &right_operand.dependencies,
                right_operand.merged_value_dependencies,
                right.as_ref(),
                self.candidates
                    .iter()
                    .enumerate()
                    .take(right_end)
                    .skip(right_start),
            );
            let mut left_using = std::mem::take(&mut self.scope.merged_using);
            let mut output = using::UsingSources::new();
            if let Some((left, right)) = left.as_mut().zip(right) {
                let renamed_right = renamed_join_output(&join.relation);
                match constraint {
                    Some(JoinConstraint::Natural) => {
                        output = match (limits_left, limits_right) {
                            (false, true) => self.preserved_natural_sources(
                                first_candidate..right_start,
                                left,
                                &right,
                                &left_using,
                            ),
                            (true, false) => self.preserved_natural_sources(
                                right_start..right_end,
                                &right,
                                left,
                                &right_operand.merged_using,
                            ),
                            _ => using::UsingSources::new(),
                        };
                        if limits_left && !limits_right {
                            using::keep_unmerged_left(&mut left_using, &mut output, &right.peers);
                        }
                        let (earlier, later) = self.candidates.split_at_mut(right_start);
                        for (index, candidate) in
                            earlier.iter_mut().enumerate().skip(first_candidate)
                        {
                            candidate.natural_join_peers.push(evidence(
                                renamed_left,
                                &right.peers,
                                left_id(index),
                            ));
                        }
                        for candidate in later {
                            candidate.natural_join_peers.push(evidence(
                                renamed_right,
                                &left.peers,
                                limits_right.then(Vec::new),
                            ));
                        }
                    }
                    Some(
                        constraint @ (JoinConstraint::Using(_) | JoinConstraint::UsingAlias(_, _)),
                    ) => {
                        let left_sources = self.record_using(
                            first_candidate..right_start,
                            left,
                            &columns,
                            left_id,
                            &left_using,
                        );
                        let right_sources = self.record_using(
                            right_start..right_end,
                            &right,
                            &columns,
                            |_| limits_right.then(Vec::new),
                            &right_operand.merged_using,
                        );
                        output =
                            using::merged_sources(&join.join_operator, left_sources, right_sources);
                        self.register_using_alias(constraint, &output, &value_dependencies);
                    }
                    _ => {}
                }
                append(left, right);
                renamed_left |= renamed_right;
            }
            using::append_outputs(&mut left_using, right_operand.merged_using);
            left_using.extend(output);
            self.scope.merged_using = left_using;
            self.scope
                .merged_value_dependencies
                .extend(value_dependencies);
            if let Some(output) = right_operand.dependencies {
                dependencies.extend(output.all.iter().cloned());
            }
        }
        dependencies
    }
}

fn limited_sides(join: &JoinOperator) -> (bool, bool) {
    match join {
        JoinOperator::Join(_) | JoinOperator::Inner(_) => (true, true),
        JoinOperator::Left(_) | JoinOperator::LeftOuter(_) => (false, true),
        JoinOperator::Right(_) | JoinOperator::RightOuter(_) => (true, false),
        _ => (false, false),
    }
}
