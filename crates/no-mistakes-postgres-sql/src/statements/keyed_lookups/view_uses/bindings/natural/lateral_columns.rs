use super::super::{
    lateral::{possible_columns, preceding_column, LateralDependencies, RowDependencies},
    Scope,
};
use crate::fx::{FxHashMap, FxHashSet};
use crate::statement_facts::SqlViewKeyCondition;
use sqlparser::ast::{Join, JoinConstraint, JoinOperator};
use std::sync::Arc;

pub(super) fn shared_names(
    left: &super::JoinColumns,
    right: &super::JoinColumns,
    join: &JoinOperator,
) -> Vec<String> {
    let left_names: FxHashSet<_> = explicit_names(left).collect();
    let retained_catalog_columns = is_left(join)
        && (!left.peers.relations.is_empty() || !left.peers.aliased_relations.is_empty());
    let mut common: Vec<_> = explicit_names(right)
        .filter(|column| retained_catalog_columns || left_names.contains(column))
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

fn is_left(join: &JoinOperator) -> bool {
    matches!(join, JoinOperator::Left(_) | JoinOperator::LeftOuter(_))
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

pub(super) fn merge(
    join: &Join,
    left: LeftDependencies,
    right: &Option<Arc<LateralDependencies>>,
    mut columns: FxHashMap<String, RowDependencies>,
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
