use super::super::{
    lateral::{preceding_column, LateralDependencies, RowDependencies},
    Scope,
};
use crate::fx::{FxHashMap, FxHashSet};
use sqlparser::ast::{Join, JoinOperator};
use std::sync::Arc;

pub(super) fn shared_names(left: &super::JoinColumns, right: &super::JoinColumns) -> Vec<String> {
    let right: FxHashSet<_> = explicit_names(right).collect();
    let mut common: Vec<_> = explicit_names(left)
        .filter(|column| right.contains(column))
        .cloned()
        .collect();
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

pub(super) fn left_dependencies(
    scope: &Scope,
    columns: &[String],
) -> FxHashMap<String, RowDependencies> {
    columns
        .iter()
        .map(|column| {
            let mut dependencies = RowDependencies::default();
            preceding_column(scope, column, &mut dependencies);
            (column.clone(), dependencies)
        })
        .collect()
}

pub(super) fn merge(
    join: &Join,
    left: FxHashMap<String, RowDependencies>,
    right: &Option<Arc<LateralDependencies>>,
    mut columns: FxHashMap<String, RowDependencies>,
) -> FxHashMap<String, RowDependencies> {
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
                    dependencies.extend(right.for_column(Some(&column)).cloned());
                }
            }
        }
        columns.insert(column, dependencies);
    }
    columns
}
