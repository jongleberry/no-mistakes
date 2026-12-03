use super::super::super::{input::Operand, lateral::RowDependency, Candidate};
use super::super::JoinColumns;
use super::{
    budget::bound_alternatives, explicit_names, right_columns, LeftDependencies, RowDependencies,
};
use crate::statement_facts::{SqlAliasedViewPeer, SqlViewKeyCondition};

pub(in super::super) fn match_dependencies<'a>(
    left: &LeftDependencies,
    right: &Operand,
    layouts: (Option<&JoinColumns>, Option<&JoinColumns>),
    natural: bool,
    candidates: impl Iterator<Item = (usize, &'a Candidate)> + Clone,
) -> RowDependencies {
    let (left_layout, right_layout) = layouts;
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
                    .flatten()
                    .cloned(),
            )
            .chain(
                right
                    .null_matches
                    .get(column)
                    .into_iter()
                    .flatten()
                    .cloned(),
            );
        let mut right_side: Vec<RowDependency> = right_values.collect();
        if let Some(layout) = right_layout {
            right_side.extend(physical_right_candidates(
                right,
                column,
                candidates
                    .clone()
                    .filter(|(_, candidate)| contains_site(layout, candidate)),
            ));
        }
        let opaque_left = natural
            && left_layout.is_some_and(|layout| {
                layout.peers.opaque && !explicit_names(layout).any(|name| name == column)
            });
        if natural && (!left_absence.is_empty() || opaque_left) {
            for condition in left_absence {
                if let SqlViewKeyCondition::Column { peer, column, .. } = condition {
                    let presence = SqlViewKeyCondition::Column {
                        peer: peer.clone(),
                        column: column.clone(),
                        present: true,
                    };
                    column_matches.extend(
                        right_side
                            .iter()
                            .map(|dep| dep.clone().guarded(std::slice::from_ref(&presence))),
                    );
                }
            }
            if opaque_left {
                column_matches.extend(
                    right_side
                        .into_iter()
                        .map(|dep| dep.guarded(&[SqlViewKeyCondition::Unknown])),
                );
            }
        } else {
            column_matches.extend(right_side);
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
            if layout.peers.opaque {
                matched.extend(
                    column_matches
                        .iter()
                        .cloned()
                        .map(|dep| dep.guarded(&[SqlViewKeyCondition::Unknown])),
                );
            }
        } else {
            matched.extend(column_matches);
        }
    }
    matched
}

pub(in super::super) fn with_catalog_matches<'a>(
    mut dependencies: RowDependencies,
    left: &super::super::JoinColumns,
    right: &super::super::JoinColumns,
    candidates: impl Iterator<Item = (usize, &'a Candidate)>,
) -> RowDependencies {
    dependencies.extend(catalog_matches(left, right, candidates));
    bound_alternatives(dependencies)
}

fn catalog_matches<'a>(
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
        matches.extend(peer.peers.known_columns.iter().map(|column| {
            RowDependency::from(index).guarded(&[SqlViewKeyCondition::Column {
                peer: candidate.clone(),
                column: column.clone(),
                present: true,
            }])
        }));
        if peer.peers.opaque {
            matches.insert(RowDependency::from(index).guarded(&[SqlViewKeyCondition::Unknown]));
        }
    }
    matches
}

pub(super) fn physical_right_candidates<'a>(
    right: &Operand,
    column: &str,
    candidates: impl Iterator<Item = (usize, &'a Candidate)>,
) -> Vec<RowDependency> {
    let merged_owners = right
        .merged_using
        .get(column)
        .filter(|sources| !super::super::super::catalog_only(sources));
    candidates
        .filter(|(index, _)| {
            merged_owners.is_none_or(|sources| sources.iter().any(|source| source.index == *index))
        })
        .map(|(index, candidate)| {
            RowDependency::from(index).guarded(&[SqlViewKeyCondition::Column {
                peer: candidate_peer(candidate),
                column: column.to_owned(),
                present: true,
            }])
        })
        .collect()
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
