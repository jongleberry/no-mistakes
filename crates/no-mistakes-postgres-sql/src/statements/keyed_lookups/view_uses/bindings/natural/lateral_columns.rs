use super::super::{
    lateral::{
        possible_columns, preceding_column, LateralDependencies, RowDependencies, RowDependency,
    },
    Candidate, Scope,
};
use crate::fx::{FxHashMap, FxHashSet};
use crate::statement_facts::{SqlAliasedViewPeer, SqlViewKeyCondition};
use sqlparser::ast::{Join, JoinConstraint, JoinOperator};
use std::sync::Arc;

pub(super) fn shared_names(
    left: &super::JoinColumns,
    right: &super::JoinColumns,
    join: &JoinOperator,
) -> Vec<String> {
    let left_names: FxHashSet<_> = explicit_names(left).collect();
    let retained_catalog_columns = is_left(join) && has_catalog_inputs(left);
    let mut common: Vec<_> = explicit_names(right)
        .filter(|column| retained_catalog_columns || left_names.contains(column))
        .cloned()
        .collect();
    if is_right(join) && has_catalog_inputs(right) {
        common.extend(left_names.into_iter().cloned());
    }
    common.sort_unstable();
    common.dedup();
    common
}

fn explicit_names(columns: &super::JoinColumns) -> impl Iterator<Item = &String> {
    columns.peers.known_columns.iter().chain(
        columns
            .peers
            .aliased_relations
            .iter()
            .flat_map(|peer| &peer.column_aliases),
    )
}

fn is_left(join: &JoinOperator) -> bool {
    matches!(join, JoinOperator::Left(_) | JoinOperator::LeftOuter(_))
}

fn is_right(join: &JoinOperator) -> bool {
    matches!(join, JoinOperator::Right(_) | JoinOperator::RightOuter(_))
}

fn has_catalog_inputs(columns: &super::JoinColumns) -> bool {
    !columns.peers.relations.is_empty() || !columns.peers.aliased_relations.is_empty()
}

fn missing_right_column(right: &super::JoinColumns, column: &str) -> Vec<SqlViewKeyCondition> {
    let bare = right
        .peers
        .relations
        .iter()
        .map(|relation| SqlAliasedViewPeer {
            relation: relation.clone(),
            column_aliases: Vec::new(),
        });
    bare.chain(right.peers.aliased_relations.iter().cloned())
        .map(|peer| SqlViewKeyCondition::Column {
            peer,
            column: column.to_owned(),
            present: false,
        })
        .collect()
}

type LeftDependencies = FxHashMap<String, (RowDependencies, Vec<SqlViewKeyCondition>)>;

pub(super) fn left_dependencies(scope: &Scope, columns: &[String]) -> LeftDependencies {
    columns
        .iter()
        .map(|column| {
            let mut dependencies = RowDependencies::default();
            let mut absent = Vec::new();
            if !preceding_column(scope, column, &mut dependencies) {
                possible_columns(scope, column, &mut dependencies, &mut absent);
            }
            (column.clone(), (dependencies, absent))
        })
        .collect()
}

pub(super) fn merge<'a>(
    join: &Join,
    left: LeftDependencies,
    right: &Option<Arc<LateralDependencies>>,
    mut columns: FxHashMap<String, RowDependencies>,
    right_columns: Option<&super::JoinColumns>,
    candidates: impl Iterator<Item = (usize, &'a Candidate)> + Clone,
) -> FxHashMap<String, RowDependencies> {
    for (column, (mut dependencies, left_absent)) in left {
        match &join.join_operator {
            JoinOperator::Left(JoinConstraint::Natural)
            | JoinOperator::LeftOuter(JoinConstraint::Natural)
                if !left_absent.is_empty() =>
            {
                if let Some(right) = right {
                    dependencies.extend(
                        right
                            .for_column(Some(&column))
                            .cloned()
                            .map(|dep| dep.guarded(&left_absent)),
                    );
                }
            }
            JoinOperator::Left(_) | JoinOperator::LeftOuter(_) => {}
            JoinOperator::Right(JoinConstraint::Natural)
            | JoinOperator::RightOuter(JoinConstraint::Natural) => {
                if let Some(right) =
                    right_columns.filter(|right| !explicit_names(right).any(|name| name == &column))
                {
                    let guards = missing_right_column(right, &column);
                    dependencies = dependencies
                        .into_iter()
                        .map(|dep| dep.guarded(&guards))
                        .collect();
                    dependencies.extend(candidates.clone().map(|(index, candidate)| {
                        let presence = SqlViewKeyCondition::Column {
                            peer: SqlAliasedViewPeer {
                                relation: candidate.relation.clone(),
                                column_aliases: candidate.column_aliases.clone(),
                            },
                            column: column.clone(),
                            present: true,
                        };
                        RowDependency::from(index).guarded(&[presence])
                    }));
                    columns.insert(column, dependencies);
                    continue;
                }
                dependencies = retained_right(&column, right, &mut columns);
            }
            operation => {
                if is_right(operation) {
                    dependencies.clear();
                }
                dependencies.extend(retained_right(&column, right, &mut columns));
            }
        }
        columns.insert(column, dependencies);
    }
    columns
}

fn retained_right(
    column: &str,
    right: &Option<Arc<LateralDependencies>>,
    columns: &mut FxHashMap<String, RowDependencies>,
) -> RowDependencies {
    columns.remove(column).unwrap_or_else(|| {
        right
            .iter()
            .flat_map(|right| right.for_column(Some(column)).cloned())
            .collect()
    })
}
