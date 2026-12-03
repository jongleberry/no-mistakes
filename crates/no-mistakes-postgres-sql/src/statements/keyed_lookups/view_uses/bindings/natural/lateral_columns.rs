use super::super::{
    lateral::{possible_columns, preceding_column, RowDependencies},
    Scope,
};
use crate::fx::{FxHashMap, FxHashSet};
use crate::statement_facts::{SqlAliasedViewPeer, SqlViewKeyCondition};
use sqlparser::ast::JoinOperator;

mod budget;
mod matches;
mod merge;
pub(super) use matches::{match_dependencies, with_catalog_matches};
pub(super) use merge::merge;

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
