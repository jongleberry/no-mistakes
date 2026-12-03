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

mod matches;
pub(super) use matches::{catalog_matches, match_dependencies};

pub(super) fn shared_names(
    left: &super::JoinColumns,
    right: &super::JoinColumns,
    join: &JoinOperator,
) -> Vec<String> {
    let left_names: FxHashSet<_> = explicit_names(left).collect();
    let outer = is_left(join) || is_right(join) || matches!(join, JoinOperator::FullOuter(_));
    let retained_catalog_columns = outer && (has_catalog_inputs(left) || left.peers.opaque);
    let mut common: Vec<_> = explicit_names(right)
        .filter(|column| retained_catalog_columns || left_names.contains(column))
        .cloned()
        .collect();
    if outer && (has_catalog_inputs(right) || right.peers.opaque) {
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

fn right_columns<'a>(
    right: &'a super::JoinColumns,
    column: &str,
    present: bool,
) -> impl Iterator<Item = SqlViewKeyCondition> + 'a {
    let bare = right
        .peers
        .relations
        .iter()
        .map(|relation| SqlAliasedViewPeer {
            relation: relation.clone(),
            column_aliases: Vec::new(),
        });
    let column = column.to_owned();
    bare.chain(right.peers.aliased_relations.iter().cloned())
        .map(move |peer| SqlViewKeyCondition::Column {
            peer,
            column: column.clone(),
            present,
        })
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
    right: &super::super::input::Operand,
    mut columns: FxHashMap<String, RowDependencies>,
    right_layout: Option<&super::JoinColumns>,
    candidates: impl Iterator<Item = (usize, &'a Candidate)> + Clone,
    null_matches: &RowDependencies,
) -> FxHashMap<String, RowDependencies> {
    let right_deps = &right.dependencies;
    for (column, (mut dependencies, left_absent)) in left {
        match &join.join_operator {
            JoinOperator::Left(JoinConstraint::Natural)
            | JoinOperator::LeftOuter(JoinConstraint::Natural)
                if !left_absent.is_empty() =>
            {
                dependencies.extend(
                    null_matches
                        .iter()
                        .cloned()
                        .map(|dep| dep.guarded(&left_absent)),
                );
                if let Some(right_deps) = right_deps {
                    dependencies.extend(
                        right_deps
                            .for_column(Some(&column))
                            .cloned()
                            .map(|dep| dep.guarded(&left_absent)),
                    );
                }
            }
            JoinOperator::Left(_) | JoinOperator::LeftOuter(_) => {}
            JoinOperator::Right(JoinConstraint::Natural)
            | JoinOperator::RightOuter(JoinConstraint::Natural) => {
                if let Some(layout) = right_layout
                    .filter(|layout| !explicit_names(layout).any(|name| name == &column))
                {
                    dependencies.extend(null_matches.iter().cloned());
                    let guards: Vec<_> = right_columns(layout, &column, false).collect();
                    dependencies = dependencies
                        .into_iter()
                        .map(|dep| dep.guarded(&guards))
                        .collect();
                    let retained = retained_right(&column, right_deps, &mut columns);
                    for presence in right_columns(layout, &column, true) {
                        dependencies.extend(
                            retained
                                .iter()
                                .cloned()
                                .map(|dep| dep.guarded(std::slice::from_ref(&presence))),
                        );
                    }
                    let right_candidates =
                        matches::physical_right_candidates(right, &column, candidates.clone());
                    dependencies.extend(right_candidates.iter().cloned());
                    if layout.peers.opaque {
                        dependencies.extend(
                            retained
                                .iter()
                                .chain(&right_candidates)
                                .cloned()
                                .map(|dep| dep.guarded(&[SqlViewKeyCondition::Unknown])),
                        );
                    }
                    columns.insert(column, dependencies);
                    continue;
                }
                dependencies = retained_right(&column, right_deps, &mut columns);
            }
            operation => {
                if is_right(operation) {
                    dependencies.clear();
                }
                dependencies.extend(retained_right(&column, right_deps, &mut columns));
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
