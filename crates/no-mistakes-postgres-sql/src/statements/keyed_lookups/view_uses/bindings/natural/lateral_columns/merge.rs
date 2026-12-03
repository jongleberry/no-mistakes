use super::super::super::{
    input::Operand,
    lateral::{LateralDependencies, RowDependencies, RowDependency},
    Candidate,
};
use super::super::JoinColumns;
use super::{
    explicit_names, has_catalog_inputs, is_right, matches, right_columns, LeftDependencies,
};
use crate::{fx::FxHashMap, statement_facts::SqlViewKeyCondition};
use sqlparser::ast::{Join, JoinConstraint, JoinOperator};
use std::sync::Arc;

pub(in super::super::super) fn merge<'a>(
    join: &Join,
    left: LeftDependencies,
    right: &Operand,
    mut columns: FxHashMap<String, RowDependencies>,
    layouts: (Option<&JoinColumns>, Option<&JoinColumns>),
    candidates: impl Iterator<Item = (usize, &'a Candidate)> + Clone,
    null_matches: &RowDependencies,
) -> FxHashMap<String, RowDependencies> {
    let (left_layout, right_layout) = layouts;
    let right_deps = &right.dependencies;
    for (column, (mut dependencies, left_absent)) in left {
        match &join.join_operator {
            JoinOperator::Left(JoinConstraint::Natural)
            | JoinOperator::LeftOuter(JoinConstraint::Natural)
                if !left_absent.is_empty() =>
            {
                extend_guarded(
                    &mut dependencies,
                    null_matches.iter().cloned(),
                    &left_absent,
                );
                if let Some(right_deps) = right_deps {
                    extend_guarded(
                        &mut dependencies,
                        right_deps.for_column(Some(&column)),
                        &left_absent,
                    );
                }
                extend_guarded(
                    &mut dependencies,
                    matches::physical_right_candidates(right, &column, candidates.clone())
                        .into_iter(),
                    &left_absent,
                );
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
                    extend_catalog_right(
                        &mut dependencies,
                        &column,
                        layout,
                        right_deps,
                        &mut columns,
                        right,
                        candidates.clone(),
                    );
                    columns.insert(column, dependencies);
                    continue;
                }
                dependencies = retained_right(&column, right_deps, &mut columns);
                dependencies.extend(matches::physical_right_candidates(
                    right,
                    &column,
                    candidates.clone(),
                ));
            }
            JoinOperator::FullOuter(JoinConstraint::Natural) => {
                if !left_absent.is_empty() {
                    extend_guarded(
                        &mut dependencies,
                        null_matches.iter().cloned(),
                        &left_absent,
                    );
                } else if let Some(layout) =
                    left_layout.filter(|layout| !explicit_names(layout).any(|name| name == &column))
                {
                    if layout.peers.opaque {
                        extend_guarded(
                            &mut dependencies,
                            null_matches.iter().cloned(),
                            &[SqlViewKeyCondition::Unknown],
                        );
                    } else if !has_catalog_inputs(layout) {
                        dependencies.extend(null_matches.iter().cloned());
                    }
                }
                if let Some(layout) = right_layout
                    .filter(|layout| !explicit_names(layout).any(|name| name == &column))
                {
                    if !has_catalog_inputs(layout) && !layout.peers.opaque {
                        dependencies.extend(null_matches.iter().cloned());
                    } else {
                        let guards: Vec<_> = right_columns(layout, &column, false).collect();
                        if !guards.is_empty() {
                            extend_guarded(
                                &mut dependencies,
                                null_matches.iter().cloned(),
                                &guards,
                            );
                        }
                        if layout.peers.opaque {
                            extend_guarded(
                                &mut dependencies,
                                null_matches.iter().cloned(),
                                &[SqlViewKeyCondition::Unknown],
                            );
                        }
                    }
                    extend_catalog_right(
                        &mut dependencies,
                        &column,
                        layout,
                        right_deps,
                        &mut columns,
                        right,
                        candidates.clone(),
                    );
                } else {
                    dependencies.extend(retained_right(&column, right_deps, &mut columns));
                    dependencies.extend(matches::physical_right_candidates(
                        right,
                        &column,
                        candidates.clone(),
                    ));
                }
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

fn extend_guarded(
    target: &mut RowDependencies,
    deps: impl Iterator<Item = RowDependency>,
    guards: &[SqlViewKeyCondition],
) {
    target.extend(deps.map(|dep| dep.guarded(guards)));
}

fn extend_catalog_right<'a>(
    dependencies: &mut RowDependencies,
    column: &str,
    layout: &JoinColumns,
    right_deps: &Option<Arc<LateralDependencies>>,
    columns: &mut FxHashMap<String, RowDependencies>,
    right: &Operand,
    candidates: impl Iterator<Item = (usize, &'a Candidate)> + Clone,
) {
    let retained = retained_right(column, right_deps, columns);
    for presence in right_columns(layout, column, true) {
        extend_guarded(
            dependencies,
            retained.iter().cloned(),
            std::slice::from_ref(&presence),
        );
    }
    let right_candidates = matches::physical_right_candidates(right, column, candidates);
    dependencies.extend(right_candidates.iter().cloned());
    if layout.peers.opaque {
        extend_guarded(
            dependencies,
            retained.iter().chain(&right_candidates).cloned(),
            &[SqlViewKeyCondition::Unknown],
        );
    }
}

fn retained_right(
    column: &str,
    right: &Option<Arc<LateralDependencies>>,
    columns: &mut FxHashMap<String, RowDependencies>,
) -> RowDependencies {
    columns.remove(column).unwrap_or_else(|| {
        right
            .iter()
            .flat_map(|right| right.for_column(Some(column)))
            .collect()
    })
}
