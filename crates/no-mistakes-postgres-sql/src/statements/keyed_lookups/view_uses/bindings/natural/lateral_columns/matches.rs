use super::super::super::input::Operand;
use super::{
    explicit_names, right_columns, Candidate, LeftDependencies, RowDependencies, RowDependency,
    SqlAliasedViewPeer, SqlViewKeyCondition,
};

pub(in super::super) fn match_dependencies(
    left: &LeftDependencies,
    right: &Operand,
    natural_right: Option<&super::super::JoinColumns>,
) -> RowDependencies {
    let mut matched = RowDependencies::default();
    for (column, (left, left_absence)) in left {
        if let Some(layout) =
            natural_right.filter(|layout| !explicit_names(layout).any(|name| name == column))
        {
            for presence in right_columns(layout, column, true) {
                matched.extend(
                    left.iter()
                        .cloned()
                        .map(|dep| dep.guarded(std::slice::from_ref(&presence))),
                );
            }
        } else {
            matched.extend(left.iter().cloned());
        }
        let right_values = right
            .dependencies
            .iter()
            .flat_map(|output| output.for_column(Some(column)))
            .chain(
                right
                    .merged_value_dependencies
                    .get(column)
                    .into_iter()
                    .flatten(),
            );
        if natural_right.is_some() && !left_absence.is_empty() {
            let right_values: Vec<_> = right_values.collect();
            for condition in left_absence {
                if let SqlViewKeyCondition::Column { peer, column, .. } = condition {
                    let presence = SqlViewKeyCondition::Column {
                        peer: peer.clone(),
                        column: column.clone(),
                        present: true,
                    };
                    matched.extend(
                        right_values
                            .iter()
                            .map(|dep| (*dep).clone().guarded(std::slice::from_ref(&presence))),
                    );
                }
            }
        } else {
            matched.extend(right_values.cloned());
        }
    }
    matched
}

pub(in super::super) fn catalog_matches<'a>(
    left: &super::super::JoinColumns,
    right: &super::super::JoinColumns,
    candidates: impl Iterator<Item = (usize, &'a Candidate)>,
) -> RowDependencies {
    let mut matches = RowDependencies::default();
    for (index, candidate) in candidates {
        let site = (candidate.line, candidate.column);
        let includes = |side: &super::super::JoinColumns| {
            side.relation_sites.contains(&site) || side.aliased_sites.contains(&site)
        };
        let peer = if includes(left) {
            right
        } else if includes(right) {
            left
        } else {
            continue;
        };
        let candidate = SqlAliasedViewPeer {
            relation: candidate.relation.clone(),
            column_aliases: candidate.column_aliases.clone(),
        };
        let peers = peer
            .peers
            .relations
            .iter()
            .map(|relation| SqlAliasedViewPeer {
                relation: relation.clone(),
                column_aliases: Vec::new(),
            })
            .chain(peer.peers.aliased_relations.iter().cloned());
        matches.extend(peers.map(|peer| {
            RowDependency::from(index).guarded(&[SqlViewKeyCondition::SharedColumn {
                left: candidate.clone(),
                right: peer,
            }])
        }));
    }
    matches
}
