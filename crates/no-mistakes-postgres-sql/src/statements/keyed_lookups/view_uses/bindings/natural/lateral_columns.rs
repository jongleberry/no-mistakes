use super::super::{
    lateral::{preceding_column, LateralDependencies},
    Scope,
};
use crate::fx::{FxHashMap, FxHashSet};
use sqlparser::ast::{Join, JoinOperator};
use std::sync::Arc;

pub(super) fn shared_names(left: &super::JoinColumns, right: &super::JoinColumns) -> Vec<String> {
    left.peers
        .known_columns
        .iter()
        .filter(|column| right.peers.known_columns.contains(column))
        .cloned()
        .collect()
}

pub(super) fn left_dependencies(
    scope: &Scope,
    columns: &[String],
) -> FxHashMap<String, FxHashSet<usize>> {
    columns
        .iter()
        .map(|column| {
            let mut dependencies = FxHashSet::default();
            preceding_column(scope, column, &mut dependencies);
            (column.clone(), dependencies)
        })
        .collect()
}

pub(super) fn merge(
    join: &Join,
    left: FxHashMap<String, FxHashSet<usize>>,
    right: &Option<Arc<LateralDependencies>>,
    mut columns: FxHashMap<String, FxHashSet<usize>>,
) -> FxHashMap<String, FxHashSet<usize>> {
    for (column, mut dependencies) in left {
        match &join.join_operator {
            JoinOperator::Left(_) | JoinOperator::LeftOuter(_) => {}
            operation => {
                if matches!(
                    operation,
                    JoinOperator::Right(_) | JoinOperator::RightOuter(_)
                ) {
                    dependencies.clear();
                }
                if let Some(retained) = columns.remove(&column) {
                    dependencies.extend(retained);
                } else if let Some(right) = right {
                    dependencies.extend(right.for_column(Some(&column)));
                }
            }
        }
        columns.insert(column, dependencies);
    }
    columns
}
