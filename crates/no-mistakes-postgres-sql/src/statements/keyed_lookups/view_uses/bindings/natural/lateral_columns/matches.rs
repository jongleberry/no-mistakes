use super::super::super::input::Operand;
use super::{
    explicit_names, right_columns, Candidate, LeftDependencies, RowDependencies, RowDependency,
    SqlAliasedViewPeer, SqlViewKeyCondition,
};

pub(in super::super) fn match_dependencies<'a>(
    left: &LeftDependencies,
    right: &Operand,
    right_layout: Option<&super::super::JoinColumns>,
    natural: bool,
    candidates: impl Iterator<Item = (usize, &'a Candidate)> + Clone,
) -> RowDependencies {
    let mut matched = RowDependencies::default();
    for (column, (left, left_absence)) in left {
        let mut column_matches = left.clone();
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
        if let Some(layout) = right_layout.filter(|_| !natural) {
            let physical = candidates
                .clone()
                .filter(|(_, candidate)| contains_site(layout, candidate))
                .map(|(index, candidate)| {
                    RowDependency::from(index).guarded(&[SqlViewKeyCondition::Column {
                        peer: candidate_peer(candidate),
                        column: column.clone(),
                        present: true,
                    }])
                });
            column_matches.extend(physical);
        }
        if natural && !left_absence.is_empty() {
            let right_values: Vec<_> = right_values.collect();
            for condition in left_absence {
                if let SqlViewKeyCondition::Column { peer, column, .. } = condition {
                    let presence = SqlViewKeyCondition::Column {
                        peer: peer.clone(),
                        column: column.clone(),
                        present: true,
                    };
                    column_matches.extend(
                        right_values
                            .iter()
                            .map(|dep| (*dep).clone().guarded(std::slice::from_ref(&presence))),
                    );
                }
            }
        } else {
            column_matches.extend(right_values.cloned());
        }
        if let Some(layout) = right_layout
            .filter(|layout| natural && !explicit_names(layout).any(|name| name == column))
        {
            for presence in right_columns(layout, column, true) {
                matched.extend(
                    column_matches
                        .iter()
                        .cloned()
                        .map(|dep| dep.guarded(std::slice::from_ref(&presence))),
                );
            }
        } else {
            matched.extend(column_matches);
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
        let peer = if contains_site(left, candidate) {
            right
        } else if contains_site(right, candidate) {
            left
        } else {
            continue;
        };
        let candidate = candidate_peer(candidate);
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

fn contains_site(layout: &super::super::JoinColumns, candidate: &Candidate) -> bool {
    let site = (candidate.line, candidate.column);
    layout.relation_sites.contains(&site) || layout.aliased_sites.contains(&site)
}

fn candidate_peer(candidate: &Candidate) -> SqlAliasedViewPeer {
    SqlAliasedViewPeer {
        relation: candidate.relation.clone(),
        column_aliases: candidate.column_aliases.clone(),
    }
}
